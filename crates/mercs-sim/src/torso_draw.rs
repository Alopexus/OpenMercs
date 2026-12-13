//! **A body hit's torso is drawn from the shared stream** (round nine's
//! vehicle-hits; `RULE` version 95, a placeholder; ADR 0167; the owner's
//! report that bet4scn1's SRM Carriers take an inconsistent amount of
//! damage, "perhaps not all hits are properly registering").
//!
//! **What both original builds do.** The general damage dispatcher (16-bit
//! `0x10037B59`) takes a location code `1..8`; code `3`, the body, is
//! resolved to the left, centre or right torso by `0x1005169C(3)` at
//! `0x10037C61`-`0x10037CA6` (`0` left, `1` centre, `2` right): one draw off
//! the shared 127-entry table, the stream every AI decision and every
//! critical takes from, after the dispatcher's opening refusals (the damage
//! master flag, the damage at or below zero, a code outside `1..8`) and
//! before any armour is touched. A direct hit on a part tagged to the
//! centre torso and the splash's third call both reach it with code 3.
//!
//! **What this project did instead** ([`TorsoDraw::Salted`], every
//! recording made before `RULE` version 95): a roll derived from the tick,
//! replay-safe without touching the stream, written when the table's
//! contents were untraced. As written it is `(tick + ordinal) % 3` for a
//! direct hit and `(tick + effect + ordinal) % 3` for a splash (31 and
//! 1,000,003 are both 1 modulo 3), so **every shot that lands on a tick of
//! the same residue modulo 3 goes to the same torso**. Every laser's and
//! autocannon's recycle is a multiple of three ticks, and so is every SRM's
//! and Streak's spacing within a volley, so a steady stream of fire from one
//! range lands on one torso again and again. On a vehicle whose body is its
//! only part tagged to a torso (bet4's SRM Carrier and Armored Scout), fire
//! that rolls a side torso empties it and then lands on nothing that
//! matters: the census (`mercs-app` `vehicle_hits::a_fight_against_each_vehicle`)
//! put 400 medium laser shots into a carrier from each of eight bearings and
//! killed it from none.
//!
//! [`TorsoDraw::Drawn`] is the original's draw, in both presets.

/// How a body hit, location code 3, picks its torso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TorsoDraw {
    /// This project before `RULE` version 95: a roll from the tick and the
    /// impact's ordinal, which repeats with the tick's residue modulo 3.
    #[default]
    Salted,
    /// **Both original builds'**: `0x1005169C(3)`, one draw off the shared
    /// stream, in the dispatcher.
    Drawn,
}

/// **The location code a body hit carries**: 3, the code the dispatcher
/// resolves over the three torsos.
pub const BODY_CODE: u16 = 3;

/// The roll [`TorsoDraw::Salted`] gave a code from its salt, `0..3`: the
/// stand-in this project used before `RULE` version 95, kept bit for bit so
/// recordings made before it replay.
#[must_use]
pub fn salted_roll(salt: u64, code: u16) -> u8 {
    u8::try_from(salt.wrapping_mul(31).wrapping_add(u64::from(code)) % 3).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The stand-in repeats with the tick modulo 3**: shots landing three
    /// ticks apart, or any multiple of three, at the same ordinal roll the
    /// same torso every time. A medium laser's recycle is 90 ticks.
    #[test]
    fn the_salted_roll_repeats_every_three_ticks() {
        let salt = |tick: u64, ordinal: u64| tick.wrapping_mul(31).wrapping_add(ordinal);
        for start in 0..3u64 {
            let first = salted_roll(salt(start, 0), BODY_CODE);
            for shot in 1..50u64 {
                assert_eq!(
                    salted_roll(salt(start + shot * 90, 0), BODY_CODE),
                    first,
                    "a laser at its recycle rolls one torso"
                );
            }
        }
    }
}
