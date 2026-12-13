//! **The radar's map as BC4 blocks** (`MERCS_RADAR_MAP_FORMAT=bc4`, a review
//! lever of 2026-10-31): the map's one channel ([`super::MapFormat::R8`])
//! cut into 4 by 4 blocks, each two endpoints and a 3-bit index a texel,
//! 8 bytes for 16 texels, on the bake's thread.
//!
//! Each block is tried both ways the format has: eight levels between its
//! least and greatest texel, and six between those of its texels that are
//! neither 0 nor 255, with 0 and 255 exact besides; each refitted once by
//! least squares to the levels its texels took; the one nearest kept. A
//! texel at 0 decodes to 0 in every block kept, so the map holds no haze
//! where it holds no line, and [`crate::instrument::MapLayer::blocks`]
//! found from the texels before they are encoded still says where it does.

/// Bytes a block takes.
pub const BLOCK_BYTES: usize = 8;

/// **A block's eight levels** from its endpoints, 0 to 255, as the device
/// decodes BC4's unsigned blocks (in floats, not rounded to bytes): eight
/// levels where the first endpoint is the greater, else six with 0 and 255.
#[must_use]
pub fn palette(r0: u8, r1: u8) -> [f32; 8] {
    let (a, b) = (f32::from(r0), f32::from(r1));
    if r0 > r1 {
        [
            a,
            b,
            (6.0 * a + b) / 7.0,
            (5.0 * a + 2.0 * b) / 7.0,
            (4.0 * a + 3.0 * b) / 7.0,
            (3.0 * a + 4.0 * b) / 7.0,
            (2.0 * a + 5.0 * b) / 7.0,
            (a + 6.0 * b) / 7.0,
        ]
    } else {
        [
            a,
            b,
            (4.0 * a + b) / 5.0,
            (3.0 * a + 2.0 * b) / 5.0,
            (2.0 * a + 3.0 * b) / 5.0,
            (a + 4.0 * b) / 5.0,
            0.0,
            255.0,
        ]
    }
}

/// Each texel's nearest level, and the squared error over the block.
fn nearest(values: &[u8; 16], levels: &[f32; 8]) -> ([u8; 16], f32) {
    let mut indices = [0u8; 16];
    let mut error = 0.0;
    for (index, &v) in indices.iter_mut().zip(values) {
        let v = f32::from(v);
        let (mut best, mut best_d) = (0u8, f32::MAX);
        for (k, &level) in levels.iter().enumerate() {
            let d = (level - v) * (level - v);
            if d < best_d {
                (best, best_d) = (k as u8, d);
            }
        }
        *index = best;
        error += best_d;
    }
    (indices, error)
}

/// The block's bytes: the endpoints, then the indices three bits each,
/// the first texel lowest.
fn packed(r0: u8, r1: u8, indices: &[u8; 16]) -> [u8; BLOCK_BYTES] {
    let bits = indices
        .iter()
        .enumerate()
        .fold(0u64, |bits, (i, &k)| bits | (u64::from(k) << (3 * i)));
    let mut block = [0u8; BLOCK_BYTES];
    block[0] = r0;
    block[1] = r1;
    block[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
    block
}

/// **A block's texels as the device decodes them**, 0 to 255, rows first
/// (the tests' measure of the encoder).
#[cfg(test)]
#[must_use]
pub fn decoded(block: &[u8; BLOCK_BYTES]) -> [f32; 16] {
    let levels = palette(block[0], block[1]);
    let mut bits = [0u8; 8];
    bits[..6].copy_from_slice(&block[2..]);
    let bits = u64::from_le_bytes(bits);
    std::array::from_fn(|i| levels[((bits >> (3 * i)) & 7) as usize])
}

/// **The endpoints refitted** by least squares to the levels `indices`
/// took between `r0` and `r1` (each index's share of the way from the
/// first endpoint to the second), the fixed 0 and 255 of six levels left
/// out; `None` where the texels give no fit.
fn refit(values: &[u8; 16], indices: &[u8; 16], eight: bool) -> Option<(f32, f32)> {
    let share = |k: u8| -> Option<f32> {
        match (eight, k) {
            (_, 0) => Some(0.0),
            (_, 1) => Some(1.0),
            (true, k) => Some(f32::from(k - 1) / 7.0),
            (false, 6 | 7) => None,
            (false, k) => Some(f32::from(k - 1) / 5.0),
        }
    };
    let (mut aa, mut ab, mut bb, mut av, mut bv) = (0.0f32, 0.0, 0.0, 0.0, 0.0);
    for (&v, &k) in values.iter().zip(indices) {
        let Some(w) = share(k) else { continue };
        let (a, b, v) = (1.0 - w, w, f32::from(v));
        aa += a * a;
        ab += a * b;
        bb += b * b;
        av += a * v;
        bv += b * v;
    }
    let det = aa * bb - ab * ab;
    (det.abs() > 1e-6).then(|| ((av * bb - bv * ab) / det, (bv * aa - av * ab) / det))
}

fn byte(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// **One block of 16 texels, rows first, as BC4**: the nearer of its
/// eight-level and its six-level fit, a texel at 0 kept at 0.
#[must_use]
pub fn encode_block(values: &[u8; 16]) -> [u8; BLOCK_BYTES] {
    let lowest = *values.iter().min().unwrap_or(&0);
    let highest = *values.iter().max().unwrap_or(&0);
    if lowest == highest {
        // Six levels, every texel the first endpoint: exact.
        return packed(lowest, lowest, &[0; 16]);
    }
    let mut best: Option<(f32, [u8; BLOCK_BYTES])> = None;
    let mut tried = |r0: u8, r1: u8| -> Option<[u8; 16]> {
        let levels = palette(r0, r1);
        let (indices, error) = nearest(values, &levels);
        let zeros_kept = values
            .iter()
            .zip(&indices)
            .all(|(&v, &k)| v != 0 || levels[k as usize] == 0.0);
        if zeros_kept && best.is_none_or(|(e, _)| error < e) {
            best = Some((error, packed(r0, r1, &indices)));
        }
        Some(indices)
    };
    // Eight levels from the least to the greatest, refitted once.
    if let Some(indices) = tried(highest, lowest)
        && let Some((a, b)) = refit(values, &indices, true)
    {
        let (a, b) = (byte(a), byte(b));
        if a != b {
            tried(a.max(b), a.min(b));
        }
    }
    // Six levels over the texels neither 0 nor 255, refitted once.
    let inner = values.iter().copied().filter(|&v| v != 0 && v != 255);
    let (lo, hi) = inner.fold((255u8, 0u8), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let (lo, hi) = if lo > hi { (0, 0) } else { (lo, hi) };
    if let Some(indices) = tried(lo, hi)
        && let Some((a, b)) = refit(values, &indices, false)
    {
        let (a, b) = (byte(a), byte(b));
        tried(a.min(b), a.max(b));
    }
    best.map_or_else(|| packed(highest, lowest, &[0; 16]), |(_, block)| block)
}

/// **A map's one channel as BC4**, `size` texels rows first, padded with 0
/// to whole blocks: the blocks rows first, and the padded size.
#[must_use]
pub fn encode(texels: &[u8], size: [u32; 2]) -> (Vec<u8>, [u32; 2]) {
    let [w, h] = size;
    let (across, down) = (w.div_ceil(4), h.div_ceil(4));
    let mut blocks = vec![0u8; (across * down) as usize * BLOCK_BYTES];
    for by in 0..down {
        for bx in 0..across {
            let mut values = [0u8; 16];
            let mut any = false;
            for j in 0..4 {
                let y = by * 4 + j;
                if y >= h {
                    break;
                }
                for i in 0..4 {
                    let x = bx * 4 + i;
                    if x < w {
                        let v = texels[(y * w + x) as usize];
                        values[(j * 4 + i) as usize] = v;
                        any |= v != 0;
                    }
                }
            }
            // A block of nothing is all zeros, endpoints and indices.
            if any {
                let at = (by * across + bx) as usize * BLOCK_BYTES;
                blocks[at..at + BLOCK_BYTES].copy_from_slice(&encode_block(&values));
            }
        }
    }
    (blocks, [across * 4, down * 4])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small, fixed generator: the same blocks every run.
    fn xorshift(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    /// **A block comes back within its bound**: for blocks of every kind
    /// the map holds (nothing, a line's core and its fading edges, a line
    /// over nothing, noise), the block's root-mean-square error is no more
    /// than that of eight levels from its least texel to its greatest,
    /// which the encoder tries first and keeps only something nearer than,
    /// and which is itself within a fourteenth of the block's range (half
    /// a level's step) at every texel; a texel at 0 comes back at 0; and a
    /// block of one value, or of 0 and 255 alone, comes back exact. (A
    /// single texel may stray past the half step where six levels keep the
    /// rest nearer: the error kept least is the block's, not each texel's.)
    #[test]
    fn a_block_round_trips_within_its_bound() {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut worst_share = 0.0f32;
        let mut worst_texel = 0.0f32;
        for case in 0..20_000 {
            let mut values = [0u8; 16];
            for (i, v) in values.iter_mut().enumerate() {
                let r = xorshift(&mut state);
                *v = match case % 4 {
                    // Noise.
                    0 => r as u8,
                    // A line over nothing: zeros and a run of coverage.
                    1 => {
                        if r % 3 == 0 {
                            0
                        } else {
                            (r >> 8) as u8
                        }
                    }
                    // A line's edge: a ramp across the block.
                    2 => ((i % 4) as u32 * 85).min(255) as u8 / (1 + (r % 2) as u8),
                    // A line's core: 255 and a fading side.
                    _ => {
                        if i % 4 < 2 {
                            255
                        } else {
                            (r >> 16) as u8
                        }
                    }
                };
            }
            let back = decoded(&encode_block(&values));
            let (lo, hi) = (*values.iter().min().unwrap(), *values.iter().max().unwrap());
            let rms = |b: &[f32; 16]| {
                (values
                    .iter()
                    .zip(b)
                    .map(|(&v, &b)| (f32::from(v) - b).powi(2))
                    .sum::<f32>()
                    / 16.0)
                    .sqrt()
            };
            // Eight levels from the least to the greatest, each texel at
            // its nearest: the first fit tried.
            let levels = palette(hi, lo);
            let first: [f32; 16] = std::array::from_fn(|i| {
                let v = f32::from(values[i]);
                levels
                    .iter()
                    .copied()
                    .min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs()))
                    .unwrap()
            });
            let half_step = f32::from(hi - lo) / 14.0 + 1e-3;
            assert!(
                values
                    .iter()
                    .zip(first)
                    .all(|(&v, f)| (f32::from(v) - f).abs() <= half_step),
                "case {case}: eight levels' own bound"
            );
            assert!(
                rms(&back) <= rms(&first) + 1e-3 && rms(&back) <= half_step,
                "case {case}: {values:?} came back {back:?}"
            );
            for (v, b) in values.iter().zip(back) {
                if *v == 0 {
                    assert_eq!(b, 0.0, "case {case}: a zero kept");
                }
                if hi > lo {
                    let off = (f32::from(*v) - b).abs();
                    worst_texel = worst_texel.max(off);
                    worst_share = worst_share.max(off / f32::from(hi - lo));
                }
            }
        }
        // The worst single texel seen, against its block's range: within a
        // level's step of seven.
        assert!(
            worst_share <= 1.0 / 7.0,
            "{worst_share} of the range, {worst_texel} levels"
        );
        for exact in [[0u8; 16], [77; 16], [255; 16]] {
            assert_eq!(decoded(&encode_block(&exact)), exact.map(f32::from));
        }
        let mut both = [0u8; 16];
        for (i, v) in both.iter_mut().enumerate() {
            *v = if i % 3 == 0 { 255 } else { 0 };
        }
        assert_eq!(decoded(&encode_block(&both)), both.map(f32::from));
    }

    /// **A map is cut into whole blocks**, padded with nothing, each block
    /// its own texels'.
    #[test]
    fn a_map_is_padded_to_whole_blocks() {
        let size = [10u32, 7];
        let texels: Vec<u8> = (0..70u32).map(|i| (i * 37 % 256) as u8).collect();
        let (blocks, padded) = encode(&texels, size);
        assert_eq!(padded, [12, 8]);
        assert_eq!(blocks.len(), 3 * 2 * BLOCK_BYTES);
        for y in 0..8u32 {
            for x in 0..12u32 {
                let at = ((y / 4) * 3 + x / 4) as usize * BLOCK_BYTES;
                let block: [u8; BLOCK_BYTES] = blocks[at..at + BLOCK_BYTES].try_into().unwrap();
                let got = decoded(&block)[((y % 4) * 4 + x % 4) as usize];
                let want = if x < size[0] && y < size[1] {
                    f32::from(texels[(y * size[0] + x) as usize])
                } else {
                    0.0
                };
                assert!((got - want).abs() <= 255.0 / 7.0, "{x},{y}");
                if want == 0.0 {
                    assert_eq!(got, 0.0, "{x},{y}: nothing kept as nothing");
                }
            }
        }
    }
}
