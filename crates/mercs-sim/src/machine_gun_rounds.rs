//! **Three rounds leave a machine gun's barrel for each unit of its
//! ammunition** (Enhanced's column, `RULE` version 138, ADR 0276; the owner
//! on checklist 10, line 7.2, the Executioner on `bet1scn1`: "could we
//! perhaps have three tracers leave the MG barrel for each unit of ammo spent
//! to align with the audio of the weapon fire for clan MGs and regular MGs?
//! The damage value should remain the same, perhaps spread across all three
//! rounds (and crit chance should remain the same also, meaning that it may
//! need to scale)").
//!
//! **A rule above the recovery.** The catalog's records, [`crate::weapons::paced`]
//! and the cadence loop ([`crate::weapons::update_slot`]) are untouched: a
//! machine gun's slot opens, fires and recycles as before, one trigger event,
//! one unit of ammunition and one recycle a cycle, and that cycle's one
//! projectile is the unit's first round. Under [`MachineGunRounds::Three`]
//! the slot then owes two more rounds, which leave [`ROUND_SPACING_TICKS`]
//! and twice that after the first, each aimed and placed on its own tick as
//! the first is ([`crate::mech::MechState`]'s weapon update), and each
//! carrying its share of the unit's damage ([`round_damage`]). Heat (none),
//! the bin's count and recycle stay unchanged. The HUD includes pending
//! rounds (checklist 11 E2); only the unit's first round is the cycle's first
//! (`FiredShot::first_of_cycle`), so the firing sound and the muzzle light
//! are still once a unit.
//!
//! **The spacing.** Enhanced's machine guns cycle every 60 ticks (0.331 s,
//! ADR 0176's balance pass), and both of the owner's loops (`Lmg loop HQ`,
//! `HMG Loop HQ`, ADR 0275) put a shot every 120 ms (8.35 and 8.32 a second
//! by their envelopes' spectra, lane mgtracer, 2026-12-11). Three rounds a
//! unit at 20 ticks (110.5 ms) is the even stream the 60-tick unit allows,
//! 9.05 rounds a second, the nearest the tick gives without breaking the
//! unit's own cycle (21.7 ticks, the loop's gap, would leave 22, 22 and 16).
//!
//! **The critical hit.** A blow that lands on a section whose armour is gone
//! rolls the breach-critical attempts once
//! (`MissionRuntime::breach_criticals`, recovered): at least one critical
//! with probability `P1 = 103636/390625 = 0.2653` (attempts while the count
//! is below a fresh draw of `0..5`, each a critical below 20 of 100). Three
//! rounds rolling it each would make that `1 - (1 - P1)^3 = 0.604`. So each
//! round's attempts are first gated ([`passes_critical_gate`]) with
//! probability `q = (1 - (1 - P1)^(1/3)) / P1 = 0.36811`: a round then has a
//! critical with probability `p = q P1 = 0.09766`, and a unit's three
//! rounds at least one with `1 - (1 - p)^3 = P1`, today's. The expected
//! number of criticals a unit becomes `3 q E1` for today's `E1`, 1.104
//! times (0.302 to 0.334 a blow on a breached section with criticals to
//! take). The gate is a hash of the impact's salt, not the table random, so
//! it adds no draw to the shared stream.

/// Whether a machine gun fires three rounds a unit (`RULE` version 138).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MachineGunRounds {
    /// One round a unit, as every build before. Classic except at 139, every
    /// recording made before `RULE` version 138, `MERCS_MG_ROUNDS=one`, and
    /// the runtime's default (harnesses, the soak).
    #[default]
    One,
    /// Three rounds a unit, 20 ticks apart, each a third of the unit's
    /// damage, each round's critical attempts gated. Enhanced's column.
    Three,
    /// Classic at RULE 139. Divide the mounted cycle into thirds.
    Cycle,
}

impl MachineGunRounds {
    /// The rounds one unit of a machine gun's ammunition fires.
    #[must_use]
    pub const fn rounds_a_unit(self) -> i32 {
        match self {
            Self::One => 1,
            Self::Three | Self::Cycle => ROUNDS_A_UNIT,
        }
    }
}

/// The rounds a unit fires under [`MachineGunRounds::Three`].
pub const ROUNDS_A_UNIT: i32 = 3;

/// The ticks between a unit's rounds: the machine gun's 60-tick cycle over
/// its three rounds, an even stream (see the module's *The spacing*).
pub const ROUND_SPACING_TICKS: i32 = 20;

/// The gate a round's breach-critical attempts pass, out of `2^32`:
/// `q = (1 - (1 - P1)^(1/3)) / P1` with `P1 = 103636/390625`, the chance of
/// at least one critical a blow (`0.368114379...`, times `2^32`, rounded).
pub const CRITICAL_GATE: u32 = 1_581_039_223;

/// **Whether catalog record `index` is a machine gun**, `MGun` or `cMGun`.
#[must_use]
pub fn is_machine_gun(index: u32) -> bool {
    crate::weapon_catalog::entry_at(index)
        .is_some_and(|record| matches!(record.name, "MGun" | "cMGun"))
}

/// **Whether a projectile's impact is a machine gun's round**: a ballistic
/// round (`weapon_type` 5) with the machine guns' impact (5) and damage to
/// do. The two machine guns are every record with that type and impact that
/// does damage (the anti-missile systems share both and do none; a test of
/// the balance pass counts them), and the impact carries no slot.
#[must_use]
pub fn is_machine_gun_round(weapon_type: i32, impact_effect: i32, damage: f32) -> bool {
    weapon_type == 5 && impact_effect == 5 && damage > 0.0
}

/// **Round `round` of a unit's `rounds`, its share of the unit's damage
/// `unit`**: a third each, the last taking what the others leave, so the
/// three sum to the unit exactly (0.5 is 0.16666667, 0.16666667 and
/// 0.16666666 in `f32`, which add to 0.5). One round a unit is the unit.
#[must_use]
pub fn round_damage(unit: f32, round: i32, rounds: i32) -> f32 {
    if rounds <= 1 {
        return unit;
    }
    let share = unit / rounds as f32;
    if round + 1 < rounds {
        share
    } else {
        unit - share * (rounds - 1) as f32
    }
}

/// **Whether a machine gun round's breach-critical attempts run**, from the
/// impact's salt (the tick and the impact's ordinal): a SplitMix64 of it
/// below [`CRITICAL_GATE`]. Reproduces on replay and draws nothing from the
/// table random.
#[must_use]
pub fn passes_critical_gate(salt: u64) -> bool {
    let mut z = salt.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 32) as u32) < CRITICAL_GATE
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The arithmetic the rule rests on**: the three shares sum to the
    /// unit exactly; the gate's constant is `q` of `2^32`; and a gated
    /// round's chance compounds over three to one blow's.
    #[test]
    fn three_rounds_hold_the_units_damage_and_critical_chance() {
        for unit in [0.5f32, 1.0, 0.1, 0.7] {
            let shares: Vec<f32> = (0..3).map(|r| round_damage(unit, r, 3)).collect();
            assert_eq!(shares[0] + shares[1] + shares[2], unit, "{unit}");
            assert_eq!(round_damage(unit, 0, 1), unit);
        }
        assert_eq!(round_damage(0.5, 0, 3), 0.166_666_67);
        assert_eq!(round_damage(0.5, 2, 3), 0.166_666_66);
        // One blow on a breached section: attempts while the count is below
        // a fresh 0..5, each a critical below 20 of 100.
        let mut alive = 1.0f64;
        let mut none = 0.0f64;
        for k in 0..5 {
            let go_on = if k < 4 { f64::from(4 - k) / 5.0 } else { 0.0 };
            none += alive * (1.0 - go_on) * 0.8f64.powi(k);
            alive *= go_on;
        }
        let p1 = 1.0 - none;
        assert!((p1 - 103_636.0 / 390_625.0).abs() < 1e-12, "{p1}");
        let q = (1.0 - (1.0 - p1).powf(1.0 / 3.0)) / p1;
        assert_eq!((q * 4_294_967_296.0).round() as u32, CRITICAL_GATE);
        let p = f64::from(CRITICAL_GATE) / 4_294_967_296.0 * p1;
        assert!((1.0 - (1.0 - p).powi(3) - p1).abs() < 1e-9);
        // The hash's gate passes its share over many salts.
        let passed = (0..200_000u64)
            .filter(|&tick| passes_critical_gate(tick.wrapping_mul(31)))
            .count();
        let share = passed as f64 / 200_000.0;
        assert!((share - q).abs() < 0.005, "{share} against {q}");
        assert_eq!(MachineGunRounds::default(), MachineGunRounds::One);
        assert_eq!(MachineGunRounds::Three.rounds_a_unit(), 3);
        let guns: Vec<u32> = (0..crate::weapon_catalog::CATALOG_LEN as u32)
            .filter(|&i| is_machine_gun(i))
            .collect();
        assert_eq!(guns, [10, 43]);
    }
}
