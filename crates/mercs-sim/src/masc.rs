//! **MASC, as the original flies it** (`RULE` version 147, ADR 0319;
//! `docs/behavior/masc-timing.md`).
//!
//! [`Masc::Original`] is Enhanced's column: the recovered rule, in both
//! Windows builds alike but for the malfunction's cost (below).
//! [`Masc::Absent`] is this project before the version, Classic's column
//! until the owner says otherwise, and every recording made before 147: the
//! equipment weighs and fills its slots and does nothing.
//!
//! # What the original does
//!
//! - **Who has it** (`0x100301E5`): construction walks every section's
//!   critical assignments and sets the Mech's flag `+0xE40 & 0x10` for any
//!   code of family 7,000 (7,000 to 7,049). Nothing ever clears it, so a
//!   lost MASC slot takes nothing from the pilot: [`fitted`].
//! - **The key** (`TOGGLE_MASC`, `v` in `GAMEKEY.MAP`; `0x10027437`) is a
//!   **toggle**, and a request: the handler stores one flag, and the player's
//!   pass spends it only in lifecycle state 2 (`0x1003B97C`), so a press
//!   made while the Mech is down waits for the reactor. It flips the
//!   module's one switch `[0x100AD350]` and plays a sound. Engaging, the
//!   computer says *MASC engaged*; disengaging it is silent, because the
//!   line is posted with suffix 0, on which the poster returns at once
//!   (`0x10010ABD`). Without the equipment the message bar says *Not equipped
//!   with MASC.* and nothing else happens.
//! - **The speed** (`0x1003B137`): the drive's target, after the reverse's
//!   halving, times 1.5. **The local player's Mech alone**: no AI Mech ever
//!   uses its MASC. It is left out while a jump is commanded (`0x1003B01F`),
//!   and it is taken **only while the walk cycle stands on a key flagged
//!   `0x010`** (`actor[+0x80] & 2`, `0x1003B02E`), which is two keys of the
//!   six of a stride, the ones after each footfall. So the drive is pushed
//!   twice a stride and falls back between, and the half-second response
//!   smooths that into about a sixth more speed, not a half.
//! - **The malfunction** (`0x1003B03F`), inside the same block and before
//!   the speed: once more than 181 ticks have passed since the last roll,
//!   `random_mod(60) == 12`. It costs half the heat the Mech carries at that
//!   moment, on top of it (`+0xDCC`; the 8-bit build adds a quarter), and
//!   MASC goes off, with a sound and *MASC malfunction.* on the bar. The
//!   pilot can engage it again at once. One entry of the random table's 127
//!   satisfies the roll, so it comes about once in 127 of them.
//! - **No heat of its own and no timer.** The heat the drive makes follows
//!   the throttle, which MASC does not move. The charge at `+0xDF4` and its
//!   1,810 ticks are the jump jets' alone (`docs/behavior/boost-timer.md`):
//!   a Mech with both spends nothing of its jets on MASC.

use crate::mech::{MechInput, MechState};

/// **Whether a pilot's MASC works** (`RULE` version 147, ADR 0319).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Masc {
    /// The equipment does nothing and the key is dead: this project before
    /// the version, every recording made before it, and Classic's column.
    #[default]
    Absent,
    /// The original's, as recovered: Enhanced's column.
    Original,
}

impl Masc {
    /// Whether the key and the drive are the original's.
    #[must_use]
    pub fn works(self) -> bool {
        self == Self::Original
    }
}

/// The equipment family's first code, and one past its last: construction's
/// own bounds (`0x100301E5`, `0x100301FF`).
const FAMILY: std::ops::Range<u16> = 7_000..7_050;

/// What the drive's target takes while MASC pushes (`0x1003B15C`: the target
/// over two, added to itself).
pub const SPEED_FACTOR: f32 = 1.5;

/// A roll is made once **more than** this many ticks have passed since the
/// last (`0x1003B062`, `jle`): a second.
pub const ROLL_TICKS: i32 = 0xB5;

/// The malfunction's roll, `random_mod(60) == 12` (`0x1003B07A`).
pub const ROLL_BOUND: i32 = 0x3C;
/// See [`ROLL_BOUND`].
pub const ROLL_FAILS_ON: i32 = 0xC;

/// What a malfunction multiplies the Mech's current heat by (`0x1003B0E6`:
/// half of it added; the 8-bit build's `sar 2` adds a quarter).
pub const MALFUNCTION_HEAT_FACTOR: f32 = 1.5;

/// The message bar's words for a malfunction (`0x10099FFC`).
pub const MALFUNCTION_TEXT: &str = "MASC malfunction.";
/// And for the key on a Mech without the equipment (`0x1009A010`).
pub const NOT_EQUIPPED_TEXT: &str = "Not equipped with MASC.";
/// How long each stands there: `0x10042D4E(text, 1, 0x16A, 0x32)`.
pub const TEXT_TICKS: i32 = 0x16A;

/// **Whether a chassis was built with MASC**: any critical assignment of the
/// family in any section, as its configuration authors them. The Mech's
/// later losses are not asked, as the original's flag is never cleared.
#[must_use]
pub fn fitted(critical_slots: &[Vec<u16>]) -> bool {
    critical_slots
        .iter()
        .flatten()
        .any(|code| FAMILY.contains(code))
}

/// **A pilot's MASC**, on a Mech that has it under [`Masc::Original`]
/// ([`MechState::masc`]); `None` everywhere else.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MascState {
    /// `[0x100AD350]`: engaged by the key, disengaged by it or by a
    /// malfunction. A shutdown leaves it as it is.
    pub engaged: bool,
    /// `[0x100AD34C]`: a press not spent yet.
    pub requested: bool,
    /// `[0x100AD374]`: the Mech's tick at the last malfunction roll, `0`
    /// before any.
    pub last_roll: i32,
    /// Whether the last update's drive took [`SPEED_FACTOR`], for what reads
    /// the commanded speed between updates.
    pub pushing: bool,
}

impl MechState {
    /// **Whether MASC acts on this update**, the original's gates in its own
    /// order: engaged, no jump commanded, and the walk cycle on a key that
    /// raises the event. Read before the update steps the cycle, as the
    /// control update runs before the sequencer's task.
    #[must_use]
    pub fn masc_acts(&self, jump_command: bool) -> bool {
        self.masc.is_some_and(|masc| masc.engaged)
            && !self.destroyed
            && !jump_command
            && self
                .gait_cycle
                .as_ref()
                .is_some_and(crate::animation::GaitCycle::raises_actor_bit_1)
    }

    /// **Whether a malfunction roll is due on the update `input` is about to
    /// make**, and the time of it taken: the gates of [`Self::masc_acts`],
    /// [`ROLL_TICKS`] since the last. The caller draws, from the stream the
    /// whole mission shares.
    pub fn masc_roll_due(&mut self, input: &MechInput) -> bool {
        let jump_command = self.jump_commanded(input);
        if !self.masc_acts(jump_command) {
            return false;
        }
        // The clock the update about to run will read.
        let now = self.ticks + 1;
        let Some(masc) = self.masc.as_mut() else {
            return false;
        };
        if now - masc.last_roll <= ROLL_TICKS {
            return false;
        }
        masc.last_roll = now;
        true
    }

    /// **The malfunction's cost** ([`MALFUNCTION_HEAT_FACTOR`]), and MASC
    /// off.
    pub fn masc_malfunctions(&mut self) {
        self.heat.current *= MALFUNCTION_HEAT_FACTOR;
        if let Some(masc) = self.masc.as_mut() {
            masc.engaged = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The family's bounds are construction's, and any section will do.
    #[test]
    fn a_mech_has_masc_by_any_slot_of_the_family() {
        for (code, has) in [
            (6_999, false),
            (7_000, true),
            (7_049, true),
            (7_050, false),
            (17_000, false),
        ] {
            assert_eq!(fitted(&[vec![], vec![8_000, code]]), has, "{code}");
        }
        assert!(!fitted(&[]));
    }

    /// **One entry of the original's 127 fails the roll**, so a malfunction
    /// comes about once in 127 rolls however the cursor stands.
    #[test]
    fn one_draw_in_the_table_is_a_malfunction() {
        let mut random = crate::random::ClassicRandom::new();
        let fails = (0..crate::random::TABLE_LEN)
            .filter(|_| random.modulo(ROLL_BOUND) == ROLL_FAILS_ON)
            .count();
        assert_eq!(fails, 1);
    }
}
