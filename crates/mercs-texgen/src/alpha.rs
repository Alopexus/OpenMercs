//! The original's alpha, carried to the remake's resolution.
//!
//! A remade texture is free to be a new material, but where its original is
//! keyed the clear texels are part of what the surface *is* (a fence's gaps,
//! a sprite's outline), so the remake keeps the original's mask. Scaling it
//! up texel by texel would give the remake the original's staircase edges at
//! sixteen times the size; instead:
//!
//! - **keyed** (clear or not): the mask becomes a signed distance to its
//!   edge, measured at the original's resolution, which is interpolated to
//!   the new one and cut at zero with a one-texel ramp. The edge follows the
//!   contour the texels outline rather than their squares;
//! - **graded**: the alpha itself is interpolated, bilinearly.
//!
//! Both wrap at the image's edge when the original tiles, so the mask tiles
//! too.

/// The furthest a keyed texel looks for the other side, in texels; distances
/// beyond it are clamped, which only matters far from any edge.
const REACH: i32 = 6;

/// The value at or above which a keyed texel is solid.
const SOLID: u8 = 128;

/// The signed distance from each texel's centre to the mask's edge, in the
/// original's texels: positive inside, negative outside.
fn signed_distance(width: usize, height: usize, alpha: &[u8], wrap: bool) -> Vec<f32> {
    let solid = |x: i32, y: i32| -> Option<bool> {
        let (w, h) = (width as i32, height as i32);
        let (x, y) = if wrap {
            (x.rem_euclid(w), y.rem_euclid(h))
        } else if (0..w).contains(&x) && (0..h).contains(&y) {
            (x, y)
        } else {
            return None;
        };
        Some(alpha[y as usize * width + x as usize] >= SOLID)
    };
    let mut out = vec![0.0; width * height];
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let inside = solid(x, y) == Some(true);
            let mut nearest = (REACH * REACH + 1) as f32;
            for dy in -REACH..=REACH {
                for dx in -REACH..=REACH {
                    if solid(x + dx, y + dy).is_some_and(|other| other != inside) {
                        nearest = nearest.min((dx * dx + dy * dy) as f32);
                    }
                }
            }
            // The edge lies half a texel short of the nearest texel across it.
            let distance = nearest.sqrt() - 0.5;
            out[y as usize * width + x as usize] = if inside { distance } else { -distance };
        }
    }
    out
}

/// Bilinear sample of a `width` by `height` grid at a point in its texels
/// (texel centres at `i + 0.5`), wrapping or clamping at the edge.
pub(crate) fn bilinear(
    grid: &[f32],
    width: usize,
    height: usize,
    x: f32,
    y: f32,
    wrap: bool,
) -> f32 {
    let (x, y) = (x - 0.5, y - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let index = |i: i64, n: usize| -> usize {
        if wrap {
            i.rem_euclid(n as i64) as usize
        } else {
            i.clamp(0, n as i64 - 1) as usize
        }
    };
    let at = |dx: i64, dy: i64| {
        grid[index(y0 as i64 + dy, height) * width + index(x0 as i64 + dx, width)]
    };
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    top + (bottom - top) * fy
}

/// The alpha of `rgba` (straight RGBA, `width` by `height`) at `size` by
/// `size` texels: edge-aware when `keyed`, interpolated otherwise.
#[must_use]
pub fn upscale(
    width: u16,
    height: u16,
    rgba: &[u8],
    keyed: bool,
    wrap: bool,
    size: u32,
) -> Vec<u8> {
    let (w, h) = (usize::from(width), usize::from(height));
    let alpha: Vec<u8> = rgba.chunks_exact(4).map(|texel| texel[3]).collect();
    let n = size as usize;
    let (sx, sy) = (w as f32 / size as f32, h as f32 / size as f32);
    let mut out = vec![0u8; n * n];
    if keyed {
        let distance = signed_distance(w, h, &alpha, wrap);
        // The new texels per original texel, to put the ramp at one new texel.
        let gain = size as f32 / w.max(h) as f32;
        for y in 0..n {
            for x in 0..n {
                let d = bilinear(
                    &distance,
                    w,
                    h,
                    (x as f32 + 0.5) * sx,
                    (y as f32 + 0.5) * sy,
                    wrap,
                );
                let a = (0.5 + d * gain).clamp(0.0, 1.0);
                out[y * n + x] = (a * 255.0 + 0.5).floor() as u8;
            }
        }
    } else {
        let grid: Vec<f32> = alpha.iter().map(|&a| f32::from(a)).collect();
        for y in 0..n {
            for x in 0..n {
                let a = bilinear(
                    &grid,
                    w,
                    h,
                    (x as f32 + 0.5) * sx,
                    (y as f32 + 0.5) * sy,
                    wrap,
                );
                out[y * n + x] = (a.clamp(0.0, 255.0) + 0.5).floor() as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A disc of radius `r` texels centred in a `n` square, keyed.
    fn disc(n: u16, r: f32) -> Vec<u8> {
        let mut rgba = Vec::new();
        let c = f32::from(n) / 2.0;
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (f32::from(x) + 0.5 - c, f32::from(y) + 0.5 - c);
                let inside = dx * dx + dy * dy <= r * r;
                rgba.extend_from_slice(&[9, 9, 9, if inside { 255 } else { 0 }]);
            }
        }
        rgba
    }

    /// A keyed disc keeps its area, gains a soft edge one texel wide, and its
    /// outline is rounder than the texels it was drawn in.
    #[test]
    fn a_keyed_disc_scales_up_round_with_its_area() {
        let rgba = disc(16, 5.0);
        let up = upscale(16, 16, &rgba, true, false, 128);
        let original: f32 = rgba.chunks_exact(4).filter(|t| t[3] >= SOLID).count() as f32 / 256.0;
        let scaled: f32 = up.iter().map(|&a| f32::from(a) / 255.0).sum::<f32>() / (128.0 * 128.0);
        assert!((original - scaled).abs() < 0.02, "{original} vs {scaled}");
        // Partial texels only along the edge: about the circumference.
        let partial = up.iter().filter(|&&a| a > 0 && a < 255).count();
        let circumference = 2.0 * std::f32::consts::PI * 5.0 * 8.0;
        assert!((partial as f32) < circumference * 2.5, "{partial}");
        // Round: the radius measured along a row and along a diagonal agree
        // to within a new texel or two, where the texels' staircase differs.
        let row = (64..128).take_while(|&x| up[64 * 128 + x] >= 128).count() as f32;
        let diagonal = (0..64)
            .take_while(|&i| up[(64 + i) * 128 + 64 + i] >= 128)
            .count() as f32
            * std::f32::consts::SQRT_2;
        assert!((row - diagonal).abs() < 3.0, "{row} vs {diagonal}");
    }

    /// A mask that crosses the image's edge stays whole when wrapped.
    #[test]
    fn a_wrapped_mask_tiles() {
        let mut rgba = vec![0u8; 8 * 8 * 4];
        for y in 0..8 {
            for x in [0usize, 7] {
                rgba[(y * 8 + x) * 4 + 3] = 255;
            }
        }
        let up = upscale(8, 8, &rgba, true, true, 64);
        for y in 0..64 {
            assert_eq!(up[y * 64], up[y * 64 + 63], "row {y}");
            assert_eq!(up[y * 64], 255);
        }
    }

    #[test]
    fn graded_alpha_is_interpolated_and_opaque_stays_opaque() {
        let rgba: Vec<u8> = (0..4u8).flat_map(|i| [0, 0, 0, i * 85]).collect();
        let up = upscale(4, 1, &rgba, false, false, 8);
        let first_row = &up[..8];
        assert!(first_row.windows(2).all(|w| w[0] <= w[1]), "{first_row:?}");
        let solid = vec![255u8; 4 * 4 * 4];
        assert!(
            upscale(4, 4, &solid, true, true, 32)
                .iter()
                .all(|&a| a == 255)
        );
        assert!(
            upscale(4, 4, &solid, false, true, 32)
                .iter()
                .all(|&a| a == 255)
        );
    }
}
