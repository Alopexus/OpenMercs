//! **Where a splash's heat goes: a field nothing reads** (wave 5's D9;
//! `RULE` version 59 and ADR 0085, placeholders; the owner's note of
//! 2026-10-22, "the flamer appears to proc against a target many many more
//! times than it should").
//!
//! **What both original builds do.** A projectile that strikes a Mech adds
//! its class's `+0x48` payload (the flamers 3, the PPCs 3.5, `cNUKE` 50) to
//! the struck Mech's heat input `+0xDC4`, once, when it dies on it (16-bit
//! `0x100114BA`-`0x100114D0`, 8-bit `0x1000BF70`-`0x1000BF7E`, 16.16 fixed
//! point there), between the physical update that zeroes `+0xDC4` and the
//! heat update that spends it (16-bit: the frame's `0x1001580A` calls each
//! actor's `+0x2C`, `0x1003880D`, zeroing it at `0x1003887F`; the projectile
//! walk `0x10010EB7`; then `0x10015869` calls `+0x30`, `0x1003A449`, whose
//! heat update `0x10035A9B` reads it at `0x10035B55`; 8-bit `0x1000F5D0`,
//! `0x1000BAD0`, `0x1000F610` in the same order). The splash sweep (16-bit
//! `0x10012B59`, 8-bit `0x1000D0B0`) multiplies the effect record's `+0x24`
//! heat by the frame's ticks and adds it to **`+0xDC8`** (16-bit
//! `0x10012CFF`-`0x10012D0B`, 8-bit `0x1000D1F8`-`0x1000D203`), and **no
//! other instruction in either build names `+0xDC8`** (a byte scan of each
//! image for the displacement finds those two and nothing else; no `lea`
//! or `add` of a base near it). So a splash's heat reaches no Mech's heat
//! in either build. Two records author it: 10, the flamer's and the
//! infernos' persistent fire (1/64 a tick for 905 ticks), and 22, the
//! nuke's blast (1/64 a tick).
//!
//! **This project delivered it.** Since the difficulty record's bypass byte
//! was read (every damaging record sweeps), effect 10 sweeps every tick it
//! lives, and the sweep handed its heat to the dispatcher with the first
//! location's damage, which adds it to the heat input: 14.1 heat over each
//! fire's life, on the Mech it rides. A flamer's cycle sets one for each of
//! its ten projectiles as far as the scene's bound fire slots allow (eight
//! where measured), so one trigger pull heated its target by 143 where its
//! projectiles give 30 (`mercs-app`'s `flamer_heat` diagnostics; ADR 0085,
//! a placeholder). [`SplashHeat::Unread`]
//! is the recovery, in both presets; [`SplashHeat::Delivered`] is every
//! recording made before `RULE` version 59, and `MERCS_SPLASH_HEAT=delivered`.

/// What a splash does with its record's heat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplashHeat {
    /// **This project's before `RULE` version 59**: the heat goes to the
    /// struck Mech's heat input with the sweep's first location.
    Delivered,
    /// **Both original builds**: the heat goes to `+0xDC8`, which nothing
    /// reads, so no Mech's heat moves.
    #[default]
    Unread,
}

impl SplashHeat {
    /// The heat a splash carrying `heat` adds to a struck Mech's input.
    #[must_use]
    pub fn delivered(self, heat: f32) -> f32 {
        match self {
            Self::Delivered => heat,
            Self::Unread => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::TABLE;

    /// The two records that author a splash heat are the fire and the nuke,
    /// and under the recovery neither reaches a Mech; under the old rule
    /// both do, at their authored rate.
    #[test]
    fn a_splash_s_heat_reaches_no_mech_under_the_recovery() {
        let authored: Vec<usize> = (0..TABLE.len())
            .filter(|i| TABLE[*i].heat_per_tick != 0.0)
            .collect();
        assert_eq!(authored, vec![10, 22]);
        for index in authored {
            let heat = TABLE[index].heat_per_tick;
            assert_eq!(SplashHeat::Unread.delivered(heat), 0.0);
            assert_eq!(SplashHeat::Delivered.delivered(heat), heat);
        }
        assert_eq!(SplashHeat::default(), SplashHeat::Unread);
    }
}
