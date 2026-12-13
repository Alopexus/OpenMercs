//! Bounds-checked reader for `ANIM` keyframe resources.
//!
//! An `ANIM` resource is a chassis's walk cycle: a set of channel tracks over a
//! shared timeline, plus an 8-byte key per sample that together form a small
//! state machine over three gait states. See `docs/formats/anim.md`, which this
//! module implements, and `docs/behavior/animation.md` for what consumes it.
//!
//! ```text
//! u32  track_count          N
//! u32  sample_count         S      /* ONE count for the whole resource */
//! repeat N:
//!     u32  track_index             /* 0 <= idx < 0x20, enforced by the loader */
//!     u32  channel_kind
//!     i32  samples[S]
//! u8   keys[S][8]                  /* one key per sample, shared by every track */
//! ```
//!
//! **The samples are per-key deltas, not poses.** The original accumulates
//! `samples[key]` into a running total and pays it out over the key's duration;
//! the transform is never reset, so a channel's value is the running sum. The
//! corpus property that follows — every closed loop sums to exactly zero — is
//! the acceptance test for this reader and is exercised against the archive in
//! `tests/integration/anim_corpus.rs`.
//!
//! **Rotation channels are in degrees** once the `2^-16` scale is applied. The
//! original multiplies by `pi/180` at the trig call and by nothing else, so the
//! scaled value is a degree count and reading it as radians is wrong by two
//! orders of magnitude.

use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Bytes of the resource header: `track_count` then `sample_count`.
pub const HEADER_LEN: usize = 8;
/// Bytes of each track's own header: `track_index` then `channel_kind`.
pub const TRACK_HEADER_LEN: usize = 8;
/// Bytes per key.
pub const KEY_LEN: usize = 8;
/// Bytes per sample.
pub const SAMPLE_LEN: usize = 4;

/// One past the largest track index the original's loader accepts.
///
/// The bound is compiled into `0x100244A9`, and the same routine additionally
/// rejects `resource_base + track_index >= 0x780` — sixty resources times this
/// cap. The per-resource half is reproduced; the global cache bound is a
/// property of the original's fixed-size table and not of the format.
pub const TRACK_INDEX_LIMIT: u32 = 0x20;

/// Bit pattern of the scale applied to rotation channels: exactly `2^-16`.
///
/// Spelled as a bit pattern so no decimal rounding can change it.
pub const ROTATION_SCALE_BITS: u32 = 0x3780_0000;
/// The scale applied to rotation channels, as an exact bit pattern.
pub const ROTATION_SCALE: f32 = f32::from_bits(ROTATION_SCALE_BITS);

/// `TARGET` — [`AnimKey::state`] is the gait state this key opens.
pub const KEY_TARGET: u32 = 0x001;
/// `LOOPSTART` — the backward loop scan stops here.
pub const KEY_LOOP_START: u32 = 0x002;
/// `LOOPCOND` — loop back if the requested gait is in [`AnimKey::accepted_states`].
pub const KEY_LOOP_CONDITIONAL: u32 = 0x004;
/// `LOOPUNC` — loop back unconditionally, when [`KEY_LOOP_CONDITIONAL`] is absent.
pub const KEY_LOOP_UNCONDITIONAL: u32 = 0x008;
/// Sets the actor's `+0x80` bit 1 while this key is current.
///
/// Deliberately not named. The mechanism is confirmed in both directions — this
/// flag is the field's only setter and `0x1003B02E` its only reader — but what
/// it *means* is unsettled, and the "heavy footfall" reading is refuted by the
/// 266 keys that carry it including every key of every idle vehicle resource.
/// See `docs/behavior/animation.md`.
pub const KEY_ACTOR_EVENT_1: u32 = 0x010;
/// `JEQ` — jump to [`AnimKey::jump_target`] if the requested gait equals it.
pub const KEY_JUMP_IF_EQUAL: u32 = 0x040;
/// `JCHG` — jump to [`AnimKey::jump_target`] if the requested gait differs from the current one.
pub const KEY_JUMP_IF_CHANGED: u32 = 0x080;
/// `JSTOP` — jump to [`AnimKey::stop_target`] if the requested gait is `-1`.
pub const KEY_JUMP_IF_STOPPING: u32 = 0x100;
/// `FROM` — [`AnimKey::from_state`] is the state being left; the transition
/// search resumes one key past this one.
pub const KEY_FROM: u32 = 0x200;
/// `END` — stop unless a jump matched.
pub const KEY_END: u32 = 0x400;
/// The footstep. Sets the actor's `+0x80` bit 3, which plays the model's `ASND`
/// sound positionally.
pub const KEY_FOOTSTEP: u32 = 0x800;

/// Every flag bit the shipped corpus ever sets.
///
/// Measured over all 1,027 keys of all 46 resources. `0x020` is never set and
/// nothing above `0x800` is, so a key outside this mask is reportable — see
/// [`AnimResource::keys_with_unknown_flags`] — rather than invalid.
pub const KEY_KNOWN_FLAGS: u32 = 0xFDF;

/// Which axis a channel drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// What a channel does to its node's **local** transform.
///
/// The mapping is forced by the original's dispatch: three argument slots are
/// zeroed in order and exactly one is filled by the kind switch, so kind `0`
/// reaches the first slot, `1` the second and `2` the third — of a translate
/// call for kinds below three and a rotate call for kinds at or above it.
///
/// **These are the authored model axes.** Composing them into this project's
/// world basis needs three negations; see `docs/behavior/animation.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum ChannelKind {
    /// Add to the node's local translation on this axis, in model units.
    Translate(Axis),
    /// Concatenate a local rotation about this axis, in **degrees** after
    /// [`ROTATION_SCALE`].
    Rotate(Axis),
}

impl ChannelKind {
    /// Decode a stored `channel_kind`, or `None` for a value the original does
    /// not dispatch.
    #[must_use]
    pub fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Translate(Axis::X)),
            1 => Some(Self::Translate(Axis::Y)),
            2 => Some(Self::Translate(Axis::Z)),
            3 => Some(Self::Rotate(Axis::X)),
            4 => Some(Self::Rotate(Axis::Y)),
            5 => Some(Self::Rotate(Axis::Z)),
            _ => None,
        }
    }

    /// Whether this channel's samples carry [`ROTATION_SCALE`].
    #[must_use]
    pub fn is_rotation(self) -> bool {
        matches!(self, Self::Rotate(_))
    }
}

/// One channel of one resource.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AnimTrack {
    /// The track's own index, which the `TSK\0` binding names.
    pub index: u32,
    /// The stored `channel_kind`, kept even when it does not decode.
    pub kind_raw: u32,
    /// The decoded channel, or `None` for a kind the original does not dispatch.
    pub kind: Option<ChannelKind>,
    /// The samples exactly as stored. **Deltas, not poses.**
    pub samples: Vec<i32>,
}

impl AnimTrack {
    /// The delta this key contributes, scaled as the original scales it.
    ///
    /// Rotation channels carry [`ROTATION_SCALE`] and are then degrees;
    /// translation channels carry no scale and are model units. A kind that does
    /// not decode is treated as unscaled, which is what the original's own
    /// `kind >= 3` test does.
    #[must_use]
    pub fn delta(&self, key: usize) -> Option<f32> {
        let raw = *self.samples.get(key)?;
        #[allow(clippy::cast_precision_loss)]
        let value = raw as f32;
        Some(if self.kind_raw >= 3 {
            value * ROTATION_SCALE
        } else {
            value
        })
    }

    /// The running sum over `keys`, which is what the original's accumulator
    /// holds after playing them.
    #[must_use]
    pub fn integrate(&self, keys: impl IntoIterator<Item = usize>) -> f32 {
        keys.into_iter()
            .filter_map(|key| self.delta(key))
            .sum::<f32>()
    }

    /// The exact integer sum of `keys`, for closure checks.
    ///
    /// Integer rather than float deliberately: the corpus property is that a
    /// closed loop sums to **exactly** zero, and summing scaled floats would
    /// turn an exact statement into an approximate one.
    #[must_use]
    pub fn raw_sum(&self, keys: impl IntoIterator<Item = usize>) -> i64 {
        keys.into_iter()
            .filter_map(|key| self.samples.get(key))
            .map(|&sample| i64::from(sample))
            .sum()
    }
}

/// One key of the shared timeline: a step of the gait state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AnimKey {
    /// The flag word. Its high half is zero in every shipped key.
    pub flags: u32,
    /// Bytes `+0x04` through `+0x07`, each a state tag or `-1` for "none".
    pub bytes: [i8; 4],
}

impl AnimKey {
    /// Whether every flag bit set here is one the corpus and the original both know.
    #[must_use]
    pub fn flags_are_known(&self) -> bool {
        self.flags & !KEY_KNOWN_FLAGS == 0
    }

    /// Whether any of `mask`'s bits are set.
    #[must_use]
    pub fn has(&self, mask: u32) -> bool {
        self.flags & mask != 0
    }

    /// The gait state this key opens, when it is a [`KEY_TARGET`].
    #[must_use]
    pub fn state(&self) -> Option<i8> {
        self.has(KEY_TARGET).then_some(self.bytes[0])
    }

    /// The jump target of [`KEY_JUMP_IF_EQUAL`] and [`KEY_JUMP_IF_CHANGED`].
    #[must_use]
    pub fn jump_target(&self) -> Option<i8> {
        self.has(KEY_JUMP_IF_EQUAL | KEY_JUMP_IF_CHANGED)
            .then_some(self.bytes[1])
    }

    /// The jump target of [`KEY_JUMP_IF_STOPPING`].
    #[must_use]
    pub fn stop_target(&self) -> Option<i8> {
        self.has(KEY_JUMP_IF_STOPPING).then_some(self.bytes[2])
    }

    /// The state being left, when this key is a [`KEY_FROM`] splice point.
    #[must_use]
    pub fn from_state(&self) -> Option<i8> {
        self.has(KEY_FROM).then_some(self.bytes[3])
    }

    /// The requested gaits a [`KEY_LOOP_CONDITIONAL`] key loops back for.
    ///
    /// The original reads the four bytes as a list terminated by `-1`, so a
    /// leading `-1` accepts nothing and a full four bytes accept four states.
    #[must_use]
    pub fn accepted_states(&self) -> Vec<i8> {
        if !self.has(KEY_LOOP_CONDITIONAL) {
            return Vec::new();
        }
        self.bytes
            .iter()
            .copied()
            .take_while(|&byte| byte != -1)
            .collect()
    }
}

/// A parsed `ANIM` resource.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AnimResource {
    /// Samples per track, and keys in the shared timeline. One count for the
    /// whole resource.
    pub sample_count: usize,
    /// The channel tracks, in stored order.
    pub tracks: Vec<AnimTrack>,
    /// The shared key timeline, exactly [`Self::sample_count`] long.
    pub keys: Vec<AnimKey>,
}

/// Where one gait state's keys begin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Segment {
    /// The state tag, from the opening key's [`AnimKey::state`].
    pub state: i8,
    /// The index of the [`KEY_TARGET`] key that opens it.
    pub start: usize,
}

impl AnimResource {
    /// The encoded length of a resource with this shape, or `None` on overflow.
    ///
    /// `HEADER + N * (TRACK_HEADER + SAMPLE * S) + KEY * S`. **The identity is
    /// the format's own integrity check**: it accounts for all 46 shipped
    /// resources with zero slack, so a resource that leaves any is misread.
    #[must_use]
    pub fn encoded_len(track_count: usize, sample_count: usize) -> Option<usize> {
        let per_track = TRACK_HEADER_LEN.checked_add(SAMPLE_LEN.checked_mul(sample_count)?)?;
        HEADER_LEN
            .checked_add(per_track.checked_mul(track_count)?)?
            .checked_add(KEY_LEN.checked_mul(sample_count)?)
    }

    /// The gait states this resource carries, in key order.
    #[must_use]
    pub fn segments(&self) -> Vec<Segment> {
        self.keys
            .iter()
            .enumerate()
            .filter_map(|(start, key)| key.state().map(|state| Segment { state, start }))
            .collect()
    }

    /// Keys whose flag word sets a bit outside [`KEY_KNOWN_FLAGS`].
    ///
    /// Empty for every shipped resource. Reported rather than rejected, because
    /// an unknown bit is a finding and not a parse failure.
    #[must_use]
    pub fn keys_with_unknown_flags(&self) -> Vec<usize> {
        self.keys
            .iter()
            .enumerate()
            .filter(|(_, key)| !key.flags_are_known())
            .map(|(index, _)| index)
            .collect()
    }

    /// Whether every track's index is its position in the stored order.
    ///
    /// True of all 46 shipped resources. A measured corpus property, reported
    /// rather than enforced — the `TSK\0` binding names the index, so a resource
    /// that stored them out of order would still be addressable.
    #[must_use]
    pub fn track_indices_are_sequential(&self) -> bool {
        self.tracks
            .iter()
            .enumerate()
            .all(|(position, track)| u32::try_from(position) == Ok(track.index))
    }
}

/// Why an `ANIM` resource did not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnimError {
    /// Fewer than [`HEADER_LEN`] bytes, so the two counts cannot be read.
    HeaderTooShort { actual: usize },
    /// The counts imply a length that overflows `usize`.
    ShapeOverflows {
        track_count: usize,
        sample_count: usize,
    },
    /// The slice is not exactly the length the counts imply.
    ///
    /// **Slack is a misread, not a tolerance.** The identity accounts for every
    /// shipped resource exactly.
    LengthMismatch {
        track_count: usize,
        sample_count: usize,
        expected: usize,
        actual: usize,
    },
    /// A track index the original's loader would reject.
    TrackIndexOutOfRange { track: usize, index: u32 },
}

impl Display for AnimError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::HeaderTooShort { actual } => write!(
                formatter,
                "ANIM header is {HEADER_LEN} bytes, but slice contains {actual}"
            ),
            Self::ShapeOverflows {
                track_count,
                sample_count,
            } => write!(
                formatter,
                "ANIM shape {track_count} tracks x {sample_count} samples overflows"
            ),
            Self::LengthMismatch {
                track_count,
                sample_count,
                expected,
                actual,
            } => write!(
                formatter,
                "ANIM with {track_count} tracks x {sample_count} samples should be \
                 {expected} bytes, but slice contains {actual}"
            ),
            Self::TrackIndexOutOfRange { track, index } => write!(
                formatter,
                "ANIM track {track} has index {index}, which is not below {TRACK_INDEX_LIMIT}"
            ),
        }
    }
}

impl Error for AnimError {}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Parse one `ANIM` resource from its content bytes.
///
/// The slice must be exactly the length the header's counts imply; see
/// [`AnimResource::encoded_len`].
pub fn parse(bytes: &[u8]) -> Result<AnimResource, AnimError> {
    if bytes.len() < HEADER_LEN {
        return Err(AnimError::HeaderTooShort {
            actual: bytes.len(),
        });
    }

    let track_count = read_u32(bytes, 0) as usize;
    let sample_count = read_u32(bytes, 4) as usize;

    let expected =
        AnimResource::encoded_len(track_count, sample_count).ok_or(AnimError::ShapeOverflows {
            track_count,
            sample_count,
        })?;
    if expected != bytes.len() {
        return Err(AnimError::LengthMismatch {
            track_count,
            sample_count,
            expected,
            actual: bytes.len(),
        });
    }

    let mut tracks = Vec::with_capacity(track_count);
    let mut cursor = HEADER_LEN;
    for track in 0..track_count {
        let index = read_u32(bytes, cursor);
        if index >= TRACK_INDEX_LIMIT {
            return Err(AnimError::TrackIndexOutOfRange { track, index });
        }
        let kind_raw = read_u32(bytes, cursor + 4);
        cursor += TRACK_HEADER_LEN;

        let mut samples = Vec::with_capacity(sample_count);
        for sample in 0..sample_count {
            #[allow(clippy::cast_possible_wrap)]
            samples.push(read_u32(bytes, cursor + sample * SAMPLE_LEN) as i32);
        }
        cursor += sample_count * SAMPLE_LEN;

        tracks.push(AnimTrack {
            index,
            kind_raw,
            kind: ChannelKind::from_raw(kind_raw),
            samples,
        });
    }

    let mut keys = Vec::with_capacity(sample_count);
    for key in 0..sample_count {
        let at = cursor + key * KEY_LEN;
        #[allow(clippy::cast_possible_wrap)]
        let bytes4 = [
            bytes[at + 4] as i8,
            bytes[at + 5] as i8,
            bytes[at + 6] as i8,
            bytes[at + 7] as i8,
        ];
        keys.push(AnimKey {
            flags: read_u32(bytes, at),
            bytes: bytes4,
        });
    }

    Ok(AnimResource {
        sample_count,
        tracks,
        keys,
    })
}

// ---------------------------------------------------------------------------
// The binding side: the `BWD` chunks that attach a resource to a chassis.
// ---------------------------------------------------------------------------

/// The `TSK\0` task type that runs the animation sequencer.
///
/// The handler bounds the type to `0..6` and dispatches through a six-entry
/// table whose index 3 is the evaluator. **Counting `TSK\0` chunks without
/// filtering on this is the mistake that produced a contested invariant**: five
/// aircraft carry a type-4 looping-sound task alongside their single animation
/// binding, and counting both made the binding count disagree with the track
/// count. See `docs/formats/anim.md`.
pub const ANIMATION_TASK_TYPE: i16 = 3;

/// Above this, a binding's flags field marks its track as the primary.
///
/// The authored value is `129` on binding 0 and `1` on every other, in all 112
/// live bindings. The original tests `> 0x7F` rather than `== 129`, and this
/// reproduces the test rather than the corpus.
pub const PRIMARY_FLAG_THRESHOLD: i32 = 0x7F;

/// Bytes of a `TSK\0` payload before its text begins: `i16` type, `u32` parameter.
pub const TASK_TEXT_OFFSET: usize = 6;

/// The `ANIM` chunk that names which resource a model animates with.
///
/// Twelve payload bytes: an `i16` resource id and a ten-byte name. **Resolve the
/// id, never the name** — 112 models bind only 28 resources, and five resources
/// carry the name of a chassis that ships and animates with a different one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnimReference {
    /// The `ANIM` group resource id.
    pub id: i16,
    /// The lowercase symbol, kept for reporting rather than for resolution.
    pub name: String,
}

/// One `TSK\0` chunk, read but not interpreted.
///
/// **Every task type reads through this, and only [`ANIMATION_TASK_TYPE`] yields
/// a [`TaskBinding`].** That is deliberate: counting `TSK\0` chunks without
/// filtering on the type is the mistake that made a binding invariant look
/// broken across two investigations, so the filter is structural here rather
/// than a flag a caller may forget to test. A type-4 sound task cannot become a
/// binding, because [`Self::animation_binding`] is the only way to make one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskChunk {
    /// The task type; the handler bounds it to `0..6`.
    pub task_type: i16,
    /// The task's minimum re-arm interval in mission ticks; `0` means every
    /// dispatch.
    pub task_parameter: u32,
    /// The payload text, before any grammar is imposed on it.
    pub text: String,
}

impl TaskChunk {
    /// This chunk as an animation binding, or `None` if it is another task.
    ///
    /// Returns `None` rather than an error for a non-animation type, because a
    /// model legitimately carries both and a caller walking its chunks should
    /// not have to distinguish "not mine" from "malformed".
    #[must_use]
    pub fn animation_binding(&self) -> Option<TaskBinding> {
        if self.task_type != ANIMATION_TASK_TYPE {
            return None;
        }
        let (node, rest) = self.text.split_once(';')?;
        let mut fields = rest.split(',');
        let period = fields.next()?;
        let flags = fields.next()?;
        let track = fields.next()?;
        Some(TaskBinding {
            task_parameter: self.task_parameter,
            node_key: node.trim().parse().ok()?,
            period: period.trim().parse().ok()?,
            flags: flags.trim().parse().ok()?,
            track: track.trim().parse().ok()?,
        })
    }
}

/// One animation binding: a track attached to a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TaskBinding {
    /// The owning chunk's re-arm interval, carried through for reporting.
    pub task_parameter: u32,
    /// The **authored** node instance key, left of the `';'`.
    ///
    /// Not the resolved key: the loader rebases it by the enclosing namespace.
    /// See `mercs_assets::chassis_model::node_key_for_binding`.
    pub node_key: i32,
    /// Ticks per keyframe at the normal tempo, before the gait rate scales it.
    pub period: i32,
    /// `129` on binding 0, `1` on every other. See [`Self::is_primary`].
    pub flags: i32,
    /// Which track of the bound resource this binding plays.
    pub track: i32,
}

impl TaskBinding {
    /// Whether this binding's track drives the gait state machine.
    ///
    /// Exactly one per model. Only the primary writes the gait, the tempo and
    /// the event bits; every other track is pure geometry.
    #[must_use]
    pub fn is_primary(&self) -> bool {
        self.flags > PRIMARY_FLAG_THRESHOLD
    }
}

/// Why a chunk did not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingError {
    /// The payload is too short for the field being read.
    PayloadTooShort { need: usize, actual: usize },
}

impl Display for BindingError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::PayloadTooShort { need, actual } => write!(
                formatter,
                "chunk payload needs {need} bytes, but carries {actual}"
            ),
        }
    }
}

impl Error for BindingError {}

/// Read an `ANIM` chunk's payload — the twelve bytes after the chunk header.
pub fn parse_reference(payload: &[u8]) -> Result<AnimReference, BindingError> {
    if payload.len() < 3 {
        return Err(BindingError::PayloadTooShort {
            need: 3,
            actual: payload.len(),
        });
    }
    let id = i16::from_le_bytes([payload[0], payload[1]]);
    let name = payload[2..]
        .split(|&byte| byte == 0)
        .next()
        .unwrap_or_default();
    Ok(AnimReference {
        id,
        name: String::from_utf8_lossy(name).into_owned(),
    })
}

/// Read a `TSK\0` chunk's payload — the bytes after the chunk header.
pub fn parse_task(payload: &[u8]) -> Result<TaskChunk, BindingError> {
    if payload.len() < TASK_TEXT_OFFSET {
        return Err(BindingError::PayloadTooShort {
            need: TASK_TEXT_OFFSET,
            actual: payload.len(),
        });
    }
    let text = payload[TASK_TEXT_OFFSET..]
        .split(|&byte| byte == 0)
        .next()
        .unwrap_or_default();
    Ok(TaskChunk {
        task_type: i16::from_le_bytes([payload[0], payload[1]]),
        task_parameter: u32::from_le_bytes([payload[2], payload[3], payload[4], payload[5]]),
        text: String::from_utf8_lossy(text).into_owned(),
    })
}

#[cfg(test)]
mod binding_tests {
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

    fn task(text: &str, task_type: i16) -> Vec<u8> {
        let mut out = task_type.to_le_bytes().to_vec();
        out.extend(0_u32.to_le_bytes());
        out.extend(text.as_bytes());
        out.push(0);
        out
    }

    /// The Jenner's first two bindings, verbatim from the archive.
    fn a_jenner_binding_reads() {
        let chunk = parse_task(&task("1;42,129,0", 3)).expect("should read");
        let primary = chunk.animation_binding().expect("type 3 is a binding");
        assert_eq!(
            primary,
            TaskBinding {
                task_parameter: 0,
                node_key: 1,
                period: 42,
                flags: 129,
                track: 0,
            }
        );
        assert!(primary.is_primary(), "binding 0 drives the state machine");

        let secondary = parse_task(&task("1;42,1,1", 3))
            .expect("should read")
            .animation_binding()
            .expect("type 3 is a binding");
        assert!(
            !secondary.is_primary(),
            "every other track is geometry only"
        );
        assert_eq!(secondary.track, 1);
    }

    /// **A type-4 chunk cannot become a binding**, and the type filter is what
    /// makes that structural rather than a check a caller may forget.
    ///
    /// The five aircraft carrying one of these made a binding invariant look
    /// broken across two investigations. Its text is a different grammar
    /// entirely — `"<node>;<radius>,<SNDS symbol>,<flag>"` — so a reader that
    /// imposed the animation shape on it would either error or, worse, succeed
    /// on the fields that happen to be numeric.
    fn a_sound_task_cannot_become_an_animation_binding() {
        let chunk = parse_task(&task("0;150000,helicptr,1", 4)).expect("should read");
        assert_eq!(chunk.task_type, 4);
        assert_eq!(chunk.text, "0;150000,helicptr,1");
        assert!(
            chunk.animation_binding().is_none(),
            "a sound task is not an animation binding"
        );
    }

    /// A type-3 chunk whose text does not fit the grammar yields nothing rather
    /// than a partial binding.
    fn a_malformed_animation_text_yields_nothing() {
        for text in ["no separator here", "1;42,129", "1;42,x,0", ";,,"] {
            let chunk = parse_task(&task(text, 3)).expect("the header still reads");
            assert!(
                chunk.animation_binding().is_none(),
                "{text:?} should not produce a binding"
            );
        }
    }

    fn an_anim_chunk_names_a_resource_by_id() {
        let mut payload = 5_i16.to_le_bytes().to_vec();
        payload.extend(b"chpranim\0\0");
        assert_eq!(
            payload.len(),
            12,
            "the chunk is twenty bytes with its header"
        );

        let reference = parse_reference(&payload).expect("should read");
        assert_eq!(reference.id, 5);
        assert_eq!(reference.name, "chpranim");
    }

    fn a_short_payload_is_an_error_and_not_a_panic() {
        assert!(matches!(
            parse_task(&[0, 0]),
            Err(BindingError::PayloadTooShort { .. })
        ));
        assert!(matches!(
            parse_reference(&[0]),
            Err(BindingError::PayloadTooShort { .. })
        ));
    }

    /// **The tests' audit, 2026-12-09: 5 tests folded into one table** of
    /// independent rows (the facts of the task and reference chunks). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_task_chunk_reads_as_these_rows_say() {
        run_rows(&[
            ("a_jenner_binding_reads", a_jenner_binding_reads),
            (
                "a_sound_task_cannot_become_an_animation_binding",
                a_sound_task_cannot_become_an_animation_binding,
            ),
            (
                "a_malformed_animation_text_yields_nothing",
                a_malformed_animation_text_yields_nothing,
            ),
            (
                "an_anim_chunk_names_a_resource_by_id",
                an_anim_chunk_names_a_resource_by_id,
            ),
            (
                "a_short_payload_is_an_error_and_not_a_panic",
                a_short_payload_is_an_error_and_not_a_panic,
            ),
        ]);
    }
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

    /// Build a resource with `track_count` tracks of `sample_count` samples.
    fn encode(tracks: &[(u32, u32, Vec<i32>)], keys: &[(u32, [i8; 4])]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend((tracks.len() as u32).to_le_bytes());
        out.extend((keys.len() as u32).to_le_bytes());
        for (index, kind, samples) in tracks {
            out.extend(index.to_le_bytes());
            out.extend(kind.to_le_bytes());
            for sample in samples {
                out.extend(sample.to_le_bytes());
            }
        }
        for (flags, bytes) in keys {
            out.extend(flags.to_le_bytes());
            out.extend(bytes.map(|byte| byte as u8));
        }
        out
    }

    fn the_size_identity_matches_the_shipped_shapes() {
        // Jenner: 10 tracks of 32 samples is 1,624 bytes; Mad Dog the same;
        // Thug's 8 x 32 is 1,352; the one-track vehicle resources are 40.
        assert_eq!(AnimResource::encoded_len(10, 32), Some(1_624));
        assert_eq!(AnimResource::encoded_len(8, 32), Some(1_352));
        assert_eq!(AnimResource::encoded_len(13, 32), Some(2_032));
        assert_eq!(AnimResource::encoded_len(25, 32), Some(3_664));
        assert_eq!(AnimResource::encoded_len(1, 2), Some(40));
        assert_eq!(AnimResource::encoded_len(1, 7), Some(100));
        assert_eq!(AnimResource::encoded_len(2, 2), Some(56));
    }

    fn a_resource_round_trips_through_the_reader() {
        let bytes = encode(
            &[(0, 3, vec![10, -10]), (1, 1, vec![5, -5])],
            &[(KEY_TARGET, [0, -1, -1, -1]), (KEY_END, [-1, -1, -1, -1])],
        );
        let anim = parse(&bytes).expect("should parse");

        assert_eq!(anim.sample_count, 2);
        assert_eq!(anim.tracks.len(), 2);
        assert_eq!(anim.tracks[0].kind, Some(ChannelKind::Rotate(Axis::X)));
        assert_eq!(anim.tracks[1].kind, Some(ChannelKind::Translate(Axis::Y)));
        assert_eq!(anim.keys.len(), 2);
        assert_eq!(anim.segments(), vec![Segment { state: 0, start: 0 }]);
        assert!(anim.track_indices_are_sequential());
        assert!(anim.keys_with_unknown_flags().is_empty());
    }

    /// **Slack is a misread.** The identity accounts for every shipped resource
    /// exactly, so a byte either way is a wrong reading and not a tolerance.
    fn a_resource_with_slack_is_rejected() {
        let mut bytes = encode(&[(0, 3, vec![1, 2])], &[(0, [-1; 4]), (0, [-1; 4])]);
        bytes.push(0);
        assert!(matches!(
            parse(&bytes),
            Err(AnimError::LengthMismatch {
                expected: 40,
                actual: 41,
                ..
            })
        ));

        bytes.pop();
        bytes.pop();
        assert!(matches!(
            parse(&bytes),
            Err(AnimError::LengthMismatch {
                expected: 40,
                actual: 39,
                ..
            })
        ));
    }

    fn a_track_index_the_loader_would_reject_is_an_error() {
        let bytes = encode(&[(TRACK_INDEX_LIMIT, 3, vec![1])], &[(0, [-1; 4])]);
        assert_eq!(
            parse(&bytes),
            Err(AnimError::TrackIndexOutOfRange {
                track: 0,
                index: TRACK_INDEX_LIMIT
            })
        );
    }

    fn a_declared_shape_that_overflows_is_an_error_and_not_a_panic() {
        let mut bytes = u32::MAX.to_le_bytes().to_vec();
        bytes.extend(u32::MAX.to_le_bytes());
        assert!(matches!(
            parse(&bytes),
            Err(AnimError::ShapeOverflows { .. })
        ));
    }

    /// The scale is `2^-16` exactly, and a rotation channel is then **degrees**.
    ///
    /// Mad Dog's track 0 opens with `191210`, which is `2.918...` degrees. Read
    /// as radians the same sample would be 167 degrees, which is the error this
    /// constant exists to prevent.
    fn rotation_samples_scale_to_degrees() {
        assert_eq!(ROTATION_SCALE, 1.0 / 65_536.0);

        let bytes = encode(&[(0, 3, vec![191_210])], &[(0, [-1; 4])]);
        let anim = parse(&bytes).expect("should parse");
        let degrees = anim.tracks[0].delta(0).expect("sample 0");
        assert!((degrees - 2.917_633).abs() < 0.000_01, "{degrees}");

        // A translation channel carries no scale at all.
        let bytes = encode(&[(0, 1, vec![191_210])], &[(0, [-1; 4])]);
        let anim = parse(&bytes).expect("should parse");
        assert_eq!(anim.tracks[0].delta(0), Some(191_210.0));
    }

    /// The flag predicates, against the Jenner's own key 0 and key 8.
    ///
    /// Key 0 is `0x041` with `b4 = 0` and `b5 = 2`: it opens state 0 **and**
    /// carries the only jump to state 2 in the whole resource. Key 8 is `0x014`
    /// with `b4 = 0`, `b5 = 1`: loop back while the requested gait is 0 or 1.
    fn the_jenners_own_keys_decode() {
        let key = AnimKey {
            flags: 0x041,
            bytes: [0, 2, -1, -1],
        };
        assert_eq!(key.state(), Some(0));
        assert_eq!(key.jump_target(), Some(2));
        assert_eq!(key.stop_target(), None);
        assert_eq!(key.from_state(), None);
        assert!(key.accepted_states().is_empty());

        let key = AnimKey {
            flags: 0x014,
            bytes: [0, 1, -1, -1],
        };
        assert_eq!(key.accepted_states(), vec![0, 1]);
        assert!(key.has(KEY_ACTOR_EVENT_1));
        assert!(!key.has(KEY_FOOTSTEP));

        // Key 3 is 0x242: a loop head that is also a splice point from state 1.
        let key = AnimKey {
            flags: 0x242,
            bytes: [-1, 1, -1, 1],
        };
        assert!(key.has(KEY_LOOP_START));
        assert_eq!(key.from_state(), Some(1));
        assert_eq!(key.jump_target(), Some(1));
    }

    /// An unknown flag bit is reported, not rejected.
    fn an_unknown_flag_bit_is_reportable_rather_than_fatal() {
        let bytes = encode(&[(0, 3, vec![1])], &[(0x1000, [-1; 4])]);
        let anim = parse(&bytes).expect("an unknown bit should still parse");
        assert_eq!(anim.keys_with_unknown_flags(), vec![0]);
        assert!(!anim.keys[0].flags_are_known());
    }

    /// The closure property, in miniature: a loop that returns to its start.
    fn a_closed_loop_sums_to_exactly_zero() {
        let bytes = encode(
            &[(0, 3, vec![0, 191_210, -213_362, 22_152])],
            &[(0, [-1; 4]); 4],
        );
        let anim = parse(&bytes).expect("should parse");
        assert_eq!(anim.tracks[0].raw_sum(0..4), 0);
        assert!(anim.tracks[0].integrate(0..4).abs() < 0.000_1);
    }

    /// **The tests' audit, 2026-12-09: 9 tests folded into one table** of
    /// independent rows (the facts of `parse` over an encoded resource). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn an_anim_resource_reads_as_these_rows_say() {
        run_rows(&[
            (
                "the_size_identity_matches_the_shipped_shapes",
                the_size_identity_matches_the_shipped_shapes,
            ),
            (
                "a_resource_round_trips_through_the_reader",
                a_resource_round_trips_through_the_reader,
            ),
            (
                "a_resource_with_slack_is_rejected",
                a_resource_with_slack_is_rejected,
            ),
            (
                "a_track_index_the_loader_would_reject_is_an_error",
                a_track_index_the_loader_would_reject_is_an_error,
            ),
            (
                "a_declared_shape_that_overflows_is_an_error_and_not_a_panic",
                a_declared_shape_that_overflows_is_an_error_and_not_a_panic,
            ),
            (
                "rotation_samples_scale_to_degrees",
                rotation_samples_scale_to_degrees,
            ),
            ("the_jenners_own_keys_decode", the_jenners_own_keys_decode),
            (
                "an_unknown_flag_bit_is_reportable_rather_than_fatal",
                an_unknown_flag_bit_is_reportable_rather_than_fatal,
            ),
            (
                "a_closed_loop_sums_to_exactly_zero",
                a_closed_loop_sums_to_exactly_zero,
            ),
        ]);
    }
}
