//! Seeds and a small random stream, both integer arithmetic only.
//!
//! **Every prop is a function of its seed**, and the seed is a function of
//! names and the generator's version, never of the clock, an address or a
//! hash map's order. The stream is SplitMix64: one add and two multiplies per
//! draw, the same on every machine. Floats are made from the top 24 bits, so
//! an `f32` draw is exact.
//!
//! **The generators avoid `powi`**: its precision is unspecified and an
//! optimised build expands it differently from a debug one, which gave two
//! fingerprints for one library before it was taken out. Square by
//! multiplying. `sin`, `cos` and `powf` come from the platform's library, so
//! the pinned fingerprints are this machine's (Windows, x86-64); another
//! platform may differ in the last bit and needs its own.

/// SplitMix64's finaliser: a bijection on `u64` that scatters nearby inputs.
#[must_use]
pub fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// FNV-1a over bytes, the fingerprint and the name half of a seed.
#[must_use]
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xCBF2_9CE4_8422_2325u64;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01B3);
    }
    hash
}

/// A seed from names and numbers, in order: `seed(&["desert", "rock"], &[2])`.
#[must_use]
pub fn seed(names: &[&str], numbers: &[u64]) -> u64 {
    let mut s = 0x6D65_7263_735F_6472u64; // "mercs_dr"
    for name in names {
        s = mix(s ^ fnv1a(name.as_bytes()));
    }
    for &n in numbers {
        s = mix(s ^ mix(n));
    }
    s
}

/// A SplitMix64 stream.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`, exact in `f32`.
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniform in `[low, high)`.
    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// Uniform in `[-1, 1)`.
    pub fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    /// Uniform in `0..n`; `n` must not be zero.
    pub fn below(&mut self, n: u32) -> u32 {
        (((self.next_u64() >> 32) * u64::from(n)) >> 32) as u32
    }

    /// A point uniformly inside the unit ball, by rejection.
    pub fn in_ball(&mut self) -> [f32; 3] {
        loop {
            let p = [self.signed(), self.signed(), self.signed()];
            if p[0] * p[0] + p[1] * p[1] + p[2] * p[2] <= 1.0 {
                return p;
            }
        }
    }

    /// A child stream, so one part of a prop drawing more numbers does not
    /// move every part after it.
    #[must_use]
    pub fn fork(&mut self, salt: u64) -> Rng {
        Rng(mix(self.next_u64() ^ mix(salt)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_is_its_seed() {
        let a: Vec<u64> = (0..8)
            .map({
                let mut r = Rng::new(7);
                move |_| r.next_u64()
            })
            .collect();
        let b: Vec<u64> = (0..8)
            .map({
                let mut r = Rng::new(7);
                move |_| r.next_u64()
            })
            .collect();
        assert_eq!(a, b);
        assert_ne!(Rng::new(7).next_u64(), Rng::new(8).next_u64());
    }

    #[test]
    fn draws_stay_in_their_ranges() {
        let mut r = Rng::new(1);
        for _ in 0..10_000 {
            let u = r.unit();
            assert!((0.0..1.0).contains(&u));
            assert!(r.below(5) < 5);
            let p = r.in_ball();
            assert!(p[0] * p[0] + p[1] * p[1] + p[2] * p[2] <= 1.0);
        }
    }

    #[test]
    fn seeds_depend_on_every_part_and_its_order() {
        let a = seed(&["desert", "rock"], &[0]);
        assert_ne!(a, seed(&["desert", "rock"], &[1]));
        assert_ne!(a, seed(&["rock", "desert"], &[0]));
        assert_eq!(a, seed(&["desert", "rock"], &[0]));
    }
}
