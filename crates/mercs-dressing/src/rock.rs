//! Rocks: an icosphere displaced by seeded noise, squashed, terraced and
//! flattened at the foot.
//!
//! **Every level of detail is the same function sampled more or less
//! finely**: subdivision 3, 2 and 1 give exactly 1,280, 320 and 80
//! triangles, and the displacement is a function of the direction on the
//! sphere, so a coarser level keeps the finer one's silhouette.
//!
//! The texture coordinates are a box projection per triangle (the rock map
//! tiles), so vertices are not shared across triangles; the normals are the
//! welded mesh's, so the shading stays smooth.

use std::collections::HashMap;

use crate::mesh::{Mesh, V3, add, cross, normalize, scale, sub};
use crate::noise::fbm3;

/// A rock's shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// Half-extents before displacement, metres.
    pub size: V3,
    /// How far the noise moves the surface, a share of the radius.
    pub bumps: f32,
    /// The noise's scale on the unit sphere.
    pub frequency: f32,
    /// Ridged noise (sharp edges) against smooth, `0` to `1`.
    pub sharp: f32,
    /// Terracing into horizontal layers, `0` for none.
    pub strata: f32,
    /// The share of the height cut off flat at the foot.
    pub flat: f32,
    /// Metres the flat foot sits below the ground, so it never shows a gap.
    pub sunk: f32,
    /// Metres per tile of the rock map.
    pub tile: f32,
    /// Planes cut through the shape, for flat faces and edges: `0` for a
    /// rounded stone, ten or so for a fractured block.
    pub facets: u32,
    /// **How square the shape is** before the noise and the cuts: `0` an
    /// ellipsoid (every rock but a bed), more a rounded box (a superellipsoid
    /// of exponent `2 + 2·boxy`): an outcrop's beds, flat on top and steep at
    /// their edges (item 11's bolder outcrops, ADR 0201).
    pub boxy: f32,
}

fn icosphere(level: u32) -> (Vec<V3>, Vec<[u32; 3]>) {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut v: Vec<V3> = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ]
    .iter()
    .map(|&p| normalize(p))
    .collect();
    let mut f: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..level {
        let mut cache: HashMap<(u32, u32), u32> = HashMap::new();
        let mut mid = |a: u32, b: u32, v: &mut Vec<V3>| -> u32 {
            let key = (a.min(b), a.max(b));
            if let Some(&i) = cache.get(&key) {
                return i;
            }
            let p = normalize(scale(add(v[a as usize], v[b as usize]), 0.5));
            v.push(p);
            let i = (v.len() - 1) as u32;
            cache.insert(key, i);
            i
        };
        let mut next = Vec::with_capacity(f.len() * 4);
        for &[a, b, c] in &f {
            let ab = mid(a, b, &mut v);
            let bc = mid(b, c, &mut v);
            let ca = mid(c, a, &mut v);
            next.extend_from_slice(&[[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        f = next;
    }
    (v, f)
}

/// The surface point in the direction `d` (unit), before the foot is cut.
/// `planes` are the cuts: a unit normal and its distance from the centre.
fn surface(shape: &Shape, seed: u64, d: V3, planes: &[(V3, f32)]) -> V3 {
    let q = scale(d, shape.frequency);
    let smooth = fbm3(seed, q, 5);
    let ridged = 1.0 - 2.0 * fbm3(seed ^ 0x5EED, q, 4).abs();
    let n = smooth * (1.0 - shape.sharp) + ridged * shape.sharp;
    let mut r = 1.0 + shape.bumps * n;
    if shape.boxy > 0.0 {
        // The superellipsoid's radius along `d`; an ellipsoid's (1) takes
        // no arithmetic, so every other rock is the same to the bit.
        let e = 2.0 + 2.0 * shape.boxy;
        let s = d[0].abs().powf(e) + d[1].abs().powf(e) + d[2].abs().powf(e);
        r *= s.powf(-1.0 / e);
    }
    for &(normal, distance) in planes {
        let facing = crate::mesh::dot(d, normal);
        if facing > 1e-3 {
            r = r.min(distance / facing + shape.bumps * 0.15 * n);
        }
    }
    let mut p = [
        d[0] * r * shape.size[0],
        d[1] * r * shape.size[1],
        d[2] * r * shape.size[2],
    ];
    if shape.strata > 0.0 {
        // Pull heights toward layer steps a fifth of the height apart.
        let layer = shape.size[1] * 0.4;
        let k = p[1] / layer;
        let t = ((k - k.floor()) * 2.0 - 1.0).clamp(-1.0, 1.0);
        let step = k.floor() + t * t * t * 0.5 + 0.5;
        p[1] += (step * layer - p[1]) * shape.strata;
    }
    p
}

/// A rock at one level of detail (`level` 1 to 3), its foot on the ground
/// at the origin.
#[must_use]
pub fn rock(shape: &Shape, seed: u64, level: u32) -> Mesh {
    let (dirs, faces) = icosphere(level);
    let (positions, normals) = placed(shape, seed, &dirs, &faces);
    let mut mesh = Mesh::default();
    for &[a, b, c] in &faces {
        let [pa, pb, pc] = [a, b, c].map(|i| positions[i as usize]);
        let project = projection(shape, pa, pb, pc);
        let base = mesh.positions.len() as u32;
        for i in [a, b, c] {
            let p = positions[i as usize];
            mesh.vertex(p, normalize(normals[i as usize]), project(p), 0.0);
        }
        mesh.triangle(base, base + 1, base + 2);
    }
    mesh
}

/// The icosphere's directions taken to the rock's surface, and the welded
/// mesh's normals there (summed, not normalised).
fn placed(shape: &Shape, seed: u64, dirs: &[V3], faces: &[[u32; 3]]) -> (Vec<V3>, Vec<V3>) {
    let mut cuts = crate::rng::Rng::new(seed ^ 0xFACE7);
    let planes: Vec<(V3, f32)> = (0..shape.facets)
        .map(|_| (normalize(cuts.in_ball()), cuts.range(0.7, 0.95)))
        .collect();
    let cut = -shape.size[1] * (1.0 - 2.0 * shape.flat);
    let lift = -cut - shape.sunk;
    let positions: Vec<V3> = dirs
        .iter()
        .map(|&d| {
            let mut p = surface(shape, seed, d, &planes);
            p[1] = p[1].max(cut) + lift;
            p
        })
        .collect();
    let mut normals = vec![[0.0f32; 3]; positions.len()];
    for &[a, b, c] in faces {
        let n = cross(
            sub(positions[b as usize], positions[a as usize]),
            sub(positions[c as usize], positions[a as usize]),
        );
        for i in [a, b, c] {
            normals[i as usize] = add(normals[i as usize], n);
        }
    }
    (positions, normals)
}

/// The box projection a face's texture coordinates take: along the axis
/// its normal leans on most.
fn projection(shape: &Shape, pa: V3, pb: V3, pc: V3) -> impl Fn(V3) -> [f32; 2] {
    let n = cross(sub(pb, pa), sub(pc, pa));
    let ax = [n[0].abs(), n[1].abs(), n[2].abs()];
    let tile = shape.tile;
    move |p: V3| -> [f32; 2] {
        if ax[1] >= ax[0] && ax[1] >= ax[2] {
            [p[0] / tile, p[2] / tile]
        } else if ax[0] >= ax[2] {
            [p[2] / tile, -p[1] / tile]
        } else {
            [p[0] / tile, -p[1] / tile]
        }
    }
}

/// **Level `level`'s morph onto level `level - 1`** (N10), vertex for
/// vertex as [`rock`] lays level `level`. A vertex the coarser sphere has
/// is the same point on both; one the last subdivision made at an edge's
/// middle goes to the middle of that edge on the coarser rock, its normal
/// to the mean of the edge's ends' and its texture coordinates to the
/// coarser face's own projection. Fully morphed, the finer rock is the
/// coarser one exactly. Level 0 has nothing coarser and keeps its place.
#[must_use]
pub fn rock_morph(shape: &Shape, seed: u64, level: u32) -> crate::mesh::Morph {
    let fine = rock(shape, seed, level);
    let mut morph = crate::mesh::Morph::identity(&fine);
    if level == 0 {
        return morph;
    }
    let (_, faces) = icosphere(level);
    let (dirs_c, faces_c) = icosphere(level - 1);
    let (coarse, sums) = placed(shape, seed, &dirs_c, &faces_c);
    let normals: Vec<V3> = sums.iter().map(|&n| normalize(n)).collect();
    // Each new vertex's edge, from the middle face each coarse face makes.
    let mut parents: HashMap<u32, (u32, u32)> = HashMap::new();
    for (j, &[a, b, c]) in faces_c.iter().enumerate() {
        let [ab, bc, ca] = faces[4 * j + 3];
        parents.insert(ab, (a, b));
        parents.insert(bc, (b, c));
        parents.insert(ca, (c, a));
    }
    let mut v = 0usize;
    for (f, face) in faces.iter().enumerate() {
        let [pa, pb, pc] = faces_c[f / 4].map(|i| coarse[i as usize]);
        let project = projection(shape, pa, pb, pc);
        for &i in face {
            let (p, n) = match parents.get(&i) {
                Some(&(a, b)) => (
                    scale(add(coarse[a as usize], coarse[b as usize]), 0.5),
                    scale(add(normals[a as usize], normals[b as usize]), 0.5),
                ),
                None => (coarse[i as usize], normals[i as usize]),
            };
            morph.positions[v] = p;
            morph.normals[v] = n;
            morph.uvs[v] = project(p);
            v += 1;
        }
    }
    morph
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOULDER: Shape = Shape {
        size: [1.2, 0.9, 1.0],
        bumps: 0.25,
        frequency: 1.6,
        sharp: 0.3,
        strata: 0.0,
        flat: 0.25,
        sunk: 0.1,
        tile: 1.5,
        facets: 8,
        boxy: 0.0,
    };

    #[test]
    fn the_levels_have_the_icosphere_counts() {
        for (level, triangles) in [(1, 80), (2, 320), (3, 1280)] {
            let m = rock(&BOULDER, 3, level);
            assert_eq!(m.triangles(), triangles);
            m.check().unwrap();
        }
    }

    /// **A boxy shape fills its box's corners**: the farthest point along
    /// the diagonal of `x` and `z` (in shares of the half-extents) is past
    /// an ellipsoid's √2, and the same shape with `boxy` 0 keeps within it.
    #[test]
    fn a_boxy_shape_fills_its_corners() {
        let reach = |boxy: f32| {
            let shape = Shape {
                bumps: 0.0,
                facets: 0,
                boxy,
                ..BOULDER
            };
            rock(&shape, 3, 3)
                .positions
                .iter()
                .map(|p| p[0] / shape.size[0] + p[2] / shape.size[2])
                .fold(f32::MIN, f32::max)
        };
        assert!(reach(0.0) <= 1.415, "the ellipsoid's {}", reach(0.0));
        assert!(reach(2.0) > 1.6, "the box's {}", reach(2.0));
    }

    #[test]
    fn the_foot_is_flat_and_just_below_the_ground() {
        let m = rock(&BOULDER, 3, 3);
        let (lo, hi) = m.bounds().unwrap();
        assert!(
            (lo[1] + BOULDER.sunk).abs() < 1e-4,
            "the foot is at {}",
            lo[1]
        );
        assert!(hi[1] > 0.5, "the rock stands {} high", hi[1]);
    }

    #[test]
    fn the_rock_faces_outward() {
        // Winding counter-clockwise from outside: the geometric normal of
        // most triangles agrees with the vertex normals.
        let m = rock(&BOULDER, 3, 2);
        let agree = m
            .indices
            .chunks_exact(3)
            .filter(|t| {
                let [a, b, c] = [0, 1, 2].map(|k| m.positions[t[k] as usize]);
                let n = cross(sub(b, a), sub(c, a));
                crate::mesh::dot(n, m.normals[t[0] as usize]) > 0.0
            })
            .count();
        assert!(
            agree * 10 > m.triangles() * 9,
            "{agree} of {} face out",
            m.triangles()
        );
    }
}
