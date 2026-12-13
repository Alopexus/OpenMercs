//! The relief's fixed hash: FNV-1a for the scene's name and the SplitMix64
//! finaliser for everything else.
//!
//! **Specified here so that any machine can reproduce it.** Every player of a
//! future multiplayer game must agree on the ground, so the seed and the
//! lattice values come from integer arithmetic with wrapping multiplication
//! and nothing else. `std`'s `DefaultHasher` is not used anywhere: its
//! algorithm is unspecified and may change between Rust releases.
//!
//! - [`fnv1a64`] is the 64-bit FNV-1a hash (offset basis `0xcbf29ce484222325`,
//!   prime `0x100000001b3`).
//! - [`mix64`] is the SplitMix64 output finaliser (Steele, Lea and Flood,
//!   2014): two xor-shift-multiply rounds and a last xor-shift.
//! - [`seed`] combines the lower-cased scene name and the rule's version.
//! - [`lattice`] gives one lattice point of one octave its value.
//!
//! ADR 0048 restates all four, so they can be reimplemented without this
//! source.

/// FNV-1a's 64-bit offset basis.
pub const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a's 64-bit prime.
pub const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
/// SplitMix64's increment, the odd integer nearest `2^64 / φ`.
pub const GOLDEN_GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;
/// The multiplier a lattice point's `x` index takes before mixing.
///
/// An odd constant different from [`LATTICE_Z`], so that swapping the two
/// indices gives a different value.
pub const LATTICE_X: u64 = 0xd6e8_feb8_6659_fd93;
/// The multiplier a lattice point's `z` index takes before mixing.
pub const LATTICE_Z: u64 = 0xa076_1d64_78bd_642f;

/// 64-bit FNV-1a over `bytes`.
#[must_use]
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// The SplitMix64 finaliser.
#[must_use]
pub fn mix64(value: u64) -> u64 {
    let mut z = value;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The relief's seed for one scene under one version of the rule.
///
/// `mix64(fnv1a64(lower(scene)) ^ mix64(version + GOLDEN_GAMMA))`. The name is
/// lower-cased in ASCII first, so `SIG2SCN1` and `sig2scn1` share a ground.
/// Nothing else feeds it: not the client, not the time, not the player.
#[must_use]
pub fn seed(scene: &str, version: u32) -> u64 {
    let name = fnv1a64(scene.to_ascii_lowercase().as_bytes());
    mix64(name ^ mix64(u64::from(version).wrapping_add(GOLDEN_GAMMA)))
}

/// The hash of one lattice point `(ix, iz)` of octave `octave`.
///
/// ```text
/// h = mix64(seed ^ (octave + 1) * GOLDEN_GAMMA)
/// h = mix64(h ^ ix * LATTICE_X)
/// h = mix64(h ^ iz * LATTICE_Z)
/// ```
///
/// The indices are two's-complement `i64` reinterpreted as `u64`, and every
/// multiplication wraps.
#[must_use]
pub fn lattice(seed: u64, octave: u32, ix: i64, iz: i64) -> u64 {
    let mut h = mix64(seed ^ u64::from(octave).wrapping_add(1).wrapping_mul(GOLDEN_GAMMA));
    h = mix64(h ^ (ix as u64).wrapping_mul(LATTICE_X));
    mix64(h ^ (iz as u64).wrapping_mul(LATTICE_Z))
}

/// A hash as a value in `[-1, 1)`: its top 53 bits as a fraction of `2^53`,
/// doubled, less one. Exact in `f64`.
#[must_use]
pub fn unit_value(hash: u64) -> f64 {
    const TWO_TO_MINUS_53: f64 = 1.0 / 9_007_199_254_740_992.0;
    ((hash >> 11) as f64) * TWO_TO_MINUS_53 * 2.0 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Published FNV-1a 64 test vectors, so the implementation is checked
    /// against something this crate did not produce.
    #[test]
    fn fnv1a64_matches_the_published_vectors() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    /// SplitMix64's first outputs from state 0, the reference
    /// implementation's own: state advances by the gamma, then the finaliser.
    #[test]
    fn mix64_matches_splitmix64() {
        assert_eq!(mix64(GOLDEN_GAMMA), 0xe220_a839_7b1d_cdaf);
        assert_eq!(mix64(GOLDEN_GAMMA.wrapping_mul(2)), 0x6e78_9e6a_a1b9_65f4);
    }

    #[test]
    fn the_seed_ignores_case_and_follows_the_version() {
        assert_eq!(seed("SIG2SCN1", 1), seed("sig2scn1", 1));
        assert_ne!(seed("sig2scn1", 1), seed("sig2scn1", 2));
        assert_ne!(seed("sig2scn1", 1), seed("bet1scn1", 1));
    }

    #[test]
    fn swapped_indices_give_different_values() {
        let s = seed("sig2scn1", 1);
        assert_ne!(lattice(s, 0, 3, 7), lattice(s, 0, 7, 3));
        assert_ne!(lattice(s, 0, 3, 7), lattice(s, 1, 3, 7));
        assert_ne!(lattice(s, 0, -1, 0), lattice(s, 0, 1, 0));
    }

    #[test]
    fn unit_values_stay_in_range() {
        assert_eq!(unit_value(0), -1.0);
        assert!(unit_value(u64::MAX) < 1.0);
        assert!(unit_value(u64::MAX) > 0.999_999_999);
    }
}
