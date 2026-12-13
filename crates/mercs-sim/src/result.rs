//! The mission result the simulation hands back to the campaign shell.
//!
//! The two modules never share memory. The simulation writes fixed-name files
//! and exits; the shell restarts, reads them, and settles the career. This
//! module owns the simulation's half of that boundary — the result block and
//! the career handoff block — as plain values with an explicit encoding.
//!
//! Settlement itself is the shell's, and Phase 4's. Nothing here computes a
//! payment or touches a career.
//!
//! See `docs/behavior/campaign-mission-result.md`.

use crate::mission::{MissionState, Status};

/// The result block's fixed size.
pub const RESULT_BLOCK_SIZE: usize = 0x9D4;
/// Bytes per objective record.
pub const RESULT_RECORD_STRIDE: usize = 0x34;
/// Where the record array starts.
pub const RESULT_RECORD_BASE: usize = 0x14;

/// Objective records the block holds.
///
/// The block tiles exactly — `0x14 + 48 × 0x34 = 0x9D4` — and so does the
/// runtime group the writer reads from, whose 48 objective records at stride
/// `0x13F` fill its own structure to the byte. The producing loop has no bounds
/// check and does not need one: it can never emit more records than the group
/// can hold, and the two capacities are the same 48.
pub const RESULT_RECORD_CAPACITY: usize = 48;

/// Bytes of description text per record, including its terminator.
pub const RESULT_DESCRIPTION_BYTES: usize = 32;

/// The runtime status byte value the writer treats as success.
///
/// The test is `status == 5` on the runtime objective record, not a range and
/// not "anything but zero". Every other value writes outcome `0`.
pub const RUNTIME_STATUS_SUCCEEDED: u8 = 5;

/// The elapsed value meaning *not applicable*.
///
/// It is not a sentinel the writer chooses. The runtime record's elapsed field
/// is initialised to `-1` when the mission table is materialised, so an
/// objective that never completed still carries it.
pub const ELAPSED_NOT_APPLICABLE: i32 = -1;

/// The one outcome code both of the shell's classifiers treat as success.
pub const OUTCOME_SUCCESS: i32 = 2;
/// The three codes both classifiers treat as failure.
pub const OUTCOME_FAILURES: [i32; 3] = [0, 3, 4];

/// How the shell will classify an outcome code.
///
/// The raw code is preserved rather than collapsed. The authored distinction
/// between the three failure codes is not recovered, and folding them together
/// would discard something the original still knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeClass {
    Success,
    Failure,
    /// Neither classifier recognises it; the shell reaches a diagnostic path.
    Unrecognised,
}

#[must_use]
pub fn classify_outcome(code: i32) -> OutcomeClass {
    if code == OUTCOME_SUCCESS {
        OutcomeClass::Success
    } else if OUTCOME_FAILURES.contains(&code) {
        OutcomeClass::Failure
    } else {
        OutcomeClass::Unrecognised
    }
}

/// One objective, as the shell will read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectiveResult {
    /// Written `1` when the runtime status byte was
    /// [`RUNTIME_STATUS_SUCCEEDED`], `0` otherwise.
    ///
    /// Note the shell's payment rule tests `!= 0` rather than `== 1`, so a
    /// producer writing any other nonzero value would be paid. This producer
    /// only ever writes zero or one.
    pub succeeded: bool,
    /// The objective kind, copied verbatim from the serialized mission record.
    ///
    /// It is a **byte of its own**, not a narrowing of the objective's kind
    /// mask, and the two are not known to agree. The shell handles 0, 1, 2, 4
    /// and 8, and pays for 1, 2 and 4.
    pub kind: u8,
    /// A runtime field initialised to `-1` with no recovered consumer.
    pub unknown_08: i32,
    /// Elapsed whole seconds, or [`ELAPSED_NOT_APPLICABLE`].
    pub elapsed_seconds: i32,
    /// Whether the objective was mandatory.
    ///
    /// The materialiser sets this from the serialized `'M'` marker, so the
    /// field the specification listed as having no accessor is the requirement
    /// flag. The shell does not read it; a debrief can.
    pub mandatory: bool,
    /// Description text. Truncated to fit, and always terminated.
    pub description: String,
}

/// The block the simulation writes for the shell to debrief from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissionResult {
    /// The four-byte tag.
    pub tag: [u8; 4],
    /// The raw outcome code, preserved.
    pub outcome_code: i32,
    /// Two runtime group fields initialised to `-1`, with no recovered
    /// consumer. Carried so a round trip is lossless.
    pub unknown_08: i32,
    pub unknown_0c: i32,
    pub objectives: Vec<ObjectiveResult>,
}

/// Why a block could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultError {
    /// The buffer is not exactly [`RESULT_BLOCK_SIZE`].
    WrongSize(usize),
    /// The declared count exceeds what the block can hold.
    ///
    /// Rejected rather than clamped: a header claiming more than 48 records
    /// describes a block this layout cannot contain, and reading 48 of them
    /// would silently invent a truncation the producer never performed.
    CountTooLarge(i32),
    /// The declared count is negative.
    NegativeCount(i32),
}

impl MissionResult {
    /// Build the block from a mission's state.
    ///
    /// **One star, not the mission.** The recovered writer reads a single
    /// runtime group selected by a global, so the block describes one star's
    /// objectives. A mission with several stars produces one block per debrief,
    /// not a merged list.
    ///
    /// **Only visible objectives are emitted.** The producing loop skips any
    /// record whose visibility flag is clear, so an objective hidden by a
    /// control operation is absent from the debrief entirely rather than
    /// present and marked.
    ///
    /// `kinds` and `descriptions` are indexed by objective and supplied by the
    /// caller: both come from the serialized mission record, which this kernel
    /// does not read.
    #[must_use]
    pub fn from_star(
        state: &MissionState,
        star: usize,
        outcome_code: i32,
        tag: [u8; 4],
        mut describe: impl FnMut(usize) -> (u8, String),
    ) -> Self {
        let mut objectives = Vec::new();
        if let Some(states) = state.objectives.get(star) {
            for (index, objective) in states.iter().enumerate() {
                if !objective.visible {
                    continue;
                }
                let (kind, description) = describe(index);
                let spec = state
                    .spec
                    .stars
                    .get(star)
                    .and_then(|s| s.objectives.get(index));
                objectives.push(ObjectiveResult {
                    succeeded: objective.status == Status::Succeeded,
                    kind,
                    unknown_08: ELAPSED_NOT_APPLICABLE,
                    elapsed_seconds: objective
                        .completed_seconds
                        .unwrap_or(ELAPSED_NOT_APPLICABLE),
                    mandatory: spec
                        .is_some_and(|s| s.requirement == crate::mission::Requirement::Mandatory),
                    description,
                });
            }
        }
        Self {
            tag,
            outcome_code,
            unknown_08: ELAPSED_NOT_APPLICABLE,
            unknown_0c: ELAPSED_NOT_APPLICABLE,
            objectives,
        }
    }

    /// How the shell will classify this result.
    #[must_use]
    pub fn class(&self) -> OutcomeClass {
        classify_outcome(self.outcome_code)
    }

    /// Encode the block.
    ///
    /// Records past the capacity are dropped and the count reports what was
    /// written, because the producer cannot emit more than the block holds and
    /// a caller that built more has a bug this must not hide in the header.
    #[must_use]
    pub fn encode(&self) -> [u8; RESULT_BLOCK_SIZE] {
        let mut block = [0u8; RESULT_BLOCK_SIZE];
        block[0..4].copy_from_slice(&self.tag);

        let count = self.objectives.len().min(RESULT_RECORD_CAPACITY);
        block[4..8].copy_from_slice(&(count as i32).to_le_bytes());
        block[8..12].copy_from_slice(&self.unknown_08.to_le_bytes());
        block[12..16].copy_from_slice(&self.unknown_0c.to_le_bytes());
        block[16..20].copy_from_slice(&self.outcome_code.to_le_bytes());

        for (index, objective) in self.objectives.iter().take(count).enumerate() {
            let at = RESULT_RECORD_BASE + index * RESULT_RECORD_STRIDE;
            let outcome = i32::from(objective.succeeded);
            block[at..at + 4].copy_from_slice(&outcome.to_le_bytes());
            block[at + 4..at + 8].copy_from_slice(&i32::from(objective.kind).to_le_bytes());
            block[at + 8..at + 12].copy_from_slice(&objective.unknown_08.to_le_bytes());
            block[at + 12..at + 16].copy_from_slice(&objective.elapsed_seconds.to_le_bytes());
            block[at + 16..at + 20].copy_from_slice(&i32::from(objective.mandatory).to_le_bytes());

            // The text field is fixed width and terminated. Truncating at one
            // byte short of the field guarantees the terminator survives, which
            // a `strcpy` of an over-long source would not.
            let text = objective.description.as_bytes();
            let take = text.len().min(RESULT_DESCRIPTION_BYTES - 1);
            block[at + 20..at + 20 + take].copy_from_slice(&text[..take]);
        }
        block
    }

    /// Decode a block the simulation wrote.
    pub fn decode(block: &[u8]) -> Result<Self, ResultError> {
        if block.len() != RESULT_BLOCK_SIZE {
            return Err(ResultError::WrongSize(block.len()));
        }
        let read = |at: usize| i32::from_le_bytes(block[at..at + 4].try_into().unwrap());
        let count = read(4);
        if count < 0 {
            return Err(ResultError::NegativeCount(count));
        }
        if count as usize > RESULT_RECORD_CAPACITY {
            return Err(ResultError::CountTooLarge(count));
        }

        let mut objectives = Vec::with_capacity(count as usize);
        for index in 0..count as usize {
            let at = RESULT_RECORD_BASE + index * RESULT_RECORD_STRIDE;
            let text = &block[at + 20..at + 20 + RESULT_DESCRIPTION_BYTES];
            let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
            objectives.push(ObjectiveResult {
                succeeded: read(at) != 0,
                kind: read(at + 4) as u8,
                unknown_08: read(at + 8),
                elapsed_seconds: read(at + 12),
                mandatory: read(at + 16) != 0,
                description: String::from_utf8_lossy(&text[..end]).into_owned(),
            });
        }

        Ok(Self {
            tag: block[0..4].try_into().unwrap(),
            outcome_code: read(16),
            unknown_08: read(8),
            unknown_0c: read(12),
            objectives,
        })
    }
}

/// Bytes of the career handoff file the shell actually consumes.
pub const HANDOFF_CONSUMED_BYTES: usize = 0x50;
/// Where the status code sits.
pub const HANDOFF_STATUS: usize = 0x1D;
/// The two confirmed-kill fields.
pub const HANDOFF_KILLS_FIRST: usize = 0x1E;
pub const HANDOFF_KILLS_SECOND: usize = 0x4A;

/// The three fields of the career handoff block that have recovered readers.
///
/// Every other byte is persisted into the career save and re-exported on load,
/// and never read. They are carried opaquely rather than modelled, because a
/// guess at their meaning would be indistinguishable from a recovery within a
/// week of being written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CareerHandoff {
    /// Values 2 and 4 gate different shell branches; the distinction is not
    /// recovered.
    pub status: u8,
    /// The two kill counts, widened before the shell sums them so the total
    /// cannot wrap at sixteen bits.
    pub kills_first: u16,
    pub kills_second: u16,
}

impl CareerHandoff {
    /// The total the shell's payment rule uses.
    ///
    /// Widened first, deliberately: the sum of two `u16` counts is computed in
    /// 32 bits, so it does not wrap.
    #[must_use]
    pub fn confirmed_kills(self) -> u32 {
        u32::from(self.kills_first) + u32::from(self.kills_second)
    }

    /// Read the three fields from a handoff buffer.
    pub fn decode(block: &[u8]) -> Result<Self, ResultError> {
        if block.len() < HANDOFF_CONSUMED_BYTES {
            return Err(ResultError::WrongSize(block.len()));
        }
        Ok(Self {
            status: block[HANDOFF_STATUS],
            kills_first: u16::from_le_bytes(
                block[HANDOFF_KILLS_FIRST..HANDOFF_KILLS_FIRST + 2]
                    .try_into()
                    .unwrap(),
            ),
            kills_second: u16::from_le_bytes(
                block[HANDOFF_KILLS_SECOND..HANDOFF_KILLS_SECOND + 2]
                    .try_into()
                    .unwrap(),
            ),
        })
    }

    /// Write the three fields into a buffer, leaving every other byte alone.
    pub fn encode_into(self, block: &mut [u8]) -> Result<(), ResultError> {
        if block.len() < HANDOFF_CONSUMED_BYTES {
            return Err(ResultError::WrongSize(block.len()));
        }
        block[HANDOFF_STATUS] = self.status;
        block[HANDOFF_KILLS_FIRST..HANDOFF_KILLS_FIRST + 2]
            .copy_from_slice(&self.kills_first.to_le_bytes());
        block[HANDOFF_KILLS_SECOND..HANDOFF_KILLS_SECOND + 2]
            .copy_from_slice(&self.kills_second.to_le_bytes());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mission::{
        MissionSpec, MissionState, ObjectiveSpec, Requirement, StarSpec, TargetOutcome,
    };

    fn objective(requirement: Requirement, visible: bool) -> ObjectiveSpec {
        ObjectiveSpec {
            // Bootstrap, so the objective activates without a dependency
            // expression. Every shipped group has one as its first record.
            kind_mask: crate::mission::kind::ALL_TARGETS_PASS | crate::mission::kind::BOOTSTRAP,
            requirement,
            visible,
            deadline_seconds: 0,
            dependencies: Vec::new(),
            dependency_mode: crate::mission::DependencyMode::Any,
            control_target: None,
            actor_limit: 0,
            assignment_mode: 0,
        }
    }

    fn mission(objectives: Vec<ObjectiveSpec>) -> MissionState {
        MissionState::new(
            MissionSpec {
                stars: vec![StarSpec {
                    group_index: 0,
                    deadline_seconds: 0,
                    objectives,
                }],
            },
            0,
        )
    }

    fn describe(index: usize) -> (u8, String) {
        (2, format!("objective {index}"))
    }

    #[test]
    fn the_block_and_the_record_array_tile_exactly() {
        assert_eq!(
            RESULT_RECORD_BASE + RESULT_RECORD_CAPACITY * RESULT_RECORD_STRIDE,
            RESULT_BLOCK_SIZE
        );
    }

    #[test]
    fn the_three_failure_codes_stay_distinct() {
        assert_eq!(classify_outcome(2), OutcomeClass::Success);
        for code in [0, 3, 4] {
            assert_eq!(classify_outcome(code), OutcomeClass::Failure);
        }
        assert_eq!(classify_outcome(1), OutcomeClass::Unrecognised);
        assert_eq!(classify_outcome(7), OutcomeClass::Unrecognised);
    }

    /// A hidden objective is absent from the debrief, not present and flagged.
    #[test]
    fn only_visible_objectives_reach_the_block() {
        let mut state = mission(vec![
            objective(Requirement::Mandatory, true),
            objective(Requirement::Mandatory, false),
            objective(Requirement::Mandatory, true),
        ]);
        state.update(0, |_, _| TargetOutcome::Pending);
        let result = MissionResult::from_star(&state, 0, OUTCOME_SUCCESS, *b"MRES", describe);
        assert_eq!(result.objectives.len(), 2);
        assert_eq!(result.objectives[0].description, "objective 0");
        assert_eq!(result.objectives[1].description, "objective 2");
    }

    /// An objective that never completed keeps the `-1` its runtime record was
    /// initialised with, which is what "negative means not applicable" is.
    #[test]
    fn an_incomplete_objective_reports_a_negative_elapsed_time() {
        let mut state = mission(vec![objective(Requirement::Mandatory, true)]);
        state.update(0, |_, _| TargetOutcome::Pending);
        let result = MissionResult::from_star(&state, 0, 0, *b"MRES", describe);
        assert_eq!(result.objectives[0].elapsed_seconds, ELAPSED_NOT_APPLICABLE);
        assert!(!result.objectives[0].succeeded);
    }

    #[test]
    fn a_completed_objective_carries_its_completion_second_and_requirement() {
        let mut state = mission(vec![
            objective(Requirement::Mandatory, true),
            objective(Requirement::Optional, true),
        ]);
        state.update(0, |_, _| TargetOutcome::Pending);
        state.update(181 * 30, |_star, index| {
            if index == 0 {
                TargetOutcome::Satisfied
            } else {
                TargetOutcome::Pending
            }
        });
        let result = MissionResult::from_star(&state, 0, OUTCOME_SUCCESS, *b"MRES", describe);
        assert!(result.objectives[0].succeeded);
        assert_eq!(result.objectives[0].elapsed_seconds, 30);
        assert!(result.objectives[0].mandatory);
        assert!(!result.objectives[1].mandatory);
    }

    fn sample() -> MissionResult {
        MissionResult {
            tag: *b"MRES",
            outcome_code: 0,
            unknown_08: -1,
            unknown_0c: -1,
            objectives: vec![
                ObjectiveResult {
                    succeeded: true,
                    kind: 2,
                    unknown_08: -1,
                    elapsed_seconds: 42,
                    mandatory: true,
                    description: "destroy the convoy".into(),
                },
                ObjectiveResult {
                    succeeded: false,
                    kind: 8,
                    unknown_08: -1,
                    elapsed_seconds: -1,
                    mandatory: false,
                    description: String::new(),
                },
            ],
        }
    }

    #[test]
    fn a_block_round_trips() {
        let encoded = sample().encode();
        assert_eq!(encoded.len(), RESULT_BLOCK_SIZE);
        let decoded = MissionResult::decode(&encoded).expect("round trip");
        assert_eq!(decoded, sample());
    }

    #[test]
    fn the_encoded_fields_land_at_their_recovered_offsets() {
        let encoded = sample().encode();
        assert_eq!(&encoded[0..4], b"MRES");
        assert_eq!(i32::from_le_bytes(encoded[4..8].try_into().unwrap()), 2);
        assert_eq!(i32::from_le_bytes(encoded[16..20].try_into().unwrap()), 0);
        // First record: outcome, kind, elapsed, mandatory.
        assert_eq!(
            i32::from_le_bytes(encoded[0x14..0x18].try_into().unwrap()),
            1
        );
        assert_eq!(
            i32::from_le_bytes(encoded[0x18..0x1c].try_into().unwrap()),
            2
        );
        assert_eq!(
            i32::from_le_bytes(encoded[0x20..0x24].try_into().unwrap()),
            42
        );
        assert_eq!(
            i32::from_le_bytes(encoded[0x24..0x28].try_into().unwrap()),
            1
        );
        assert_eq!(&encoded[0x28..0x2a], b"de");
        // The second record starts one stride on.
        assert_eq!(
            i32::from_le_bytes(encoded[0x48..0x4c].try_into().unwrap()),
            0,
            "its outcome"
        );
    }

    /// A header claiming more than the block can hold is rejected rather than
    /// clamped: reading 48 of them would invent a truncation the producer never
    /// performed.
    #[test]
    fn a_declared_count_above_the_capacity_is_refused() {
        let mut block = sample().encode();
        block[4..8].copy_from_slice(&49i32.to_le_bytes());
        assert_eq!(
            MissionResult::decode(&block),
            Err(ResultError::CountTooLarge(49))
        );
        block[4..8].copy_from_slice(&(-1i32).to_le_bytes());
        assert_eq!(
            MissionResult::decode(&block),
            Err(ResultError::NegativeCount(-1))
        );
        assert_eq!(
            MissionResult::decode(&block[..10]),
            Err(ResultError::WrongSize(10))
        );
    }

    #[test]
    fn an_over_long_description_is_truncated_and_still_terminated() {
        let mut result = sample();
        result.objectives[0].description = "x".repeat(64);
        let encoded = result.encode();
        assert_eq!(encoded[0x28 + RESULT_DESCRIPTION_BYTES - 1], 0);
        let decoded = MissionResult::decode(&encoded).expect("round trip");
        assert_eq!(
            decoded.objectives[0].description.len(),
            RESULT_DESCRIPTION_BYTES - 1
        );
    }

    #[test]
    fn the_handoff_kills_are_widened_before_they_are_summed() {
        let handoff = CareerHandoff {
            status: 4,
            kills_first: 40_000,
            kills_second: 40_000,
        };
        assert_eq!(handoff.confirmed_kills(), 80_000, "no sixteen-bit wrap");
    }

    #[test]
    fn the_handoff_fields_round_trip_without_disturbing_the_rest() {
        let mut block = vec![0xAAu8; 214];
        let handoff = CareerHandoff {
            status: 4,
            kills_first: 7,
            kills_second: 9,
        };
        handoff.encode_into(&mut block).expect("fits");
        assert_eq!(CareerHandoff::decode(&block), Ok(handoff));
        // The two kill fields sit exactly 0x2C apart, and everything outside
        // the three recovered fields is left untouched.
        assert_eq!(HANDOFF_KILLS_SECOND - HANDOFF_KILLS_FIRST, 0x2C);
        assert_eq!(block[0], 0xAA);
        assert_eq!(block[HANDOFF_CONSUMED_BYTES], 0xAA);
    }

    #[test]
    fn a_handoff_buffer_shorter_than_the_consumed_span_is_refused() {
        let block = [0u8; 16];
        assert_eq!(
            CareerHandoff::decode(&block),
            Err(ResultError::WrongSize(16))
        );
    }
}
