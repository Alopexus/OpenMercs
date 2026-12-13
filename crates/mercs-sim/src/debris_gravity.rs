//! **Debris thrown as fast as the map's gravity allows and falling at it**
//! (wave 5, R17b; the owner's Q14b of stage 12, told both builds throw a
//! debris card 1/g as fast and let it fall at the map's gravity where this
//! project throws and drops it as at 1 g on every map: "Follow both
//! originals.").
//!
//! **What both builds do.** One gravity a mission, from the planet record's
//! `+0x08` (16-bit `0x10070F49`-`0x10070F58` into `[0x10090148]`, the
//! authored 16.16 value times `1/65536` times `0.0296`; 8-bit
//! `0x1006404D`-`0x10064061` into `[0x1006EE30]`, the value times `0x794`
//! in 16.16, rounded), and its multiplier, that gravity over the compiled
//! `0.0296` (16-bit `0x1001F56E`-`0x1001F57A` into `[0x1009014C]`, run by
//! the mission set-up at `0x10046C81` after the world load at `0x10046C25`;
//! 8-bit `0x10015F5F`-`0x10015F73` into `[0x1006EE34]`, `(gravity << 16) /
//! 0x794`). The debris mover reads both:
//!
//! - **The fall.** Taking a mover (16-bit `0x10014B00`, 8-bit `0x1000EA90`)
//!   stamps the map's gravity, negated, into its `+0x20` (16-bit
//!   `0x10014BCA`, 8-bit `0x1000EB03`), and the tick integrates the vertical
//!   velocity under that (16-bit `0x10015177` into `0x100060A0`; 8-bit
//!   inline at `0x1000EFC5`-`0x1000EFFC`).
//! - **The throw.** `0x10014BDF` (8-bit `0x1000EB30`) divides each of the
//!   three Gaussian velocity draws by `1024 × multiplier` before scaling it
//!   (16-bit `fdivp` by `[0x100871A8] × [0x1009014C]` at `0x10014C12`,
//!   `0x10014C37`, `0x10014C61`, then `× [0x100871AC] = 4`; 8-bit `idiv` by
//!   `(multiplier << 10) >> 16` at `0x1000EB66`, `0x1000EB96`, `0x1000EBCB`,
//!   then `× 0x57E98` in 16.16). The spins are not divided.
//!
//! So on a map of multiplier `m` a card leaves `1/m` as fast and falls `m`
//! as hard: it rises `1/m²` as long and `1/m³` as high, and carries `1/m²`
//! as far in its first arc. On the three stations (`0.299988`) that is 3.33
//! times as fast, 11.1 times as long in the air and 37 times as high as on a
//! 1 g map. The multiplier's only other reader in either build is the spawn's
//! division of every actor's movement capacity (ADR 0097).
//!
//! **And the mover outlives its slot.** The card's effect slot lives the
//! record's 1,810 ticks; when they are up the pool update detaches and hides
//! the card's node and frees the slot (16-bit `0x10012AE1`-`0x10012B48`)
//! but **does not free its mover**: the mover reset (16-bit `0x1001553D`,
//! 8-bit `0x1000F3A0`) has five callers in each build and none is the pool
//! update. Only taking a mover, a slow landing (16-bit `0x10015364`, 8-bit
//! `0x1000F1C0`), a thrown part's end or destruction (`0x10014EB1` and
//! `0x10014FBA`; 8-bit `0x1000EDD0` and `0x1000EE80`) or the mission's
//! set-up (`0x1001549A`, 8-bit `0x1000F350`) resets one. The mover goes on carrying the hidden card, bouncing on the
//! shared coin and shedding its smoke, until it lands too slowly to bounce,
//! or until a new card is placed in the same slot, whose mover is found by
//! the node and reset (`0x10014B26`-`0x10014B89`). At 1 g almost every card
//! is at rest long before its slot expires; on a station most are still in
//! the air.
//!
//! **This project before** (`RULE` versions before 74): the mover's
//! compiled 1 g (`mercs_sim::effects::MOVER_GRAVITY`) and no multiplier on
//! every map, and the mover dropped with its slot. **It is not
//! presentation alone**: the movers take their draws from the simulation's
//! stream (six Gaussian draws a throw, a uniform coin each bounce, sixty
//! uniform draws for each cloud of smoke a card sheds within the viewer's
//! reach), and thrown parts are targets of the projectile sweep. So the rule
//! is a `RULE` byte (version 74, a placeholder), and every recording made
//! before it replays under [`DebrisGravity::OneG`].
//!
//! **Not followed here**: the 8-bit build's own constants, which differ
//! from the 16-bit build's this project follows on every map, the map's
//! gravity aside: its throw scales a deviate by `0x57E98` (5.4945) where the
//! 16-bit build scales by 4, its spin by `0x7E98` (0.4945) where the 16-bit
//! build's is 0.5, a landing quarters the vertical velocity (`sar 2` at
//! `0x1000F058`) where the 16-bit build halves it, and its divisor
//! truncates `1024 × multiplier` to an integer (307 on a station, against
//! 307.19). Recorded in ADR 0101 (a placeholder), not built.

use crate::movement::ClassicGravity;

/// **Which gravity a debris mover throws and falls by.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DebrisGravity {
    /// This project's rule before `RULE` version 74: the compiled 1 g on
    /// every map, thrown as at multiplier one, and the mover dropped when
    /// its card's slot expires.
    #[default]
    OneG,
    /// Both builds: thrown `1/m` as fast and falling at the map's gravity,
    /// and the mover carrying its hidden card on past its slot's life.
    Map,
}

impl DebrisGravity {
    /// The lever's word: `one` (`1g`, `before`, `off`) or `map` (`original`,
    /// `on`).
    #[must_use]
    pub fn from_lever(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "one" | "1g" | "before" | "off" => Some(Self::OneG),
            "map" | "original" | "on" => Some(Self::Map),
            _ => None,
        }
    }

    /// The gravity a mover is thrown and falls by on a map whose gravity is
    /// `map`: the map's under [`Self::Map`], multiplier one otherwise.
    #[must_use]
    pub fn mover_gravity(self, map: ClassicGravity) -> ClassicGravity {
        match self {
            Self::OneG => ClassicGravity::MULTIPLIER_ONE,
            Self::Map => map,
        }
    }

    /// Whether a card's mover goes on after its slot expires, as both
    /// builds' does.
    #[must_use]
    pub fn mover_outlives_slot(self) -> bool {
        matches!(self, Self::Map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_reads_its_words() {
        for word in ["one", "1g", "before", "OFF"] {
            assert_eq!(DebrisGravity::from_lever(word), Some(DebrisGravity::OneG));
        }
        for word in ["map", "original", " On "] {
            assert_eq!(DebrisGravity::from_lever(word), Some(DebrisGravity::Map));
        }
        assert_eq!(DebrisGravity::from_lever("nonsense"), None);
    }

    /// The rule before hands every map multiplier one; both builds' hands
    /// the map's own, so a 1 g map is the same under either.
    #[test]
    fn the_map_s_gravity_only_under_both_builds_rule() {
        let station = ClassicGravity::from_authored(19_660);
        assert_eq!(
            DebrisGravity::OneG.mover_gravity(station),
            ClassicGravity::MULTIPLIER_ONE
        );
        assert_eq!(DebrisGravity::Map.mover_gravity(station), station);
        let one = ClassicGravity::from_authored(65_536);
        assert_eq!(one, ClassicGravity::MULTIPLIER_ONE);
        assert_eq!(
            DebrisGravity::Map.mover_gravity(one),
            DebrisGravity::OneG.mover_gravity(one)
        );
        assert!(DebrisGravity::Map.mover_outlives_slot());
        assert!(!DebrisGravity::OneG.mover_outlives_slot());
    }
}
