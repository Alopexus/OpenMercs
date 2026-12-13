//! **A hot AI Mech seeks water** (item 11; the owner's answer of
//! 2026-10-26: "Seek it when hot ... only ... AI mechs with veteran or elite
//! AI values. Regular or lower skip this behaviour."; ADR 0103).
//!
//! An AI Mech of skill [`BEST_SKILLS`] (the skill byte, one best: 1 elite,
//! 2 veteran) whose heat reaches [`SEEK_FROM`] (the caution band) seeks the
//! nearest water within [`REACH`] (recipe 7's river or lake,
//! `ReliefSource::water_near`), walks into it, and stands with its feet
//! [`STANDING_DEPTH`] under until its heat falls below [`COOLED`] (the
//! warning band), cooled the faster by the water
//! ([`crate::water_cooling`]); then its own orders' legs take it on again.
//! A target pressing it (it is attacking one within [`PRESSED`]) lets it
//! fight instead, wherever it is, and it carries on seeking once the target
//! is gone.
//!
//! **Legs only, over the tick's integration**, as the wreck-clearance rule
//! (ADR 0036) is and after it, which keeps the right of way: the actor's
//! own input, state and targets are untouched, so it aims and fires as its
//! state says throughout. **No `RULE` version**: there is water only on
//! ground recipe 7 cuts, and every recording pins its recipe.

/// The skill bytes that seek water: elite (1) and veteran (2).
pub const BEST_SKILLS: std::ops::RangeInclusive<i8> = 1..=2;
/// The heat it starts seeking at: the caution band's 65.
pub const SEEK_FROM: f32 = crate::heat::CAUTION_THRESHOLD;
/// The heat it stops at: under the warning band's 40.
pub const COOLED: f32 = crate::heat::WARNING_THRESHOLD;
/// How far it looks for water: 300 m.
pub const REACH: f32 = 30_000.0;
/// A target it is attacking within this presses it: 300 m.
pub const PRESSED: f32 = 30_000.0;
/// How deep it walks in before it stands: 1.5 m over its feet.
pub const STANDING_DEPTH: f32 = 150.0;
/// Within this of the water's point it walks at half throttle: 20 m.
pub const SLOWING: f32 = 2_000.0;

/// **Whether it is seeking, after this tick's heat**: it starts at
/// [`SEEK_FROM`] and keeps on until it is under [`COOLED`]; a skill outside
/// [`BEST_SKILLS`] never does.
#[must_use]
pub fn seeking(was: bool, skill: i8, heat: f32) -> bool {
    if !BEST_SKILLS.contains(&crate::manoeuvre::clamp_skill(skill)) {
        return false;
    }
    if heat >= SEEK_FROM {
        true
    } else if heat < COOLED {
        false
    } else {
        was
    }
}

/// **Its throttle on the way**: none once its feet are [`STANDING_DEPTH`]
/// in, half within [`SLOWING`] of the water's point, full before.
#[must_use]
pub fn throttle(depth: f32, distance: f32) -> f32 {
    if depth >= STANDING_DEPTH {
        0.0
    } else if distance < SLOWING {
        0.5
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_best_pilots_seek_and_they_keep_on_until_cool() {
        assert!(seeking(false, 1, 65.0));
        assert!(seeking(false, 2, 70.0));
        assert!(!seeking(false, 3, 90.0), "a regular never seeks");
        assert!(!seeking(false, 6, 90.0));
        // Unauthored (0) is the reset's 1: elite.
        assert!(seeking(false, 0, 65.0));
        assert!(!seeking(false, 2, 64.0), "not before the caution band");
        assert!(seeking(true, 2, 41.0), "on until it is cool");
        assert!(!seeking(true, 2, 39.9));
    }

    #[test]
    fn it_stands_once_it_is_in() {
        assert_eq!(throttle(0.0, 50_000.0), 1.0);
        assert_eq!(throttle(50.0, 1_000.0), 0.5);
        assert_eq!(throttle(STANDING_DEPTH, 0.0), 0.0);
    }
}
