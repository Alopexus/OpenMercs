//! **The held Mechs near one that is hit wake with it** (`RULE` 158, ADR
//! 0334; the report: a player with several ER PPCs stands far back on
//! `lut2scn1` and destroys the enemy before it powers up).
//!
//! **What both builds do.** A group the mission table parks powered down
//! ([`crate::held_wake`]) wakes when its record changes, when a hostile
//! comes inside a member's own range, and, one by one, when something
//! attacks one of them: the reactive acquisition (16-bit `0x10008A55` with
//! `0x1000A058`, 8-bit `0x100057D0` with `0x10006BE0`) turns the Mech that
//! was struck on whoever struck it, and nobody else. A player's attack is
//! marked by a direct hit alone, and the mark names one Mech at a time. So
//! from beyond their sight a company of held Mechs is taken apart one by
//! one, the rest asleep beside it: `lut2scn1`'s four stand 1,090 to
//! 1,210 m from the player's start, all within 130 m of one another, and
//! see 500 m.
//!
//! **The rule** ([`WakeTogether::Together`], Enhanced's column, on the
//! Luthien missions, [`wakes_in`]): when a pilot or one of his lance hits a
//! held hostile Mech, by a shot, its splash or a blow, every held Mech
//! hostile to him within [`REACH`] of it leaves its hold as if it had been
//! struck itself, and goes for whoever shot. The hit alone wakes: a Mech
//! that only woke wakes nobody.
//!
//! **Held** is powered down (state 10 or 11) under a hold its group's
//! record is still living through, one of the timed orders; a Mech some
//! rule shut down, a wreck, a vehicle and an emplacement are not. One whose
//! record makes it deaf to attack (`+0x17E`'s low bit) stays asleep, as it
//! does when it is struck itself.
//!
//! **It stays at it.** A group's record change moves every member of it
//! (`0x1000BA52`), and a hold's end is one: `lut2scn1`'s and `lut5scn1`'s, 90
//! and 160 s in, send theirs to break through the player's line to a marker
//! behind it, where they stand for good. So a Mech woken by this rule that is still after somebody when its orders change keeps at
//! it, and takes them up once it has had nobody to go for for
//! [`LET_GO_TICKS`], as the original's
//! own order wrapper leaves an actor that has something saved (`0x1000AE8F`).
//!
//! **Nothing is saved for later.** The reactive acquisition saves the state
//! it takes an actor from and goes back to it when the attacker is lost: a
//! Mech woken so would shut down again, its hold long over. Woken by this
//! rule it has nothing to go back to.
//!
//! [`WakeTogether::Alone`] is both builds': Classic's column and every
//! recording made before version 158. `MERCS_WAKE_TOGETHER=alone|together`.

/// **Whether the held Mechs near one that is hit wake with it.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WakeTogether {
    /// Each wakes for itself, as both builds': Classic's column, and every
    /// recording made before `RULE` version 158.
    #[default]
    Alone,
    /// Those within [`REACH`] of the one hit wake with it, where
    /// [`wakes_in`] says so: Enhanced's column.
    Together,
}

/// How far from the Mech that was hit the others wake, world units: 600 m.
pub const REACH: f32 = 60_000.0;

/// **Whether `scene` is one the rule is on for**: the Luthien missions
/// (`lut1` to `lut6`). Another planet's is added here.
#[must_use]
pub fn wakes_in(scene: &str) -> bool {
    let name = scene.as_bytes();
    name.len() > 3 && name[..3].eq_ignore_ascii_case(b"lut") && name[3].is_ascii_digit()
}

/// **What was hit asleep since the AI last ran, and who was woken for it.**
#[derive(Debug, Clone, Default)]
pub(crate) struct Alarms {
    /// Held AI actors hit, each with who hit it, by its shots' source.
    pub hits: Vec<(usize, u32)>,
    /// Those whose start-up is not to be heard: they woke with another whose
    /// is.
    pub unheard: Vec<usize>,
    /// The AI actors this rule woke.
    pub woken: Vec<Woken>,
}

/// One of the held Mechs this rule woke, until its orders have changed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Woken {
    pub index: usize,
    /// Whether its group's orders changed while it was after somebody.
    pub waiting: bool,
    /// How long it has been after nobody, ticks.
    pub idle: i32,
}

/// How long a woken Mech whose orders wait is after nobody before it takes
/// them, ticks: five seconds, so that a moment between two targets is not
/// the end of its fight.
pub const LET_GO_TICKS: i32 = 5 * 181;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_luthien_missions_alone_wake_together() {
        for scene in ["lut1scn1", "LUT2SCN1", "lut6scn1", "lut3scn2"] {
            assert!(wakes_in(scene), "{scene}");
        }
        for scene in ["lut", "wol1scn1", "bet5scn1", "", "luta", "sig2scn1"] {
            assert!(!wakes_in(scene), "{scene}");
        }
    }
}
