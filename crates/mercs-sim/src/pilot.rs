//! The nine compiled pilot records, and the behaviour preset beside them.
//!
//! **This is what configuration slots 5 and 6 turned out to select**, which the
//! previous session carried as `unnamed_188` and `unnamed_189` because their one
//! consumer at `0x100081C1` had not been traced. It has been now, and it is a
//! table lookup rather than a computation.
//!
//! ```text
//! 100081d1  mov   cl, [ai + 0x188]       ; slot 5 - a three-way preset
//! 100081da  cmp   ..., 0 / 1 / 2         ; each case writes +0x1A8, +0x1AC, +0x1B8
//! 1000826a  movsx eax, byte [ai + 0x189] ; slot 6 - the pilot index
//! 10008271  imul  eax, eax, 0x1c         ; the record stride
//! 10008274  mov   ecx, [0x1008b3fc]      ; the table
//! ```
//!
//! and the record is then copied field by field onto the actor, with one field
//! **scaled on the way**:
//!
//! ```text
//! 100082c5  fild  dword [record + 0x0c]  ; a percentage
//! 100082c8  fdiv  qword [0x10087090]     ; 100.0
//! 100082ce  fmul  qword [0x10087098]     ; 65.0
//! 100082d4  call  ftol                   ; -> ai + 0x1B0
//! ```
//!
//! `65.0` is not an arbitrary constant: it is the **second recovered heat
//! threshold**, the one at which the original's heat rules start to bite. So a
//! pilot record holds a percentage *of that threshold*, and the field is a heat
//! tolerance rather than a heat limit.
//!
//! See `docs/behavior/ai-weapon-decisions.md`.

/// The divisor the spawn path applies to the authored heat percentage.
pub const HEAT_TOLERANCE_DIVISOR: f32 = 100.0;

/// The heat threshold the percentage is taken *of*.
///
/// The same `65` as [`crate::heat`]'s second band, which is what makes the
/// percentage readable as a tolerance rather than as an unrelated scale.
pub const HEAT_TOLERANCE_REFERENCE: f32 = 65.0;

/// One record of the compiled pilot table at `0x1008B2F8`, nine entries of
/// `0x1C` bytes.
///
/// The record's first field is a pointer to an eight-byte name buffer that is
/// **zero in the shipped image** and filled at runtime, so the names are not
/// recoverable from the module and are not carried here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PilotRecord {
    /// Record `+0x04`, copied to actor `+0x1FE`. A distance in world units:
    /// zero, or 15,000 to 30,000 - a hundred and fifty to three hundred metres.
    pub distance: i32,
    /// Record `+0x08`, copied to actor `+0x192`.
    pub mode: i32,
    /// Record `+0x0C`: the heat tolerance as a **percentage**, before the scale.
    pub heat_tolerance_percent: i32,
    /// Record `+0x10`, copied to actor `+0x1B4` and compared against at
    /// `0x10005C5C`. A percentage in `15..=100`.
    pub percentage: i32,
    /// Record `+0x14`, copied to actor `+0x1BC`.
    pub flag_a: bool,
    /// Record `+0x18`, copied to actor `+0x1C0` (`0x10008309`).
    ///
    /// **Whether the pilot leads its target**: the firing dispatcher
    /// `0x10005370` reads it to choose between two **aim** routines, the
    /// leading one `0x100053AF` when set and the plain one `0x10005633` when
    /// not. Both select a weapon the same way; what differs is the aim (the
    /// lead `0x10005CAA`, the torso's pan by the led bearing, a one-degree
    /// window). Records 6 and 8 carry it. See [`crate::ai_lead`] (`RULE`
    /// 118); this was carried as "two weapon-selection paths" and read
    /// nowhere until then.
    pub leads: bool,
}

impl PilotRecord {
    /// The heat the actor will not fire past, as the spawn path computes it.
    ///
    /// `ftol` truncates toward zero, which is why this is a cast and not a round:
    /// 75 % of 65 is 48.75 and the actor gets **48**.
    #[must_use]
    pub fn heat_tolerance(&self) -> f32 {
        let scaled =
            self.heat_tolerance_percent as f32 / HEAT_TOLERANCE_DIVISOR * HEAT_TOLERANCE_REFERENCE;
        scaled.trunc()
    }
}

const fn pilot(
    distance: i32,
    mode: i32,
    heat_tolerance_percent: i32,
    percentage: i32,
    flag_a: bool,
    leads: bool,
) -> PilotRecord {
    PilotRecord {
        distance,
        mode,
        heat_tolerance_percent,
        percentage,
        flag_a,
        leads,
    }
}

/// The nine records, in table order. Index 0 is what an unauthored slot 6 gets.
pub const PILOTS: [PilotRecord; 9] = [
    pilot(0, 0, 75, 25, false, false),
    pilot(20_000, 0, 75, 25, false, false),
    pilot(20_000, 1, 100, 15, false, false),
    pilot(15_000, 2, 75, 25, true, false),
    pilot(15_000, 2, 75, 60, false, false),
    pilot(25_000, 0, 75, 100, false, false),
    pilot(15_000, 0, 80, 85, false, true),
    pilot(25_000, 0, 75, 25, false, false),
    pilot(30_000, 0, 75, 35, false, true),
];

/// The record an actor's configuration slot 6 selects.
///
/// **Out of range falls back to record 0**, which is also what an unauthored
/// slot gets: the spawn path substitutes zero for a zero slot and the table has
/// no bounds check, so an index past the end reads whatever follows the table.
/// Reproducing that would be reproducing a latent bug rather than a rule, and
/// every shipped record is in range.
#[must_use]
pub fn record(index: u8) -> &'static PilotRecord {
    PILOTS.get(usize::from(index)).unwrap_or(&PILOTS[0])
}

/// The three-way behaviour preset configuration slot 5 selects.
///
/// Each case writes the same three actor fields; only their values differ. The
/// fields are carried by name where one is understood and by offset where it is
/// not, because two of the three have no traced reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BehaviourPreset {
    /// Actor `+0x1A8`. No traced reader.
    pub field_1a8: i32,
    /// Actor `+0x1AC`, compared against at `0x100626FA` - inside the
    /// combat-manoeuvre selector this project already reproduces.
    pub manoeuvre_threshold: i32,
    /// Actor `+0x1B8`. No traced reader.
    pub field_1b8: i32,
}

/// The three presets, indexed by configuration slot 5.
///
/// Anything other than `0`, `1` or `2` leaves all three fields at whatever the
/// actor was constructed with, which is the recovered `default` arm: the switch
/// simply falls through.
pub const PRESETS: [BehaviourPreset; 3] = [
    BehaviourPreset {
        field_1a8: 1,
        manoeuvre_threshold: 0x21,
        field_1b8: 0,
    },
    BehaviourPreset {
        field_1a8: 1,
        manoeuvre_threshold: 0x21,
        field_1b8: 2,
    },
    BehaviourPreset {
        field_1a8: 0,
        manoeuvre_threshold: 0x64,
        field_1b8: 2,
    },
];

/// The preset an actor's configuration slot 5 selects, or `None` for a slot the
/// switch does not name.
#[must_use]
pub fn preset(index: u8) -> Option<&'static BehaviourPreset> {
    PRESETS.get(usize::from(index))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nine records, and the table is bounded by its own descriptor.
    #[test]
    fn the_table_holds_nine_records() {
        assert_eq!(PILOTS.len(), 9);
    }

    /// **The heat tolerance truncates**, because the spawn path ends in `ftol`.
    /// Rounding instead would give a pilot one more point of heat than authored,
    /// which is exactly the sort of off-by-one that never shows up in play.
    #[test]
    fn the_heat_tolerance_is_a_truncated_percentage_of_the_second_band() {
        assert_eq!(PILOTS[0].heat_tolerance_percent, 75);
        assert_eq!(PILOTS[0].heat_tolerance(), 48.0, "75% of 65 is 48.75");
        assert_eq!(record(2).heat_tolerance(), 65.0, "100% of 65");
        assert_eq!(record(6).heat_tolerance(), 52.0, "80% of 65");
    }

    /// Every authored tolerance sits inside the recovered heat bands rather than
    /// above them, which is the check that `65` is the right reference: taken
    /// against `100` the tolerances would all exceed the shutdown threshold and
    /// the gate would never fire.
    #[test]
    fn every_tolerance_lands_inside_the_heat_bands() {
        for pilot in &PILOTS {
            let tolerance = pilot.heat_tolerance();
            assert!(
                (40.0..=65.0).contains(&tolerance),
                "{tolerance} is outside the first and second heat bands"
            );
        }
    }

    /// An index past the table falls back to record 0 rather than reading past
    /// the end, which is what the original would do.
    #[test]
    fn an_index_past_the_table_falls_back_to_the_first_record() {
        assert_eq!(record(8), &PILOTS[8]);
        assert_eq!(record(9), &PILOTS[0]);
        assert_eq!(record(255), &PILOTS[0]);
    }

    /// Two of the nine take the alternate weapon-selection path, and it is those
    /// two. Worth pinning because the flag decides which of two functions runs.
    #[test]
    fn two_records_lead_their_target() {
        let alternates: Vec<usize> = PILOTS
            .iter()
            .enumerate()
            .filter(|(_, pilot)| pilot.leads)
            .map(|(index, _)| index)
            .collect();
        assert_eq!(alternates, [6, 8]);
    }

    /// Three presets, and a slot the switch does not name selects none.
    #[test]
    fn the_preset_switch_names_exactly_three_cases() {
        assert!(preset(0).is_some());
        assert!(preset(2).is_some());
        assert!(preset(3).is_none());
        assert_eq!(preset(2).unwrap().manoeuvre_threshold, 0x64);
        assert_eq!(preset(0).unwrap().manoeuvre_threshold, 0x21);
    }
}
