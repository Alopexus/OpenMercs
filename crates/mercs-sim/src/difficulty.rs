//! **The original's difficulty** (wave 5, D6; ADR section a placeholder; the
//! owner's "medium as the default, old Enhanced careers' 2.0 becoming 1.0,
//! and the setting per career" of 2026-10-19, after the stage 7 research
//! read). A recovery, in both presets.
//!
//! **What both original builds do**, address for address (16-bit
//! `mercsw.dll`, 8-bit `MERCSW.DLL`). The level is `mw2dif.cfg` byte `+5`,
//! `0` EASY, `1` MEDIUM (shipped), `2` HARD, read at every mission load. It
//! has six readers in each build, and this module carries the four that
//! decide a fight:
//!
//! - **Armour, once, at spawn**, on the stored value: the constructor
//!   `0x1002F9E0` sets the three multipliers at `0x1002FA21`-`0x1002FA93`
//!   (8-bit `0x10022518`-`0x10022561`) and multiplies each section's front
//!   and rear armour, `+0x00` and `+0x04`, at `0x1003037A`-`0x10030424`
//!   (8-bit `0x10022A7F`-`0x10022ADB`). Internal structure, `+0x08`, is
//!   never touched; nothing scales a hit. The local player takes `x4` at
//!   every level; a friendly actor (`STAR` allegiance 0, `0x1002A7C1`)
//!   `x3`/`x3`/`x4`; everyone else, opposing and neutral, `x1`/`x3`/`x4`.
//!   Every actor the `GPS` arm spawns takes it: Mechs, vehicles, aircraft
//!   and emplacements. A static building is not on this path.
//! - **The local player's heat dissipation** (`0x10030CBB`-`0x10030E95`,
//!   8-bit `0x10022F70`-`0x10023035`): `x1.4`/`x1.0`/`x0.9` in the middle
//!   temperature band, the only one a spawn ever reads (the `PLNT` record
//!   is reached after every `GPS` record in all 68 scenes, so the band reads
//!   the module's own `25`). Every AI actor `x1.0`.
//! - **EASY clears every AI actor's pilot record** to record 0
//!   (`0x10073393`-`0x100733A7`, 8-bit `0x10065587`-`0x1006559A`): after the
//!   `GPS` record's eight halfwords are copied, slot 6 is zeroed.
//! - **The level is divided back out** where armour is read as the
//!   chassis's own: the damage appearance, the mission-end export and the
//!   salvage node. [`crate::mech::ChassisSpec::armour_multiplier`] records it
//!   for them.
//!
//! **Who the player is.** The constructor compares the actor's index,
//! `actor+4`, with the local player's, `[0x100AEA48]`, which single player
//! sets to 0 (`0x10046924`). The index is a spawn counter (16-bit
//! `[0x100A6634]`, written only by its increment at `0x10071F22`; 8-bit
//! `[0x100836A4]`, `0x10064A05`), zero in a freshly loaded module and capped
//! at 60 actors, so the first actor spawned is the player. This project's
//! player is the first Mech of the closure's spawns, which the research's
//! census found in the player's group in every scene.
//!
//! **This project before `RULE` version 39** (a placeholder) carried none of
//! it: every recording made before then replays with no multiplier, as
//! `None` in [`crate::mission_runtime::StandIns::difficulty`].

use crate::ai::ActorAllegiance;
use crate::mech::MechState;

/// The original's three levels, `mw2dif.cfg` byte `+5`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Difficulty {
    /// `0`.
    Easy,
    /// `1`, the shipped level: the media's `mw2dif.cfg` and the shell's own
    /// `.data` copy of it both carry it.
    #[default]
    Medium,
    /// `2`; a network game forces it.
    Hard,
}

/// Which of the three multipliers an actor takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// The local player, `x4` at every level.
    Player,
    /// `STAR` allegiance 0: lancemates and allies.
    Friendly,
    /// Everyone else: opposing, neutral, and a side the reader could not
    /// name, since the original's test is "allegiance is 0" and nothing
    /// else.
    Other,
}

impl Standing {
    /// An AI actor's standing from its group's `STAR` allegiance.
    #[must_use]
    pub fn of(allegiance: Option<ActorAllegiance>) -> Self {
        match allegiance {
            Some(ActorAllegiance::PlayerAligned) => Self::Friendly,
            _ => Self::Other,
        }
    }
}

impl Difficulty {
    /// What an actor's front and rear armour is multiplied by at spawn.
    #[must_use]
    pub const fn armour_multiplier(self, standing: Standing) -> f32 {
        match (standing, self) {
            (Standing::Player, _) => 4.0,
            (Standing::Friendly, Self::Easy | Self::Medium) => 3.0,
            (Standing::Friendly, Self::Hard) => 4.0,
            (Standing::Other, Self::Easy) => 1.0,
            (Standing::Other, Self::Medium) => 3.0,
            (Standing::Other, Self::Hard) => 4.0,
        }
    }

    /// What the local player's heat dissipation is multiplied by at spawn,
    /// in the middle temperature band (`0x10087E18` 1.4, `E20` 1.0, `E24`
    /// 0.9). An AI actor's is never scaled.
    #[must_use]
    pub const fn player_dissipation_factor(self) -> f32 {
        match self {
            Self::Easy => 1.4,
            Self::Medium => 1.0,
            Self::Hard => 0.9,
        }
    }

    /// Whether every AI actor flies pilot record 0: EASY's.
    #[must_use]
    pub const fn clears_ai_pilot_records(self) -> bool {
        matches!(self, Self::Easy)
    }
}

/// **Apply the level to an actor as it spawns**: its front and rear armour
/// by its standing's multiplier and, for the player, its heat dissipation.
/// `None` is this project before `RULE` version 39: nothing changes.
///
/// Called once, on the freshly built Mech, before anything is fired at it:
/// the multiply is the original's "on the stored value", so a Mech launched
/// damaged has its remaining armour multiplied, and its undamaged figures
/// with it.
pub fn apply_at_spawn(mech: &mut MechState, difficulty: Option<Difficulty>, standing: Standing) {
    let Some(level) = difficulty else {
        return;
    };
    scale_armour(mech, level.armour_multiplier(standing));
    if standing == Standing::Player {
        mech.heat
            .scale_dissipation(level.player_dissipation_factor());
    }
}

/// Multiply a Mech's front and rear armour by `factor`, live, built and
/// undamaged alike, never its structure, and record the factor on its spec
/// so the readers that want the chassis's own figures can divide it back
/// out. Non-positive or non-finite factors are ignored.
pub fn scale_armour(mech: &mut MechState, factor: f32) {
    if !(factor.is_finite() && factor > 0.0) {
        return;
    }
    mech.spec.armour_multiplier *= factor;
    let built = mech.spec.sections.iter_mut();
    let live = mech.sections.iter_mut();
    let undamaged = mech.undamaged.iter_mut();
    for section in built.chain(live).chain(undamaged) {
        section.front_armor *= factor;
        section.rear_armor *= factor;
    }
    if let Some(at_death) = &mut mech.sections_at_death {
        for section in at_death {
            section.front_armor *= factor;
            section.rear_armor *= factor;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The research's table**, every cell: the player `x4` at every
    /// level, friendly `3/3/4`, everyone else `1/3/4`.
    #[test]
    fn the_multipliers_are_the_original_s() {
        use Difficulty::{Easy, Hard, Medium};
        let table = [
            (Standing::Player, [4.0, 4.0, 4.0]),
            (Standing::Friendly, [3.0, 3.0, 4.0]),
            (Standing::Other, [1.0, 3.0, 4.0]),
        ];
        for (standing, factors) in table {
            for (level, factor) in [Easy, Medium, Hard].into_iter().zip(factors) {
                assert_eq!(
                    level.armour_multiplier(standing),
                    factor,
                    "{standing:?} {level:?}"
                );
            }
        }
        assert_eq!(Easy.player_dissipation_factor(), 1.4);
        assert_eq!(Medium.player_dissipation_factor(), 1.0);
        assert_eq!(Hard.player_dissipation_factor(), 0.9);
        assert!(Easy.clears_ai_pilot_records());
        assert!(!Medium.clears_ai_pilot_records());
        assert!(!Hard.clears_ai_pilot_records());
        assert_eq!(Difficulty::default(), Medium, "the shipped level");
    }

    /// **A neutral takes the enemy's multiplier**, and a side the reader
    /// could not name does too: the original tests "allegiance is 0".
    #[test]
    fn only_allegiance_zero_is_friendly() {
        assert_eq!(
            Standing::of(Some(ActorAllegiance::PlayerAligned)),
            Standing::Friendly
        );
        assert_eq!(
            Standing::of(Some(ActorAllegiance::Opposing)),
            Standing::Other
        );
        assert_eq!(
            Standing::of(Some(ActorAllegiance::Neutral)),
            Standing::Other
        );
        assert_eq!(Standing::of(None), Standing::Other);
    }
}
