//! **The anti-missile system** (`RULE` version 112, ADR 0227; the owner,
//! 2026-12-04: "We do need to recover the AMS behaviour for as the original
//! does it, (classic and enhanced) and tune for enhanced").
//!
//! **What both original builds do** (16-bit `0x1000CC95` detector,
//! `0x1000CE3F` fire, `0x1000D08B` intercept; 8-bit `0x10008C30`,
//! `0x10008D90`, `0x10008F10`; `docs/behavior/weapons-and-projectiles.md`,
//! *The anti-missile system*). The `AMS` and `cAMS` records are the only two
//! whose `+0x00` slot is filled: the weapon update calls it on every slot
//! every update, and on a ready slot it looks for a missile (a live shot of
//! type 3, 4, 9, 10 or 12) **closing** on its owner (its velocity toward the
//! owner's body origin), within [`DETECT_UNITS`], fired by an actor whose
//! relation to the player differs from the owner's. One opens a cycle of
//! the record's 24 rounds. The cycle's cadence (11 ticks) calls the fire
//! method in place of a projectile: it takes one to five rounds
//! (`random_mod(5) + 1`, spent from the cycle and the bin), plays the
//! record's two effects and its sound, and runs **the intercept**: every
//! eligible missile not yet rolled is rolled once ([`roll`]) for a **kill
//! distance**, and one inside a positive kill distance of the calling owner
//! is **shot down** at the next pool update, its terminal effect played
//! where it is, delivering nothing to the actor it was locked on (an Arrow
//! IV's effect still splashes). No heat; an empty bin kills the slot for the
//! mission. The roll is the missile's, once, whichever AMS made it: every
//! AMS tests the same kill distance against its own owner's distance.
//!
//! **This project before** ([`AntiMissile::Absent`], every recording made
//! before `RULE` 112, `MERCS_AMS=absent`): an `AMS` mount is an ordinary pool
//! weapon no key selects, an alpha strike fires it as 24 zero-damage tracers
//! along the aim, and nothing intercepts a missile.
//!
//! **Recovered** (Classic's column): the original's, odds and all (a pass of
//! `random_mod(100) <= 75`, 99 of the random table's 127 entries).
//! **Tuned** (Enhanced's column): the same interceptor with the owner's odds
//! per missile ([`odds`]): very effective against an Arrow IV, reasonably
//! against LRMs and SRMs.
//!
//! **Not reproduced**: the dodge offer the detector makes for every missile
//! it finds (`0x10064F91`, which this project has for neither caller); a
//! held fire key reloading a cycle as it ends (the hold quirk); `TOGGLE_AMS`;
//! the fire method's null muzzle; the effects placed at the muzzle (here at
//! the owner's body origin); a shot-down missile locked on a static striking
//! it (this project's arrival ignores a static's handle too).

use crate::movement::Vector3;
use crate::random::ClassicRandom;

/// Which anti-missile system runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AntiMissile {
    /// **This project before `RULE` 112**: an `AMS` is an ordinary gun no
    /// key selects, and nothing intercepts a missile.
    #[default]
    Absent,
    /// **Both builds'** interceptor and odds. Classic's column.
    Recovered,
    /// The interceptor with **Enhanced's odds** per missile ([`odds`]).
    /// Enhanced's column.
    Tuned,
}

impl AntiMissile {
    /// Whether an AMS slot is the runtime's interceptor rather than a gun.
    #[must_use]
    pub fn intercepts(self) -> bool {
        self != Self::Absent
    }
}

/// How far a missile may be for the detector, the roll and the kill:
/// `50,000` units, 500 m.
pub const DETECT_UNITS: f32 = 50_000.0;
/// Inside this a missile is never rolled for a kill: `2,500` units, 25 m.
pub const IMMUNE_UNITS: f32 = 2_500.0;
/// The kill distance's step: `100` units.
pub const STEP_UNITS: f32 = 100.0;
/// The original's pass: `random_mod(100) <= 75` (99 of the table's 127).
pub const RECOVERED_ODDS: i32 = 75;
/// What a kill distance not yet rolled holds (the pool's reset).
pub const UNROLLED: f32 = -1.0;

/// **Enhanced's odds** (the pass is `random_mod(100) <= odds`) by missile:
/// an Arrow IV (type 10), an LRM (type 4 but a Streak's), and the rest (the
/// SRMs and Streaks, NARC, the torpedo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tuning {
    pub arrow: i32,
    pub lrm: i32,
    pub srm: i32,
}

/// **Enhanced's odds as the build carries them**: an Arrow IV every time
/// (very effective), an LRM or an SRM about half the time (reasonably).
/// Tuned with `mercs-session`'s `missile_juke`
/// (`the_anti_missile_system_against_each_missile`, ADR 0227).
pub const TUNED: Tuning = Tuning {
    arrow: 99,
    lrm: 50,
    srm: 50,
};

/// **The odds a missile is rolled with**: both builds' 75 for every missile
/// under [`AntiMissile::Recovered`]; under [`AntiMissile::Tuned`] `tuning`'s
/// for its kind.
#[must_use]
pub fn odds(rule: AntiMissile, tuning: Tuning, weapon_type: i32, streak: bool) -> i32 {
    match rule {
        AntiMissile::Absent | AntiMissile::Recovered => RECOVERED_ODDS,
        AntiMissile::Tuned => match weapon_type {
            10 => tuning.arrow,
            4 if !streak => tuning.lrm,
            _ => tuning.srm,
        },
    }
}

/// Whether a shot of `weapon_type` is a missile an AMS sees: the trail
/// types 3, 4, 9, 10 and 12.
#[must_use]
pub fn is_missile(weapon_type: i32) -> bool {
    crate::projectiles::sheds_trail(weapon_type)
}

/// **The one length every test uses**: the octagonal estimate in three
/// dimensions (`0x100461FE`), from the owner's body origin to the missile.
#[must_use]
pub fn distance(owner: Vector3, missile: Vector3) -> f32 {
    crate::projectiles::octagonal_length(Vector3 {
        x: owner.x - missile.x,
        y: owner.y - missile.y,
        z: owner.z - missile.z,
    })
}

/// **Whether a missile is closing** on the owner: its velocity has a
/// positive component toward the owner, strictly.
#[must_use]
pub fn closing(owner: Vector3, missile: Vector3, velocity: Vector3) -> bool {
    velocity.x * (owner.x - missile.x)
        + velocity.y * (owner.y - missile.y)
        + velocity.z * (owner.z - missile.z)
        > 0.0
}

/// **The roll** (`0x1000D08B`), for a missile not yet rolled at distance `d`:
/// within [`IMMUNE_UNITS`] a kill distance of 0 (immune), drawing nothing;
/// otherwise, closing, a pass of `random_mod(100) <= odds` gives
/// `2,500 + 100 * random_mod(trunc((d - 2,500) / 100))` (exactly 2,500 under
/// 100 units past it) and a fail 0; not closing, nothing yet (`None`).
pub fn roll(d: f32, closing: bool, odds: i32, random: &mut ClassicRandom) -> Option<f32> {
    let past = d - IMMUNE_UNITS;
    if past <= 0.0 {
        return Some(0.0);
    }
    if !closing {
        return None;
    }
    if random.modulo(100) > odds {
        return Some(0.0);
    }
    if past < STEP_UNITS {
        return Some(IMMUNE_UNITS);
    }
    #[allow(clippy::cast_possible_truncation)]
    let steps = (past / STEP_UNITS) as i32;
    #[allow(clippy::cast_precision_loss)]
    let at = IMMUNE_UNITS + STEP_UNITS * random.modulo(steps) as f32;
    Some(at)
}

/// **Whether a rolled missile is shot down** by an AMS whose owner is `d`
/// from it: a positive kill distance it is inside.
#[must_use]
pub fn shot_down(kill: f32, d: f32) -> bool {
    kill > 0.0 && d <= kill
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// **The roll**: inside 25 m immune with no draw; not closing, not yet;
    /// closing, a kill distance between 25 m and the missile, on the
    /// table's whole steps, or 0 on a failed pass.
    #[test]
    fn a_missile_is_rolled_once_for_a_kill_distance() {
        let mut random = ClassicRandom::new();
        let before = random.clone();
        assert_eq!(roll(2_400.0, true, 75, &mut random), Some(0.0));
        assert_eq!(roll(30_000.0, false, 75, &mut random), None);
        assert_eq!(random, before, "neither drew");
        let mut kills = 0;
        let mut fails = 0;
        for _ in 0..127 {
            match roll(30_000.0, true, 75, &mut random) {
                Some(k) if k > 0.0 => {
                    kills += 1;
                    assert!((IMMUNE_UNITS..30_000.0).contains(&k), "{k}");
                    assert_eq!((k - IMMUNE_UNITS) % STEP_UNITS, 0.0, "{k}");
                }
                Some(_) => fails += 1,
                None => panic!("closing always rolls"),
            }
        }
        assert!(kills > fails, "{kills} kills, {fails} fails");
        assert_eq!(roll(2_550.0, true, 100, &mut random), Some(IMMUNE_UNITS));
    }

    /// **The distance is the octagonal estimate; closing is strict.**
    #[test]
    fn the_tests_use_the_octagonal_length_and_a_strict_closing() {
        assert_eq!(distance(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1_000.0)), 1_000.0);
        assert_eq!(distance(v(0.0, 0.0, 0.0), v(400.0, 0.0, 1_000.0)), 1_100.0);
        let owner = v(0.0, 0.0, 0.0);
        assert!(closing(owner, v(0.0, 0.0, 1_000.0), v(0.0, 0.0, -100.0)));
        assert!(!closing(owner, v(0.0, 0.0, 1_000.0), v(100.0, 0.0, 0.0)));
        assert!(!closing(owner, v(0.0, 0.0, 1_000.0), v(0.0, 0.0, 100.0)));
        assert!(shot_down(5_000.0, 4_000.0));
        assert!(!shot_down(5_000.0, 6_000.0));
        assert!(!shot_down(0.0, 0.0), "immune");
        assert!(!shot_down(UNROLLED, 0.0), "not rolled");
    }

    /// **Recovered is the original's 75 for every missile**; tuned gives
    /// the Arrow IV the best.
    #[test]
    fn the_odds_are_the_originals_or_the_owners() {
        for t in [3, 4, 9, 10, 12] {
            assert_eq!(
                odds(AntiMissile::Recovered, TUNED, t, false),
                RECOVERED_ODDS
            );
        }
        assert_eq!(odds(AntiMissile::Tuned, TUNED, 10, false), TUNED.arrow);
        assert_eq!(odds(AntiMissile::Tuned, TUNED, 4, false), TUNED.lrm);
        assert_eq!(
            odds(AntiMissile::Tuned, TUNED, 4, true),
            TUNED.srm,
            "a Streak"
        );
        assert_eq!(odds(AntiMissile::Tuned, TUNED, 3, false), TUNED.srm);
    }
}
