//! **bet2's three LBTs stay in the fight** (wave 5, R15t; `RULE` version 72,
//! a placeholder; the owner's Q3 and 3b of stage 12, 2026-10-24: "Could we
//! perhaps have that one be a bit braver in this instance? after all, it's a
//! three on one scenario there before the player arrives", and "We need these
//! three hostiles to not flee under any cirumstances, else they botch the
//! mission.").
//!
//! **What both builds do.** bet2scn1's group 2 is three opposing LBTs round
//! the player-aligned Draconis MBT (group 4, [`crate::bet2_tank`]). No `AIT`
//! table names state 4, `flee`, as a destination, in either archive: the
//! one way an actor of theirs comes to flee is **the withdrawal** on the
//! tail of the manoeuvre dispatch (16-bit `0x1006263C`-`0x10062733`, 8-bit
//! `0x10048E8F`-`0x10048F3A`). Once the actor has weapons and none of them
//! can fire (16-bit `0x10064C70` over `0x10006032`, 8-bit `0x1004AA10` over
//! `0x10003B20`: every weapon destroyed, or every one that needs a bin out
//! of rounds), is not committed to a move, not on the suicide run and not
//! already fleeing, it draws; a vehicle is never elite (`SkillFlags`' bit 5
//! asks class 1), and it cannot jump, so the draw always asks the
//! withdrawal, and the change enters `flee` aimed at its persistent target
//! (16-bit `0x10062B0C` into `0x1000AF67`, 8-bit `0x10049310` into
//! `0x100076C0`), writing its order flags to 1 (16-bit `0x10062B17`, 8-bit
//! `0x10049318`). `DEFLT`'s `flee` rule then lets it go idle once its target
//! is farther than 1,000 m, and the flags keep it deaf to the reactive
//! search (`crate::player_attack`), so it stays out there.
//!
//! **The departure** (both presets): under [`LbtFlee::Never`] an actor of
//! a group [`LBTS`] names for the scene never takes the withdrawal: its
//! last resort is not drawn at all ([`stays`]), so it stays in the state it
//! is in, pursuing its target with nothing to fire. Nothing else changes for
//! it. The work assignment's leave-area kind (`0x2000`) is the only other
//! way into `flee` in both builds, and this project assigns nobody under it
//! (its eligibility mode is refused); bet2's group 2 carries no such record.
//! [`LbtFlee::Authored`] is both builds', every recording made before the
//! version and `MERCS_LBT_FLEE=authored`.
//!
//! **Measured** (R15t, `r15_tank_tests`, the tank under both columns'
//! rules). In the owner's Classic flight LBT 1 withdrew at 13.6 s, its three
//! weapons destroyed by the tank at 168 of 240 armour. Under the rule it
//! stays and the tank destroys it at 16.2 s in every run; a scripted pilot
//! at his pace meets the tank at 89.9 s and completes the secondary objective
//! at 139.8 s (Enhanced) and 128.2 s (Classic), where the withdrawal had him
//! hunt the fled LBT to 229.4 and 206.0 s. See ADR 0093, section 8.

use crate::mission_runtime::MissionRuntime;

/// **Whether bet2's LBTs may withdraw into `flee`.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LbtFlee {
    /// Both builds': the withdrawal once none of its weapons can fire.
    #[default]
    Authored,
    /// R15t (the owner: "these three hostiles to not flee under any
    /// cirumstances"): never; the last resort is not drawn for them.
    Never,
}

/// The scenes and groups the rule reaches: bet2's three LBTs, group 2 (the
/// owner named them alone).
pub const LBTS: &[(&str, u8)] = &[("bet2scn1", 2)];

/// **The rule in force on a runtime**, with what it refused.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LbtStay {
    /// The group whose actors never withdraw (`None`, both builds', by
    /// default).
    pub group: Option<u8>,
    /// The updates on which an actor of it would have drawn its last
    /// resort and did not.
    pub refused: u64,
    /// Each actor refused, as (AI index, the first tick).
    pub actors: Vec<(usize, i32)>,
}

/// **The rule for `scene`, once, at the mission's start**: under
/// [`LbtFlee::Never`] the group [`LBTS`] names for the scene is told to the
/// runtime. Returns that group.
pub fn apply(runtime: &mut MissionRuntime, scene: &str, flee: LbtFlee) -> Option<u8> {
    let group = LBTS
        .iter()
        .find(|(s, _)| s.eq_ignore_ascii_case(scene))
        .map(|(_, g)| *g)
        .filter(|_| flee == LbtFlee::Never);
    runtime.lbt_stay = LbtStay {
        group,
        ..LbtStay::default()
    };
    group
}

/// **Whether AI actor `index` stays rather than draw its last resort**, the
/// withdrawal for a vehicle: an actor of the runtime's
/// [`LbtStay::group`]. Counted.
pub fn stays(runtime: &mut MissionRuntime, index: usize) -> bool {
    let Some(group) = runtime.lbt_stay.group else {
        return false;
    };
    if runtime.ai.get(index).is_none_or(|a| a.group != group) {
        return false;
    }
    runtime.lbt_stay.refused += 1;
    if !runtime.lbt_stay.actors.iter().any(|(at, _)| *at == index) {
        let tick = runtime.tick;
        runtime.lbt_stay.actors.push((index, tick));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_bet2_s_group_is_named_and_only_under_never() {
        assert_eq!(LBTS, &[("bet2scn1", 2)]);
        assert_eq!(LbtFlee::default(), LbtFlee::Authored);
    }
}
