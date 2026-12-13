//! **How continuous a prop's change of level is** (N10): the census that
//! chose how the levels meet, and the check that holds the choice.
//!
//! Each level is drawn on the CPU as a silhouette (orthographic, from
//! [`AZIMUTHS`] directions round the prop, cut out by the foliage map's
//! alpha as the client cuts it), and compared with the next level's:
//!
//! - **the switch**: the share of the two levels' covered pixels that one
//!   covers and the other does not, which a change of level at that
//!   distance turns over at once (a hard switch), or block by block across
//!   a band (D3b's complementary dither);
//! - **the residual**: the same share between a level *fully morphed*
//!   toward the next (its `Mesh::morph` targets) and that next level, which
//!   is what a nested library's change of level turns over (none, when the
//!   morph lands on the coarser surface);
//! - **the largest step**: the most that one sixteenth of the morph turns
//!   over, the morph's own pace.
//!
//! Shares are of the union of the two silhouettes, so a tree and a tuft
//! read alike. Deterministic: integer pixel walks and `f32` arithmetic.

use crate::maps::Maps;
use crate::mesh::{Mesh, V3};
use crate::props::{LEVELS, Material, Part, Prop};

/// The directions each silhouette is drawn from, about `y`.
pub const AZIMUTHS: u32 = 8;

/// A silhouette's side, pixels.
pub const SIDE: u32 = 256;

/// Steps the morph is sampled at for its largest step.
pub const STEPS: u32 = 16;

/// One boundary's figures, each the mean over [`AZIMUTHS`] and the worst
/// of them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Boundary {
    /// From level `level` to `level + 1`.
    pub level: usize,
    pub switch_mean: Share,
    pub switch_worst: Share,
    /// `None` for a level with no morph targets.
    pub residual_mean: Option<Share>,
    pub residual_worst: Option<Share>,
    pub step_worst: Option<Share>,
    /// Pixels in the larger silhouette at [`SIDE`], the mean over azimuths:
    /// what the shares are of.
    pub pixels: f64,
}

/// A change between two silhouettes, two ways (each a share of their
/// union): **pixel**, the share of pixels one covers and the other does
/// not, which also counts a cut-out leaf's pattern sliding under a card
/// that merely moves or grows; and **block**, the change in covered share
/// over [`BLOCK`]-pixel squares, which reads what the eye reads at a
/// distance (a crown thinning, a branch appearing) and not the leaves'
/// pattern.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Share {
    pub pixel: f64,
    pub block: f64,
}

/// The side of the squares [`Share::block`] averages over, pixels.
pub const BLOCK: u32 = 8;

/// The maps a part samples, by its material.
fn maps_of(maps: &[(Material, Maps)], material: Material) -> Option<&Maps> {
    maps.iter().find(|(m, _)| *m == material).map(|(_, m)| m)
}

/// Whether the map's albedo at `uv` passes the cut-out (wrapped).
fn passes(maps: &Maps, uv: [f32; 2]) -> bool {
    let size = maps.size as i64;
    let wrap = |t: f32| ((t * maps.size as f32).floor() as i64).rem_euclid(size);
    maps.albedo[(wrap(uv[1]) * size + wrap(uv[0])) as usize][3] >= 128
}

/// The vertex positions and texture coordinates of `mesh`, morphed `m` of
/// the way to its targets.
fn morphed(mesh: &Mesh, m: f32) -> (Vec<V3>, Vec<[f32; 2]>) {
    match (&mesh.morph, m > 0.0) {
        (Some(t), true) => (
            mesh.positions
                .iter()
                .zip(&t.positions)
                .map(|(a, b)| std::array::from_fn(|k| a[k] + (b[k] - a[k]) * m))
                .collect(),
            mesh.uvs
                .iter()
                .zip(&t.uvs)
                .map(|(a, b)| std::array::from_fn(|k| a[k] + (b[k] - a[k]) * m))
                .collect(),
        ),
        _ => (mesh.positions.clone(), mesh.uvs.clone()),
    }
}

/// **A level's silhouette** from `azimuth` radians about `y`, morphed `m`
/// of the way to the next level: `side²` covered flags over the square
/// `span` metres wide, the prop's foot at the bottom middle.
#[must_use]
pub fn silhouette(
    parts: &[Part],
    maps: &[(Material, Maps)],
    azimuth: f32,
    span: f32,
    side: u32,
    m: f32,
) -> Vec<bool> {
    let (s, c) = azimuth.sin_cos();
    let scale = side as f32 / span;
    let to_pixel = |p: V3| -> [f32; 2] {
        let x = p[0] * c + p[2] * s;
        [(x + span * 0.5) * scale, (span - p[1]) * scale]
    };
    let mut covered = vec![false; (side * side) as usize];
    for part in parts {
        let source = maps_of(maps, part.material);
        let cutout = part.material.cutout();
        let (positions, uvs) = morphed(&part.mesh, m);
        for tri in part.mesh.indices.chunks_exact(3) {
            let [i0, i1, i2] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            let p = [
                to_pixel(positions[i0]),
                to_pixel(positions[i1]),
                to_pixel(positions[i2]),
            ];
            let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
            if area.abs() < 1e-9 {
                continue;
            }
            let lo_x = p
                .iter()
                .map(|v| v[0])
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0) as u32;
            let hi_x = p
                .iter()
                .map(|v| v[0])
                .fold(f32::MIN, f32::max)
                .ceil()
                .min(side as f32) as u32;
            let lo_y = p
                .iter()
                .map(|v| v[1])
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0) as u32;
            let hi_y = p
                .iter()
                .map(|v| v[1])
                .fold(f32::MIN, f32::max)
                .ceil()
                .min(side as f32) as u32;
            for y in lo_y..hi_y {
                for x in lo_x..hi_x {
                    let at = (y * side + x) as usize;
                    if covered[at] {
                        continue;
                    }
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let w0 =
                        ((p[1][0] - px) * (p[2][1] - py) - (p[2][0] - px) * (p[1][1] - py)) / area;
                    let w1 =
                        ((p[2][0] - px) * (p[0][1] - py) - (p[0][0] - px) * (p[2][1] - py)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    if cutout && let Some(source) = source {
                        let uv = [
                            w0 * uvs[i0][0] + w1 * uvs[i1][0] + w2 * uvs[i2][0],
                            w0 * uvs[i0][1] + w1 * uvs[i1][1] + w2 * uvs[i2][1],
                        ];
                        if !passes(source, uv) {
                            continue;
                        }
                    }
                    covered[at] = true;
                }
            }
        }
    }
    covered
}

/// The share of the union that one of `a` and `b` covers and the other
/// does not, and the larger's count.
fn changed(a: &[bool], b: &[bool]) -> (Share, usize) {
    let (mut either, mut one, mut na, mut nb) = (0usize, 0usize, 0usize, 0usize);
    for (&x, &y) in a.iter().zip(b) {
        either += usize::from(x || y);
        one += usize::from(x != y);
        na += usize::from(x);
        nb += usize::from(y);
    }
    let blocks = SIDE / BLOCK;
    let (mut moved, mut most) = (0u64, 0u64);
    for by in 0..blocks {
        for bx in 0..blocks {
            let (mut ca, mut cb) = (0u64, 0u64);
            for y in by * BLOCK..(by + 1) * BLOCK {
                for x in bx * BLOCK..(bx + 1) * BLOCK {
                    let at = (y * SIDE + x) as usize;
                    ca += u64::from(a[at]);
                    cb += u64::from(b[at]);
                }
            }
            moved += ca.abs_diff(cb);
            most += ca.max(cb);
        }
    }
    (
        Share {
            pixel: one as f64 / either.max(1) as f64,
            block: moved as f64 / most.max(1) as f64,
        },
        na.max(nb),
    )
}

/// The square every level of `prop` is drawn in: its widest reach and its
/// height, over every level and every target.
fn span_of(prop: &Prop) -> f32 {
    let mut span = 0.01f32;
    for level in &prop.levels {
        for part in level {
            let targets = part.mesh.morph.iter().flat_map(|m| m.positions.iter());
            for p in part.mesh.positions.iter().chain(targets) {
                span = span.max(2.0 * p[0].hypot(p[2])).max(p[1]);
            }
        }
    }
    span * 1.02
}

/// **A prop's boundaries**, level 0 to 1 and 1 to 2.
#[must_use]
pub fn boundaries(prop: &Prop, maps: &[(Material, Maps)]) -> Vec<Boundary> {
    let span = span_of(prop);
    let has_morph = |l: usize| prop.levels[l].iter().any(|p| p.mesh.morph.is_some());
    (0..LEVELS - 1)
        .map(|level| {
            let morphs = has_morph(level);
            let mut out = Boundary {
                level,
                ..Boundary::default()
            };
            let (mut switch, mut residual, mut step, mut pixels) =
                (Vec::new(), Vec::new(), Share::default(), 0.0f64);
            for k in 0..AZIMUTHS {
                let a = k as f32 / AZIMUTHS as f32 * std::f32::consts::TAU;
                let draw = |l: usize, m: f32| silhouette(&prop.levels[l], maps, a, span, SIDE, m);
                let fine = draw(level, 0.0);
                let coarse = draw(level + 1, 0.0);
                let (share, larger) = changed(&fine, &coarse);
                switch.push(share);
                pixels += larger as f64;
                if morphs {
                    let mut previous = fine;
                    for i in 1..=STEPS {
                        let next = draw(level, i as f32 / STEPS as f32);
                        let (s, _) = changed(&previous, &next);
                        step.pixel = step.pixel.max(s.pixel);
                        step.block = step.block.max(s.block);
                        previous = next;
                    }
                    residual.push(changed(&previous, &coarse).0);
                }
            }
            let mean = |v: &[Share]| Share {
                pixel: v.iter().map(|s| s.pixel).sum::<f64>() / v.len().max(1) as f64,
                block: v.iter().map(|s| s.block).sum::<f64>() / v.len().max(1) as f64,
            };
            let worst = |v: &[Share]| Share {
                pixel: v.iter().map(|s| s.pixel).fold(0.0, f64::max),
                block: v.iter().map(|s| s.block).fold(0.0, f64::max),
            };
            out.switch_mean = mean(&switch);
            out.switch_worst = worst(&switch);
            out.pixels = pixels / f64::from(AZIMUTHS);
            if morphs {
                out.residual_mean = Some(mean(&residual));
                out.residual_worst = Some(worst(&residual));
                out.step_worst = Some(step);
            }
            out
        })
        .collect()
}

/// **How far each coarser level is from level 0** (N21), levels 1 and 2:
/// the mean over [`AZIMUTHS`] of the change between level 0's silhouette
/// and the level's, and of the share of level 0's covered pixels the level
/// does not cover, which is what a camera coming near sees arrive across
/// the level's changes however they are made (a branch grown out of its
/// parent included).
#[must_use]
pub fn from_finest(prop: &Prop, maps: &[(Material, Maps)]) -> Vec<(Share, f64)> {
    let span = span_of(prop);
    (1..LEVELS)
        .map(|level| {
            let (mut share, mut lost) = (Share::default(), 0.0f64);
            for k in 0..AZIMUTHS {
                let a = k as f32 / AZIMUTHS as f32 * std::f32::consts::TAU;
                let finest = silhouette(&prop.levels[0], maps, a, span, SIDE, 0.0);
                let this = silhouette(&prop.levels[level], maps, a, span, SIDE, 0.0);
                let (s, _) = changed(&finest, &this);
                share.pixel += s.pixel / f64::from(AZIMUTHS);
                share.block += s.block / f64::from(AZIMUTHS);
                let covered = finest.iter().filter(|&&c| c).count().max(1);
                let missing = finest
                    .iter()
                    .zip(&this)
                    .filter(|(f, t)| **f && !**t)
                    .count();
                lost += missing as f64 / covered as f64 / f64::from(AZIMUTHS);
            }
            (share, lost)
        })
        .collect()
}

/// **The cards a coarser level shares with a finer one**: the share of
/// the coarser level's foliage quads whose foot (the middle of its first
/// edge) and direction a quad of the finer level has, to a millimetre and
/// a hundredth. 1 for nested cards; near 0 for cards drawn afresh.
#[must_use]
pub fn shared_cards(fine: &[Part], coarse: &[Part]) -> Option<f64> {
    let quads = |parts: &[Part]| -> Vec<(V3, V3)> {
        parts
            .iter()
            .filter(|p| p.material == Material::Foliage)
            .flat_map(|p| {
                p.mesh.positions.chunks_exact(4).map(|q| {
                    let foot = std::array::from_fn(|k| (q[0][k] + q[1][k]) * 0.5);
                    let tip: V3 = std::array::from_fn(|k| (q[2][k] + q[3][k]) * 0.5);
                    let d: V3 = std::array::from_fn(|k| tip[k] - foot[k]);
                    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
                    (foot, d.map(|v| v / l))
                })
            })
            .collect()
    };
    let (f, c) = (quads(fine), quads(coarse));
    if c.is_empty() {
        return None;
    }
    let near = |a: V3, b: V3, e: f32| (0..3).all(|k| (a[k] - b[k]).abs() <= e);
    let shared = c
        .iter()
        .filter(|(foot, dir)| {
            f.iter()
                .any(|(g, e)| near(*foot, *g, 1e-3) && near(*dir, *e, 1e-2))
        })
        .count();
    Some(shared as f64 / c.len() as f64)
}
