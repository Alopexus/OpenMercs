//! **Arm 0 stands off by the pilot's record** (both presets, `RULE` version
//! 125, ADR 0247; after the owner's sig2scn1 flight on checklist 4): a
//! recovery.
//!
//! The spawn path copies the pilot record's `+0x04` ([`crate::pilot::PilotRecord::distance`])
//! into the actor's `+0x1FE` once (16-bit `0x100082AD`, 8-bit `0x1000530B`)
//! and the manoeuvre layer puts 15,000 in its place where it is 0
//! (`0x10062A9A`; `0x10049142`). Arm 0 alone reads it (`0x10063664`,
//! `0x100636B9`, `0x100636C8`). By record, 0 to 6: 150, 200, 200, 150, 150,
//! 250 and 150 metres. This project closed every actor's arm 0 to 15,000.
//!
//! The other arms this project falls back to the per-object standoff for
//! (4, 5, 8, 9, 10 and 11, [`crate::manoeuvre::standoff`]) keep 15,000: the
//! original's bodies for them do not read `+0x1FE`. An EASY flight zeroes
//! every AI actor's pilot slot at load (`Difficulty::clears_ai_pilot_records`),
//! so under EASY every arm 0 closes to 15,000, as both builds' does.
//!
//! Every recording made before 125 and `MERCS_AI_STANDOFF=flat` keep 15,000
//! ([`AiStandoff::Flat`], the runtime's default).

/// What an AI actor's arm 0 closes to (`RULE` version 125).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiStandoff {
    /// 15,000 for every actor: every recording made before `RULE` version
    /// 125, and the runtime's default (harnesses, the soak).
    #[default]
    Flat,
    /// The pilot record's distance, 15,000 where it is 0, as both builds'.
    /// Both columns.
    Record,
}

impl AiStandoff {
    /// The per-object standoff arm `manoeuvre` hands
    /// [`crate::manoeuvre::standoff`] for a pilot of `record`.
    #[must_use]
    pub fn object_standoff(self, manoeuvre: i16, record: &crate::pilot::PilotRecord) -> f32 {
        match self {
            Self::Record if manoeuvre == 0 && record.distance != 0 => record.distance as f32,
            _ => crate::manoeuvre::DEFAULT_STANDOFF,
        }
    }
}
