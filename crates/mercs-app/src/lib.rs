//! Application shell: the fixed-step loop, input normalisation, and replay.
//!
//! Authorised by [ADR 0006](../../../docs/decisions/0006-in-repository-rendering.md).
//! This is the only crate that may depend on both `mercs-sim` and
//! `mercs-render`, and it holds the loop
//! [ADR 0008](../../../docs/decisions/0008-fixed-simulation-step.md) specifies.
//!
//! **It is deliberately headless.** The loop, the input contract and the replay
//! format carry no window or graphics dependency, so determinism is provable
//! before anything is drawn — which is the cheapest point at which to fix it.
//! A windowing layer sits above this and produces [`input::ActionState`]; it
//! does not change how the simulation advances.

// A test may measure by the system's own functions; the crate may not (ADR 0317).
#![cfg_attr(test, allow(clippy::disallowed_methods))]

pub mod buz1_mesa;
pub mod class2_faces;
pub mod clock;
pub mod coincident_faces;
pub mod controller;
pub mod corner_marks;
pub mod effects;
pub mod environment;
pub mod face_tasks;
pub mod geometry;
pub mod ground;
pub mod held_craft;
pub mod held_watch;
pub mod hud;
pub mod hud_transitions;
pub mod identify;
pub mod input;
pub mod objective_census;
pub mod open_boxes;
pub mod palette_faces;
pub mod palette_flash;
pub mod projectiles;
pub mod relief_install;
pub mod relief_masks;
pub mod replay;
pub mod restored_images;
pub mod roof_tiers;
pub mod runner;
pub mod sealed_boxes;
pub mod session;
pub mod sheet_collision;
pub mod sheet_floats;
pub mod sky;
pub mod slender_boxes;
pub mod sound_tasks;
pub mod spa2_cages;
pub mod spin_tasks;
pub mod tower_crowns;
pub mod turned_boxes;
pub mod world;
pub mod world_repairs;

/// The recovered logical tick, in microseconds.
///
/// The simulation advances in whole ticks of this length regardless of render
/// rate. See `docs/behavior/simulation-clock.md` for its derivation from the
/// timer middleware's divisor of 6,556.
pub const SIMULATION_STEP_MICROSECONDS: u64 = 5_494;

/// Ticks per wall second, approximately 182.0167.
pub fn ticks_per_second() -> f64 {
    1_000_000.0 / SIMULATION_STEP_MICROSECONDS as f64
}

/// FNV-1a offset basis, for state fingerprints.
pub(crate) const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Fold one value into a fingerprint, byte by byte.
///
/// FNV-1a is chosen for being small, dependency-free and exactly reproducible
/// across platforms and runs. It is a **divergence detector, not a checksum**:
/// it needs to notice that two runs differ, not to resist an adversary.
pub(crate) fn fold_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_step_matches_the_recovered_clock() {
        assert_eq!(SIMULATION_STEP_MICROSECONDS, 5_494);
        assert!((ticks_per_second() - 182.016_745).abs() < 1e-5);
    }

    #[test]
    fn folding_is_order_sensitive_and_value_sensitive() {
        let fold = |values: &[u64]| {
            let mut hash = FNV_OFFSET;
            for value in values {
                fold_u64(&mut hash, *value);
            }
            hash
        };
        assert_ne!(fold(&[1, 2]), fold(&[2, 1]));
        assert_ne!(fold(&[1, 2]), fold(&[1, 3]));
        assert_eq!(fold(&[1, 2]), fold(&[1, 2]));
    }

    /// A fingerprint that cannot tell one bit apart would report divergent runs
    /// as identical, which is the failure mode that matters here.
    #[test]
    fn folding_notices_a_single_bit() {
        let mut a = FNV_OFFSET;
        let mut b = FNV_OFFSET;
        fold_u64(&mut a, 0);
        fold_u64(&mut b, 1);
        assert_ne!(a, b);
    }
}
