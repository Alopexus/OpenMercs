//! The structure map: a facade's or an insignia's layout, traced from its
//! original and carried to the remake's size.
//!
//! Where an original's layout carries meaning (the window and door rhythm
//! that gives a building its scale, the picture on an insignia), the remake
//! keeps it and changes only the materials. [`trace`] makes that layout from
//! the player's own original, when the maps are made, in three steps:
//!
//! 1. **Classify** every texel of the original into one of the recipe's
//!    [`Region`]s, by the nearest key colour (after an optional three by
//!    three blur), clean up texels that none of their neighbours agree with,
//!    lay the recipe's rectangles over the result, and give each clear texel
//!    of a keyed or graded original its nearest solid neighbour's region.
//! 2. **Measure** each region's signed distance to its edge at the
//!    original's resolution (positive inside), as [`crate::alpha`] does for a
//!    keyed mask.
//! 3. **Carry** them to the new size: each new texel's region (its original
//!    texel's, or the region whose interpolated distance is greatest, which
//!    follows the outlines), its distance to the region's edge in tiles, its
//!    height (the regions' heights blended across `bevel`), and the
//!    original's shading inside the region against the region's mean.
//!
//! Deterministic like the rest of the generator: integer colour distances,
//! fixed iteration orders, and only basic arithmetic and `sqrt` on floats.

use crate::alpha::bilinear;
use crate::generate::Original;
use crate::noise::saturate;
use crate::recipe::{Match, Structure, Upscale};

/// The furthest a region's distance looks for its edge, in original texels.
const REACH: i32 = 6;

/// The alpha at or above which an original texel is solid.
const SOLID: u8 = 128;

/// No region yet, while classifying.
const NONE: u8 = u8::MAX;

/// A structure map at the remake's size, one entry per texel, row-major
/// from the top.
#[derive(Debug, Clone, PartialEq)]
pub struct StructureMap {
    pub size: usize,
    /// The texel's region: an index into the recipe's regions.
    pub region: Vec<u8>,
    /// The regions' heights, blended across the bevel.
    pub height: Vec<f32>,
    /// The distance to the edge of the texel's region, in tiles.
    pub border: Vec<f32>,
    /// The original's luminance here over its region's mean (1 where the
    /// recipe keeps no shading).
    pub shade: Vec<f32>,
    /// The piece of its region the texel is in: the region's texels in the
    /// original joined side by side (a window, a panel), numbered in reading
    /// order of their first texel; [`NO_PIECE`] where none is found.
    pub piece: Vec<u32>,
    /// Each piece's region.
    pub pieces: Vec<u8>,
}

/// A texel of the remake whose region has no texel of the original near it.
pub const NO_PIECE: u32 = u32::MAX;

/// **The pieces of each region** in the original: its texels joined to
/// their four side neighbours of the same region (across the edges where
/// the original tiles), numbered in reading order of each piece's first
/// texel. Returns each texel's piece and each piece's region.
#[must_use]
pub fn pieces(class: &[u8], w: usize, h: usize, wrap: bool) -> (Vec<u32>, Vec<u8>) {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    fn join(parent: &mut [usize], a: usize, b: usize) {
        let (ra, rb) = (root(parent, a), root(parent, b));
        // The smaller index is the root, so a piece's root is its first
        // texel in reading order whatever order the joins happen in.
        if ra < rb {
            parent[rb] = ra;
        } else if rb < ra {
            parent[ra] = rb;
        }
    }
    let mut parent: Vec<usize> = (0..w * h).collect();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let right = if x + 1 < w {
                Some(i + 1)
            } else {
                wrap.then_some(y * w)
            };
            let down = if y + 1 < h {
                Some(i + w)
            } else {
                wrap.then_some(x)
            };
            for j in [right, down].into_iter().flatten() {
                if class[j] == class[i] {
                    join(&mut parent, i, j);
                }
            }
        }
    }
    let mut number = vec![NO_PIECE; w * h];
    let mut piece = vec![NO_PIECE; w * h];
    let mut regions = Vec::new();
    for i in 0..w * h {
        let r = root(&mut parent, i);
        if number[r] == NO_PIECE {
            number[r] = regions.len() as u32;
            regions.push(class[i]);
        }
        piece[i] = number[r];
    }
    (piece, regions)
}

/// The original's texels, each in a region: `width * height` indices,
/// row-major from the top.
///
/// `alpha_drawn`: the original's alpha is drawn, so its clear texels take
/// their region from their solid neighbours rather than from their colour.
/// `wrap`: the original tiles, so the blur and the clean-up wrap at its
/// edges.
#[must_use]
pub fn classify(
    structure: &Structure,
    original: &Original,
    alpha_drawn: bool,
    wrap: bool,
) -> Vec<u8> {
    let (w, h) = (usize::from(original.width), usize::from(original.height));
    let neighbour = |x: usize, y: usize, dx: i64, dy: i64| -> Option<usize> {
        let (x, y) = (x as i64 + dx, y as i64 + dy);
        if wrap {
            Some(y.rem_euclid(h as i64) as usize * w + x.rem_euclid(w as i64) as usize)
        } else if (0..w as i64).contains(&x) && (0..h as i64).contains(&y) {
            Some(y as usize * w + x as usize)
        } else {
            None
        }
    };
    let texel = |i: usize| -> [i32; 3] {
        let t = &original.rgba[i * 4..i * 4 + 3];
        [i32::from(t[0]), i32::from(t[1]), i32::from(t[2])]
    };
    let colours: Vec<[i32; 3]> = if structure.blur > 0 {
        (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let mut sum = [0i32; 3];
                let mut count = 0;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if let Some(j) = neighbour(x, y, dx, dy) {
                            for (s, c) in sum.iter_mut().zip(texel(j)) {
                                *s += c;
                            }
                            count += 1;
                        }
                    }
                }
                sum.map(|s| (2 * s + count) / (2 * count))
            })
            .collect()
    } else {
        (0..w * h).map(texel).collect()
    };
    let solid = |i: usize| !alpha_drawn || original.rgba[i * 4 + 3] >= SOLID;

    let mut class: Vec<u8> = (0..w * h)
        .map(|i| {
            if !solid(i) {
                return NONE;
            }
            let c = colours[i];
            let mut best = (i32::MAX, 0u8);
            for (r, region) in structure.regions.iter().enumerate() {
                for key in &region.keys {
                    let k = key.0.map(i32::from);
                    let d = match structure.by {
                        Match::Colour => (0..3).map(|t| (k[t] - c[t]) * (k[t] - c[t])).sum(),
                        Match::Hue => hue_distance(k, c),
                    };
                    if d < best.0 {
                        best = (d, r as u8);
                    }
                }
            }
            best.1
        })
        .collect();

    // The most common region among a texel's eight neighbours, ties to the
    // lowest index; `None` when no neighbour has one.
    let commonest = |class: &[u8], x: usize, y: usize| -> Option<u8> {
        let mut counts = [0u8; 64];
        let mut any = false;
        for dy in -1..=1 {
            for dx in -1..=1 {
                if (dx, dy) == (0, 0) {
                    continue;
                }
                if let Some(j) = neighbour(x, y, dx, dy)
                    && class[j] != NONE
                {
                    counts[usize::from(class[j])] += 1;
                    any = true;
                }
            }
        }
        any.then(|| {
            let mut best = 0;
            for (r, &count) in counts.iter().enumerate() {
                if count > counts[best] {
                    best = r;
                }
            }
            best as u8
        })
    };

    for _ in 0..structure.clean {
        let before = class.clone();
        for i in 0..w * h {
            if before[i] == NONE {
                continue;
            }
            let (x, y) = (i % w, i / w);
            let agrees = (-1..=1).any(|dy| {
                (-1..=1).any(|dx| {
                    (dx, dy) != (0, 0)
                        && neighbour(x, y, dx, dy).is_some_and(|j| before[j] == before[i])
                })
            });
            if !agrees && let Some(r) = commonest(&before, x, y) {
                class[i] = r;
            }
        }
    }

    for (r, region) in structure.regions.iter().enumerate() {
        for area in &region.areas {
            let [x0, y0, x1, y1] = area.map(usize::from);
            for y in y0.min(h)..y1.min(h) {
                for x in x0.min(w)..x1.min(w) {
                    class[y * w + x] = r as u8;
                }
            }
        }
    }

    // Clear texels grow in from their solid neighbours, a ring at a time.
    for _ in 0..w + h {
        if !class.contains(&NONE) {
            break;
        }
        let before = class.clone();
        for i in 0..w * h {
            if before[i] == NONE
                && let Some(r) = commonest(&before, i % w, i / w)
            {
                class[i] = r;
            }
        }
    }
    for c in &mut class {
        if *c == NONE {
            *c = 0;
        }
    }
    class
}

/// How far apart two colours are in hue, with lightness counting for a
/// sixteenth: the differences of red less green and of green less blue,
/// squared, 256 times over, plus the squared difference of their sums. A
/// shaded picture's dark and light tones of one paint stay one region.
fn hue_distance(a: [i32; 3], b: [i32; 3]) -> i32 {
    let rg = (a[0] - a[1]) - (b[0] - b[1]);
    let gb = (a[1] - a[2]) - (b[1] - b[2]);
    let sum = (a[0] + a[1] + a[2]) - (b[0] + b[1] + b[2]);
    256 * (rg * rg + gb * gb) + sum * sum
}

/// The signed distance from each texel's centre to the edge of region `r`,
/// in the original's texels: positive inside, negative outside.
fn signed_distance(class: &[u8], w: usize, h: usize, r: u8, wrap: bool) -> Vec<f32> {
    let inside = |x: i32, y: i32| -> Option<bool> {
        let (wi, hi) = (w as i32, h as i32);
        let (x, y) = if wrap {
            (x.rem_euclid(wi), y.rem_euclid(hi))
        } else if (0..wi).contains(&x) && (0..hi).contains(&y) {
            (x, y)
        } else {
            return None;
        };
        Some(class[y as usize * w + x as usize] == r)
    };
    let mut out = vec![0.0; w * h];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let here = inside(x, y) == Some(true);
            let mut nearest = (REACH * REACH + 1) as f32;
            for dy in -REACH..=REACH {
                for dx in -REACH..=REACH {
                    if inside(x + dx, y + dy).is_some_and(|other| other != here) {
                        nearest = nearest.min((dx * dx + dy * dy) as f32);
                    }
                }
            }
            let distance = nearest.sqrt() - 0.5;
            out[y as usize * w + x as usize] = if here { distance } else { -distance };
        }
    }
    out
}

fn luma(t: &[u8]) -> f32 {
    (0.299 * f32::from(t[0]) + 0.587 * f32::from(t[1]) + 0.114 * f32::from(t[2])) / 255.0
}

/// The structure map of `original` at `size` by `size`; see the module note.
#[must_use]
pub fn trace(
    structure: &Structure,
    original: &Original,
    alpha_drawn: bool,
    wrap: bool,
    size: u32,
) -> StructureMap {
    let (w, h) = (usize::from(original.width), usize::from(original.height));
    let class = classify(structure, original, alpha_drawn, wrap);
    let regions = structure.regions.len();
    let present: Vec<bool> = (0..regions).map(|r| class.contains(&(r as u8))).collect();
    let distances: Vec<Vec<f32>> = (0..regions)
        .map(|r| signed_distance(&class, w, h, r as u8, wrap))
        .collect();
    let lumas: Vec<f32> = original.rgba.chunks_exact(4).map(luma).collect();
    let solid = |i: usize| !alpha_drawn || original.rgba[i * 4 + 3] >= SOLID;
    let means: Vec<f32> = (0..regions)
        .map(|r| {
            let in_region = |i: &usize| class[*i] == r as u8;
            let solid_texels: Vec<usize> =
                (0..w * h).filter(in_region).filter(|&i| solid(i)).collect();
            let texels: Vec<usize> = if solid_texels.is_empty() {
                (0..w * h).filter(in_region).collect()
            } else {
                solid_texels
            };
            if texels.is_empty() {
                return 1.0;
            }
            texels.iter().map(|&i| f64::from(lumas[i])).sum::<f64>() as f32 / texels.len() as f32
        })
        .collect();
    let shading = structure.regions.iter().any(|region| region.shade > 0.0);
    let gain = 1.0 / w.max(h) as f32;

    let (piece_of, piece_regions) = pieces(&class, w, h, wrap);
    // The piece of `region` at the original texel under a new one: its own
    // when it is of the region (always, carried on the texel grid), else
    // the first of its eight neighbours that is (a contour crossed it).
    let piece_at = |x: usize, y: usize, region: u8| -> u32 {
        let at = |dx: i64, dy: i64| -> Option<usize> {
            let (x, y) = (x as i64 + dx, y as i64 + dy);
            if wrap {
                Some(y.rem_euclid(h as i64) as usize * w + x.rem_euclid(w as i64) as usize)
            } else if (0..w as i64).contains(&x) && (0..h as i64).contains(&y) {
                Some(y as usize * w + x as usize)
            } else {
                None
            }
        };
        [
            (0, 0),
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ]
        .into_iter()
        .filter_map(|(dx, dy)| at(dx, dy))
        .find(|&j| class[j] == region)
        .map_or(NO_PIECE, |j| piece_of[j])
    };
    let n = size as usize;
    let (sx, sy) = (w as f32 / n as f32, h as f32 / n as f32);
    let mut map = StructureMap {
        size: n,
        region: vec![0; n * n],
        height: vec![0.0; n * n],
        border: vec![0.0; n * n],
        shade: vec![1.0; n * n],
        piece: vec![NO_PIECE; n * n],
        pieces: piece_regions,
    };
    let mut sampled = vec![0.0f32; regions];
    for y in 0..n {
        for x in 0..n {
            let i = y * n + x;
            let (px, py) = ((x as f32 + 0.5) * sx, (y as f32 + 0.5) * sy);
            for (r, d) in sampled.iter_mut().enumerate() {
                *d = if present[r] {
                    bilinear(&distances[r], w, h, px, py, wrap) * gain
                } else {
                    f32::MIN
                };
            }
            let region = match structure.upscale {
                Upscale::Nearest => class[(y * h / n) * w + x * w / n],
                Upscale::Contour => {
                    let mut best = 0;
                    for r in 1..regions {
                        if sampled[r] > sampled[best] {
                            best = r;
                        }
                    }
                    best as u8
                }
            };
            let r = usize::from(region);
            map.region[i] = region;
            map.piece[i] = piece_at(x * w / n, y * h / n, region);
            map.border[i] = sampled[r].max(0.0);
            map.height[i] = if structure.bevel > 0.0 {
                let (mut sum, mut weight) = (0.0, 0.0);
                for (s, (d, reg)) in sampled.iter().zip(&structure.regions).enumerate() {
                    if !present[s] {
                        continue;
                    }
                    let c = saturate(0.5 + d / structure.bevel);
                    sum += c * reg.height;
                    weight += c;
                }
                if weight > 0.0 {
                    sum / weight
                } else {
                    structure.regions[r].height
                }
            } else {
                structure.regions[r].height
            };
            if shading && structure.regions[r].shade > 0.0 && means[r] > 1e-3 {
                map.shade[i] = shaded(&class, &lumas, w, h, px, py, region, wrap) / means[r];
            }
        }
    }
    map
}

/// The original's luminance at a point, interpolated over only the texels of
/// `region`, so a neighbouring region's tone does not bleed across its edge.
#[allow(clippy::too_many_arguments)]
fn shaded(
    class: &[u8],
    lumas: &[f32],
    w: usize,
    h: usize,
    x: f32,
    y: f32,
    region: u8,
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
    let (mut sum, mut weight) = (0.0, 0.0);
    for (dx, dy, k) in [
        (0, 0, (1.0 - fx) * (1.0 - fy)),
        (1, 0, fx * (1.0 - fy)),
        (0, 1, (1.0 - fx) * fy),
        (1, 1, fx * fy),
    ] {
        let j = index(y0 as i64 + dy, h) * w + index(x0 as i64 + dx, w);
        if class[j] == region {
            sum += k * lumas[j];
            weight += k;
        }
    }
    if weight > 1e-6 {
        sum / weight
    } else {
        // The new texel's own original texel is in another region (a
        // contour crossed it): the nearest texel of its own will do.
        let j = index((y + 0.5).floor() as i64, h) * w + index((x + 0.5).floor() as i64, w);
        lumas[j]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipe::{Hex, Region};

    fn region(name: &str, key: Option<[u8; 3]>) -> Region {
        Region {
            name: name.into(),
            keys: key.map(Hex).into_iter().collect(),
            areas: Vec::new(),
            paint: None,
            height: 0.0,
            roughness: None,
            metal: None,
            shade: 0.0,
        }
    }

    fn structure(upscale: Upscale, regions: Vec<Region>) -> Structure {
        Structure {
            upscale,
            by: Match::Colour,
            blur: 0,
            clean: 0,
            bevel: 0.0,
            cut: false,
            regions,
        }
    }

    /// A 16 by 16 grey wall with a dark 6 by 4 window at (4, 6) and one
    /// stray dark texel at (12, 2).
    fn wall() -> Vec<u8> {
        let mut rgba = Vec::new();
        for y in 0..16 {
            for x in 0..16 {
                let window = (4..10).contains(&x) && (6..10).contains(&y);
                let stray = (x, y) == (12, 2);
                let c = if window || stray { 20 } else { 150 };
                rgba.extend([c, c, c + 5, 255]);
            }
        }
        rgba
    }

    fn original(rgba: &[u8]) -> Original<'_> {
        Original {
            width: 16,
            height: 16,
            rgba,
        }
    }

    #[test]
    fn texels_go_to_the_nearest_key_and_a_clean_up_removes_strays() {
        let rgba = wall();
        let mut s = structure(
            Upscale::Nearest,
            vec![
                region("wall", Some([140, 140, 140])),
                region("glass", Some([10, 10, 10])),
            ],
        );
        let class = classify(&s, &original(&rgba), false, true);
        assert_eq!(class[7 * 16 + 5], 1);
        assert_eq!(class[0], 0);
        assert_eq!(class[2 * 16 + 12], 1, "the stray before cleaning");
        s.clean = 1;
        let class = classify(&s, &original(&rgba), false, true);
        assert_eq!(class[2 * 16 + 12], 0, "the stray after");
        assert_eq!(
            class.iter().filter(|&&c| c == 1).count(),
            24,
            "the window kept"
        );
    }

    #[test]
    fn areas_override_the_colours() {
        let rgba = wall();
        let mut s = structure(
            Upscale::Nearest,
            vec![
                region("wall", Some([140, 140, 140])),
                region("glass", Some([10, 10, 10])),
            ],
        );
        s.regions.push(Region {
            areas: vec![[0, 0, 2, 16]],
            ..region("pilaster", None)
        });
        let class = classify(&s, &original(&rgba), false, true);
        assert!((0..16).all(|y| class[y * 16] == 2 && class[y * 16 + 1] == 2));
        assert_eq!(class[2], 0);
    }

    /// Nearest keeps the window a sharp rectangle at the new size, with its
    /// edge where the original's texels put it; the border distance is zero
    /// there and grows inward.
    #[test]
    fn nearest_keeps_square_corners_and_measures_the_border() {
        let rgba = wall();
        let s = structure(
            Upscale::Nearest,
            vec![
                region("wall", Some([140, 140, 140])),
                region("glass", Some([10, 10, 10])),
            ],
        );
        let map = trace(&s, &original(&rgba), false, true, 128);
        let at = |x: usize, y: usize| map.region[y * 128 + x];
        // The window spans texels 4..10 by 6..10: new texels 32..80 by 48..80.
        assert_eq!(at(32, 48), 1);
        assert_eq!(at(31, 48), 0);
        assert_eq!(at(79, 79), 1);
        assert_eq!(at(80, 79), 0);
        let border = |x: usize, y: usize| map.border[y * 128 + x];
        assert!(border(32, 64) < 0.01, "{}", border(32, 64));
        assert!(border(40, 64) > border(33, 64));
    }

    /// **The pieces** (T3e): each window of a region is its own piece,
    /// numbered in reading order, joined across the edge where the
    /// original tiles; every new texel of a piece carries its number.
    #[test]
    fn each_window_is_a_piece_numbered_in_reading_order() {
        // Three dark windows: two at the top, one touching both side edges.
        let mut rgba = Vec::new();
        for y in 0..16 {
            for x in 0..16 {
                let window = ((2..5).contains(&y) && ((2..5).contains(&x) || (9..12).contains(&x)))
                    || ((10..13).contains(&y) && !(2..=13).contains(&x));
                let c = if window { 20 } else { 150 };
                rgba.extend([c, c, c, 255]);
            }
        }
        let s = structure(
            Upscale::Nearest,
            vec![
                region("wall", Some([140, 140, 140])),
                region("glass", Some([10, 10, 10])),
            ],
        );
        let class = classify(&s, &original(&rgba), false, true);
        let (piece, regions) = pieces(&class, 16, 16, true);
        // The wall is one piece (0), then the windows in reading order.
        assert_eq!(regions, vec![0, 1, 1, 1]);
        assert_eq!(piece[0], 0);
        assert_eq!(piece[2 * 16 + 2], 1);
        assert_eq!(piece[2 * 16 + 9], 2);
        assert_eq!(piece[10 * 16], 3);
        assert_eq!(piece[10 * 16 + 15], 3, "joined across the edge");
        // Not tiled, the edge window is two pieces.
        let (_, apart) = pieces(&class, 16, 16, false);
        assert_eq!(apart.len(), 5);
        // Carried to the new size on the texel grid.
        let map = trace(&s, &original(&rgba), false, true, 64);
        assert_eq!(map.pieces, regions);
        assert_eq!(map.piece[10 * 64 + 40], 2);
        assert_eq!(map.piece[41 * 64 + 63], 3);
        assert_eq!(map.piece[0], 0);
        assert!(map.piece.iter().all(|&p| p != NO_PIECE));
    }

    /// Contour follows an outline: a disc drawn in texels comes out round.
    #[test]
    fn contour_rounds_a_disc() {
        let mut rgba = Vec::new();
        for y in 0..16 {
            for x in 0..16 {
                let (dx, dy) = (x as f32 + 0.5 - 8.0, y as f32 + 0.5 - 8.0);
                let c = if dx * dx + dy * dy <= 25.0 { 250 } else { 10 };
                rgba.extend([c, c, c, 255]);
            }
        }
        let s = structure(
            Upscale::Contour,
            vec![
                region("field", Some([0, 0, 0])),
                region("disc", Some([255, 255, 255])),
            ],
        );
        let map = trace(&s, &original(&rgba), false, false, 128);
        let row = (64..128)
            .take_while(|&x| map.region[64 * 128 + x] == 1)
            .count() as f32;
        let diagonal = (0..64)
            .take_while(|&i| map.region[(64 + i) * 128 + 64 + i] == 1)
            .count() as f32
            * std::f32::consts::SQRT_2;
        assert!((row - diagonal).abs() < 3.0, "{row} vs {diagonal}");
    }

    /// The bevel blends heights across an edge, and with none the height
    /// steps.
    #[test]
    fn a_bevel_ramps_the_height_across_the_edge() {
        let rgba = wall();
        let mut s = structure(
            Upscale::Nearest,
            vec![
                region("wall", Some([140, 140, 140])),
                Region {
                    height: -1.0,
                    ..region("glass", Some([10, 10, 10]))
                },
            ],
        );
        let stepped = trace(&s, &original(&rgba), false, true, 128);
        assert_eq!(stepped.height[64 * 128 + 31], 0.0);
        assert_eq!(stepped.height[64 * 128 + 32], -1.0);
        s.bevel = 0.02;
        let ramped = trace(&s, &original(&rgba), false, true, 128);
        let h = |x: usize| ramped.height[64 * 128 + x];
        assert!(h(31) < 0.0 && h(32) > -1.0, "{} {}", h(31), h(32));
        assert!(h(28) > h(31) && h(31) > h(32) && h(32) > h(36));
        assert_eq!(h(10), 0.0);
        assert_eq!(h(56), -1.0);
    }

    /// Matched by hue, a dark grey stays with the light grey's region where
    /// matched by colour it would go to the dark blue's.
    #[test]
    fn hue_matching_keeps_a_shaded_paint_together() {
        let mut rgba = Vec::new();
        for _y in 0..16 {
            for x in 0..16 {
                let c = match x {
                    0..8 => [40, 40, 100],
                    8..12 => [180, 180, 180],
                    _ => [50, 50, 50],
                };
                rgba.extend([c[0], c[1], c[2], 255]);
            }
        }
        let mut s = structure(
            Upscale::Nearest,
            vec![
                region("blue", Some([40, 40, 100])),
                region("grey", Some([180, 180, 180])),
            ],
        );
        let by_colour = classify(&s, &original(&rgba), false, false);
        assert_eq!(by_colour[15], 0);
        s.by = Match::Hue;
        let by_hue = classify(&s, &original(&rgba), false, false);
        assert_eq!(by_hue[15], 1);
        assert_eq!(by_hue[0], 0);
    }

    /// A clear texel takes its region from its solid neighbours, whatever
    /// colour it was stored with.
    #[test]
    fn clear_texels_grow_in_from_their_neighbours() {
        let mut rgba = Vec::new();
        for _y in 0..16 {
            for x in 0..16 {
                let (c, a) = if x < 8 { (250, 255) } else { (0, 0) };
                rgba.extend([c, c, c, a]);
            }
        }
        let s = structure(
            Upscale::Contour,
            vec![
                region("ink", Some([0, 0, 0])),
                region("paper", Some([255, 255, 255])),
            ],
        );
        let class = classify(&s, &original(&rgba), true, false);
        assert!(class.iter().all(|&c| c == 1), "{class:?}");
        let opaque = classify(&s, &original(&rgba), false, false);
        assert_eq!(opaque[15], 0);
    }

    /// The shading kept inside a region is the original's luminance over the
    /// region's mean, and it does not take its neighbour's tone at an edge.
    #[test]
    fn shading_is_relative_to_the_region_and_stays_inside_it() {
        let mut rgba = Vec::new();
        for _y in 0..16 {
            for x in 0..16 {
                let c = match x {
                    0..8 => 200,
                    8..12 => 40,
                    _ => 80,
                };
                rgba.extend([c, c, c, 255]);
            }
        }
        let s = structure(
            Upscale::Nearest,
            vec![
                region("light", Some([200, 200, 200])),
                Region {
                    shade: 1.0,
                    ..region("dark", Some([60, 60, 60]))
                },
            ],
        );
        let map = trace(&s, &original(&rgba), false, false, 64);
        let at = |x: usize| map.shade[32 * 64 + x];
        assert_eq!(at(4), 1.0, "a region that keeps no shading");
        assert!(at(34) < 1.0 && at(60) > 1.0, "{} {}", at(34), at(60));
        // Just inside the dark region's edge with the light one: no bleed.
        assert!(at(32) < 1.0, "{}", at(32));
    }
}
