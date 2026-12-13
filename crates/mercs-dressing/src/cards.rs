//! Shrubs and grass tufts as cards: textured quads with a cut-out, drawn
//! two-sided, their normals bent outward (shrubs) or upward (grass) so they
//! light as a volume rather than as flat planes.

use crate::maps::FoliageCell;
use crate::mesh::{Mesh, V3, add, cross, normalize, rotate, scale, sub};
use crate::rng::Rng;

/// A shrub: a few short stems and a dome of cards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shrub {
    pub cell: FoliageCell,
    /// Half the shrub's width and its height, metres.
    pub radius: f32,
    pub height: f32,
    /// A card's side, metres.
    pub card: f32,
    /// Cards at full detail.
    pub cards: u32,
    pub stems: u32,
}

/// Triangles a shrub's stems take: three sides, two pieces each.
#[must_use]
pub fn stem_triangles(p: &Shrub) -> u32 {
    p.stems * 3 * 2 * 2
}

/// A shrub of `count` cards, with its stems or without. Fewer cards than
/// [`Shrub::cards`] are larger, so a coarser level keeps the dome's cover.
#[must_use]
pub fn shrub(p: &Shrub, count: u32, stems: bool, rng: &mut Rng) -> Mesh {
    let mut mesh = Mesh::default();
    let mut stem_rng = rng.fork(1);
    if stems {
        for _ in 0..p.stems {
            let a = stem_rng.range(0.0, std::f32::consts::TAU);
            let lean = stem_rng.range(0.3, 0.7);
            let dir = normalize([a.cos() * lean, 1.0, a.sin() * lean]);
            let len = p.height * stem_rng.range(0.4, 0.7);
            tube(&mut mesh, [0.0; 3], dir, len, p.card * 0.03, 3, 2);
        }
    }
    let centre = [0.0, p.height * 0.3, 0.0];
    let grow = (p.cards as f32 / count.max(1) as f32).powf(0.25).max(1.0);
    for _ in 0..count {
        // A point in the upper half of the dome, its card reaching outward.
        let mut q = rng.in_ball();
        q[1] = q[1].abs();
        let at = [
            q[0] * p.radius * 0.7,
            q[1] * p.height * 0.75,
            q[2] * p.radius * 0.7,
        ];
        let mut out = normalize(add(
            sub(at, [0.0, -p.height * 0.2, 0.0]),
            scale(rng.in_ball(), 0.6),
        ));
        out[1] = out[1].max(0.15);
        let out = normalize(out);
        let side = normalize(cross(
            out,
            normalize(add([0.0, 1.0, 0.0], scale(rng.in_ball(), 0.8))),
        ));
        let size = p.card * grow * rng.range(0.8, 1.2);
        let normal = normalize(add(
            scale(normalize(sub(at, centre)), 0.75),
            [0.0, 0.25, 0.0],
        ));
        card(
            &mut mesh,
            at,
            out,
            side,
            size,
            normal,
            p.cell,
            (at[1] / p.height).clamp(0.2, 1.0),
        );
    }
    // A card tilted at the foot dips its lower corner under the ground;
    // press it onto the ground instead, where it is out of sight anyway.
    for v in &mut mesh.positions {
        v[1] = v[1].max(-0.02);
    }
    mesh
}

/// A grass tuft: blades of the grass cell crossed round the vertical, each
/// bent outward in `segments` pieces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuft {
    pub height: f32,
    pub width: f32,
    /// How far the blades lean out, a share of their height.
    pub spread: f32,
}

/// A tuft with `cards` crossed cards of `segments` pieces each.
#[must_use]
pub fn tuft(p: &Tuft, cards: u32, segments: u32, rng: &mut Rng) -> Mesh {
    let mut mesh = Mesh::default();
    let turn = std::f32::consts::PI / cards.max(1) as f32;
    let start = rng.range(0.0, std::f32::consts::PI);
    for c in 0..cards {
        let a = start + turn * c as f32 + rng.signed() * 0.2;
        let side = [a.cos(), 0.0, a.sin()];
        let out = normalize(cross([0.0, 1.0, 0.0], side));
        let lean = p.spread * rng.range(0.5, 1.0) * if c % 2 == 0 { 1.0 } else { -1.0 };
        let height = p.height * rng.range(0.8, 1.1);
        let offset = scale(out, p.width * 0.15 * rng.signed());
        let mut rows = Vec::new();
        for s in 0..=segments {
            let t = s as f32 / segments as f32;
            let centre = add(
                offset,
                add(scale(out, lean * height * t * t), [0.0, height * t, 0.0]),
            );
            let half = scale(side, p.width * 0.5 * (1.0 - 0.3 * t));
            let normal = normalize(add([0.0, 1.0, 0.0], scale(out, 0.35 * lean.signum())));
            let l = mesh.vertex(sub(centre, half), normal, FoliageCell::Grass.uv(0.0, t), t);
            let r = mesh.vertex(add(centre, half), normal, FoliageCell::Grass.uv(1.0, t), t);
            rows.push((l, r));
        }
        for w in rows.windows(2) {
            mesh.quad(w[0].0, w[0].1, w[1].1, w[1].0);
        }
    }
    mesh
}

/// The blades level 0 of a nested tuft keeps at each level (N10): six,
/// then every other one, then two of those. Their leans alternate within
/// each level, so a coarser tuft still leans both ways.
const NESTED_BLADES: [&[usize]; 3] = [&[0, 1, 2, 3, 4, 5], &[0, 2, 4], &[0, 2]];

/// The lean's side for level 0's six blades, alternating within each of
/// [`NESTED_BLADES`]' subsets.
const NESTED_LEAN: [f32; 6] = [1.0, -1.0, -1.0, 1.0, 1.0, -1.0];

/// **A grass tuft's three levels, nested** (N10): level 0 is six blades in
/// two pieces, as [`tuft`] fans them; level 1 keeps blades 0, 2 and 4 (60
/// degrees apart, as `tuft`'s three are) in one piece; level 2 keeps 0 and
/// 2. Levels 0 and 1 carry their morph onto the next: a kept blade's bend
/// straightens onto the coarser blade, a dropped blade sinks to its foot.
#[must_use]
pub fn nested_tuft(p: &Tuft, rng: &mut Rng) -> Vec<Mesh> {
    struct Blade {
        side: V3,
        out: V3,
        lean: f32,
        height: f32,
        offset: V3,
    }
    let count = NESTED_BLADES[0].len();
    let turn = std::f32::consts::PI / count as f32;
    let start = rng.range(0.0, std::f32::consts::PI);
    let blades: Vec<Blade> = (0..count)
        .map(|c| {
            let a = start + turn * c as f32 + rng.signed() * 0.2;
            let side = [a.cos(), 0.0, a.sin()];
            let out = normalize(cross([0.0, 1.0, 0.0], side));
            let lean = p.spread * rng.range(0.5, 1.0) * NESTED_LEAN[c];
            let height = p.height * rng.range(0.8, 1.1);
            let offset = scale(out, p.width * 0.15 * rng.signed());
            Blade {
                side,
                out,
                lean,
                height,
                offset,
            }
        })
        .collect();
    // A blade's two vertices at `t` up it, bent in `segments` pieces: the
    // pieces' rows lie on the bent curve, and between them on the chord.
    let row = |b: &Blade, t: f32| -> (V3, V3) {
        let centre = add(
            b.offset,
            add(
                scale(b.out, b.lean * b.height * t * t),
                [0.0, b.height * t, 0.0],
            ),
        );
        let half = scale(b.side, p.width * 0.5 * (1.0 - 0.3 * t));
        (sub(centre, half), add(centre, half))
    };
    let segments = [2u32, 1, 1];
    (0..NESTED_BLADES.len())
        .map(|l| {
            let mut mesh = Mesh::default();
            let mut morph = crate::mesh::Morph::default();
            let next = NESTED_BLADES.get(l + 1);
            for &c in NESTED_BLADES[l] {
                let b = &blades[c];
                let normal = normalize(add([0.0, 1.0, 0.0], scale(b.out, 0.35 * b.lean.signum())));
                let kept = next.is_some_and(|n| n.contains(&c));
                let coarse = segments.get(l + 1).copied().unwrap_or(1);
                let mut rows = Vec::new();
                for s in 0..=segments[l] {
                    let t = s as f32 / segments[l] as f32;
                    let (left, right) = row(b, t);
                    // Where this row lies on the next level's blade: on the
                    // chord of the piece holding it, or at the blade's foot.
                    let (tl, tr) = if kept {
                        let piece = ((t * coarse as f32).floor() as u32).min(coarse - 1);
                        let (t0, t1) = (
                            piece as f32 / coarse as f32,
                            (piece + 1) as f32 / coarse as f32,
                        );
                        let f = (t - t0) / (t1 - t0);
                        let (l0, r0) = row(b, t0);
                        let (l1, r1) = row(b, t1);
                        (crate::mesh::lerp3(l0, l1, f), crate::mesh::lerp3(r0, r1, f))
                    } else {
                        (b.offset, b.offset)
                    };
                    let lv = mesh.vertex(left, normal, FoliageCell::Grass.uv(0.0, t), t);
                    let rv = mesh.vertex(right, normal, FoliageCell::Grass.uv(1.0, t), t);
                    morph.push(tl, normal, FoliageCell::Grass.uv(0.0, t), t);
                    morph.push(tr, normal, FoliageCell::Grass.uv(1.0, t), t);
                    rows.push((lv, rv));
                }
                for w in rows.windows(2) {
                    mesh.quad(w[0].0, w[0].1, w[1].1, w[1].0);
                }
            }
            if next.is_some() {
                mesh.morph = Some(morph);
            }
            mesh
        })
        .collect()
}

/// **A fan of cards** (item 11, ADR 0201): the ground cover's ferns, weeds,
/// meadow flowers and dry grass. Its cards stand round the foot, each a
/// strip of one cell from its foot (`t` 0) to its tip (`t` 1) heading out
/// along its own bearing: it leaves the ground at `rise` and arches down by
/// `droop`, its width across the bearing, so an upright card is a blade
/// leaning out and a low one a frond or a leaf lying open to the sky.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fan {
    pub cell: FoliageCell,
    /// Level 0's cards.
    pub blades: usize,
    /// A card's length along its curve, metres (each its own, 0.85 to 1.1
    /// of it).
    pub length: f32,
    pub width: f32,
    /// The narrowing toward the tip, a share of `width`; 0 leaves the
    /// cell's own outline to shape it.
    pub taper: f32,
    /// The angle a card leaves the ground at, radians (each its own, within
    /// [`FAN_RISE_JITTER`] of it).
    pub rise: f32,
    /// How far its tip falls below the straight line, a share of its length.
    pub droop: f32,
    /// The arc the bearings span: π crosses the cards as a tuft's (every
    /// other one turned to lean the other way), τ rings them (a fern's
    /// fronds, a rosette's leaves).
    pub around: f32,
    /// The pieces a card bends in at levels 0, 1 and 2, each a multiple of
    /// the next, so every row a coarser level lays is one the finer laid
    /// and the morph lands on it exactly.
    pub segments: [u32; 3],
    /// How far a card's foot may sit from the centre, metres.
    pub foot: f32,
    /// **The whole plant's lean** (ADR 0201 section 10): each point moved
    /// along one bearing by this share of its height, so the plant leans
    /// with its feet where they were; `0` draws no bearing, so a fan of
    /// none is drawn as before to the byte.
    pub lean: f32,
    /// **Its sway weight at a card's tip** (ADR 0201 section 10), from 0 at
    /// its foot along its length: 1 a tuft's; a tall plant's more, so its
    /// tip travels further in the same wind.
    pub sway: f32,
}

impl Fan {
    /// **The farthest any of its levels reaches from its foot** across the
    /// ground, metres, at the most its variants may draw ([`FAN_VARIETY`]):
    /// a card's foot, its run along the ground at its lowest rise, half its
    /// width and its lean at its height.
    #[must_use]
    pub fn reach(&self) -> f32 {
        let [length, width, rise, _, lean] = FAN_VARIETY;
        let length = self.length * 1.15 * 1.1 * length;
        let rise = (self.rise - FAN_RISE_JITTER - rise).clamp(0.05, 1.55);
        let lean = self.lean * lean;
        self.foot + length * rise.cos() + self.width * width * 0.5 + lean * length
    }
    /// The cards level `level` keeps, of level 0's: all of them, then every
    /// other one, then two of those (the first and the one nearest
    /// opposite), so each level is a subset of the one before.
    #[must_use]
    pub fn kept(&self, level: usize) -> Vec<usize> {
        let n = self.blades.max(2);
        match level {
            0 => (0..n).collect(),
            1 => (0..n).step_by(2).collect(),
            _ => match n.div_ceil(2) & !1 {
                0 => vec![0],
                k => vec![0, k],
            },
        }
    }

    /// The triangles of level `level`.
    #[must_use]
    pub fn triangles(&self, level: usize) -> u32 {
        self.kept(level).len() as u32 * self.segments[level.min(2)] * 2
    }
}

/// **How far a meadow fan's variants range** (ADR 0201 section 10): the
/// most each variant's length, width, rise (up or down, radians), droop
/// and lean are drawn from its recipe's, the first two, the fourth and the
/// fifth as factors.
pub const FAN_VARIETY: [f32; 5] = [1.2, 1.2, 0.14, 1.35, 1.0];

/// **How far each card's angle off the ground strays from its fan's**,
/// up or down, radians: 0.15 to generator version 7; 0.3 since (the
/// owner: the tufts "need to fan out a lot more"), so a clump's blades
/// leave its foot at angles of their own, some low and arching, some
/// steeper, rather than as one cone.
pub const FAN_RISE_JITTER: f32 = 0.3;

/// **A fan's three levels, nested** ([`Fan`]): level 0 every card in
/// `segments[0]` pieces, the coarser levels [`Fan::kept`]'s subsets in
/// fewer, each but the last carrying its morph onto the next as
/// [`nested_tuft`]'s do: a kept card's rows slide onto the coarser card's
/// chords, a dropped card sinks to its foot.
#[must_use]
pub fn nested_fan(p: &Fan, rng: &mut Rng) -> Vec<Mesh> {
    struct Card {
        out: V3,
        side: V3,
        length: f32,
        rise: f32,
        foot: V3,
    }
    let count = p.blades.max(2);
    let crossed = p.around < 4.0;
    let start = rng.range(0.0, std::f32::consts::TAU);
    let cards: Vec<Card> = (0..count)
        .map(|c| {
            let mut a = start + p.around * c as f32 / count as f32;
            a += rng.signed() * 0.15 * p.around / count as f32;
            if crossed && c % 2 == 1 {
                a += std::f32::consts::PI;
            }
            let out = [a.cos(), 0.0, a.sin()];
            let side = normalize(cross([0.0, 1.0, 0.0], out));
            let length = p.length * rng.range(0.85, 1.1);
            let rise = (p.rise + rng.signed() * FAN_RISE_JITTER).clamp(0.05, 1.55);
            let r = p.foot * rng.unit().sqrt();
            let b = rng.range(0.0, std::f32::consts::TAU);
            Card {
                out,
                side,
                length,
                rise,
                foot: [r * b.cos(), 0.0, r * b.sin()],
            }
        })
        .collect();
    // The plant's lean: a bearing drawn only for a fan that leans, so one
    // that does not draws its stream as before.
    let lean = if p.lean > 0.0 {
        let b = rng.range(0.0, std::f32::consts::TAU);
        [b.cos() * p.lean, 0.0, b.sin() * p.lean]
    } else {
        [0.0; 3]
    };
    // A card's two vertices at `t` along it, on its curve.
    let row = |k: &Card, t: f32| -> (V3, V3) {
        let reach = k.length * t;
        let centre = add(
            k.foot,
            add(
                scale(k.out, reach * k.rise.cos()),
                [0.0, reach * k.rise.sin() - p.droop * k.length * t * t, 0.0],
            ),
        );
        let centre = add(centre, scale(lean, centre[1].max(0.0)));
        let half = scale(k.side, p.width * 0.5 * (1.0 - p.taper * t));
        (sub(centre, half), add(centre, half))
    };
    (0..3)
        .map(|l| {
            let mut mesh = Mesh::default();
            let mut morph = crate::mesh::Morph::default();
            let next = (l + 1 < 3).then(|| p.kept(l + 1));
            let pieces = p.segments[l].max(1);
            for c in p.kept(l) {
                let k = &cards[c];
                let normal = normalize(add([0.0, 1.0, 0.0], scale(k.out, 0.35)));
                let kept = next.as_ref().is_some_and(|n| n.contains(&c));
                let coarse = p.segments.get(l + 1).copied().unwrap_or(1).max(1);
                let mut rows = Vec::new();
                for s in 0..=pieces {
                    let t = s as f32 / pieces as f32;
                    let (left, right) = row(k, t);
                    let (tl, tr) = if kept {
                        let piece = ((t * coarse as f32).floor() as u32).min(coarse - 1);
                        let (t0, t1) = (
                            piece as f32 / coarse as f32,
                            (piece + 1) as f32 / coarse as f32,
                        );
                        let f = (t - t0) / (t1 - t0);
                        let (l0, r0) = row(k, t0);
                        let (l1, r1) = row(k, t1);
                        (crate::mesh::lerp3(l0, l1, f), crate::mesh::lerp3(r0, r1, f))
                    } else {
                        (k.foot, k.foot)
                    };
                    let w = t * p.sway;
                    let lv = mesh.vertex(left, normal, p.cell.uv(0.0, t), w);
                    let rv = mesh.vertex(right, normal, p.cell.uv(1.0, t), w);
                    morph.push(tl, normal, p.cell.uv(0.0, t), w);
                    morph.push(tr, normal, p.cell.uv(1.0, t), w);
                    rows.push((lv, rv));
                }
                for w in rows.windows(2) {
                    mesh.quad(w[0].0, w[0].1, w[1].1, w[1].0);
                }
            }
            if next.is_some() {
                mesh.morph = Some(morph);
            }
            mesh
        })
        .collect()
}

/// **A shrub's levels with their morphs** (N10): `meshes` are
/// [`shrub`]'s levels at `counts` (stems on level 0 only), drawn from
/// clones of `rng`. Every level's cards are the first of level 0's, the
/// fewer the larger, so a level morphs onto the next by growing each card
/// the next keeps to its size there (to the vertex: the next level's own
/// corners) and shrinking the rest, and level 0's stems, to their feet.
#[must_use]
pub fn shrub_morphs(p: &Shrub, counts: &[u32], mut meshes: Vec<Mesh>, rng: &mut Rng) -> Vec<Mesh> {
    // The cards' feet, drawn as `shrub` draws them.
    let feet: Vec<V3> = {
        let mut rng = rng.clone();
        let _stems = rng.fork(1);
        (0..counts.iter().copied().max().unwrap_or(0))
            .map(|_| {
                let mut q = rng.in_ball();
                q[1] = q[1].abs();
                let _ = rng.in_ball();
                let _ = rng.in_ball();
                let _ = rng.range(0.8, 1.2);
                [
                    q[0] * p.radius * 0.7,
                    (q[1] * p.height * 0.75).max(-0.02),
                    q[2] * p.radius * 0.7,
                ]
            })
            .collect()
    };
    for l in 0..meshes.len().saturating_sub(1) {
        let stems = if l == 0 {
            meshes[0].positions.len() - 4 * counts[0] as usize
        } else {
            0
        };
        let (fine, coarse) = meshes.split_at_mut(l + 1);
        let (fine, coarse) = (&mut fine[l], &coarse[0]);
        let mut morph = crate::mesh::Morph::identity(fine);
        for v in 0..stems {
            morph.positions[v] = [0.0; 3];
        }
        for (card, &foot) in feet.iter().enumerate().take(counts[l] as usize) {
            for corner in 0..4 {
                let v = stems + card * 4 + corner;
                let target = if card < counts[l + 1] as usize {
                    coarse.positions[card * 4 + corner]
                } else {
                    foot
                };
                morph.positions[v] = target;
            }
        }
        fine.morph = Some(morph);
    }
    meshes
}

/// A card from its foot `at`, reaching `size` along `dir`, `size` wide
/// along `side`.
#[allow(clippy::too_many_arguments)]
fn card(
    mesh: &mut Mesh,
    at: V3,
    dir: V3,
    side: V3,
    size: f32,
    normal: V3,
    cell: FoliageCell,
    sway: f32,
) {
    let half = scale(side, size * 0.5);
    let tip = add(at, scale(dir, size));
    let corners = [sub(at, half), add(at, half), add(tip, half), sub(tip, half)];
    let uvs = [
        cell.uv(0.0, 0.0),
        cell.uv(1.0, 0.0),
        cell.uv(1.0, 1.0),
        cell.uv(0.0, 1.0),
    ];
    let base = mesh.positions.len() as u32;
    for (p, uv) in corners.iter().zip(uvs) {
        mesh.vertex(*p, normal, uv, sway);
    }
    mesh.quad(base, base + 1, base + 2, base + 3);
}

/// A thin straight tube of `sides` and `pieces`, for a stem. Its texture
/// coordinates sit in the twig cell's stem, so it shares the foliage map.
fn tube(mesh: &mut Mesh, from: V3, dir: V3, len: f32, radius: f32, sides: u32, pieces: u32) {
    let r = crate::mesh::perpendicular(dir);
    let mut rings = Vec::new();
    for k in 0..=pieces {
        let t = k as f32 / pieces as f32;
        let centre = add(from, scale(dir, len * t));
        let start = mesh.positions.len() as u32;
        for s in 0..sides {
            let a = s as f32 / sides as f32 * std::f32::consts::TAU;
            let n = rotate(r, dir, a);
            let p = add(centre, scale(n, radius * (1.0 - 0.6 * t)));
            mesh.vertex(p, n, FoliageCell::Twigs.uv(0.5, 0.05 + 0.1 * t), t * 0.5);
        }
        rings.push(start);
    }
    for w in rings.windows(2) {
        for s in 0..sides {
            let s1 = (s + 1) % sides;
            mesh.quad(w[0] + s, w[0] + s1, w[1] + s1, w[1] + s);
        }
    }
}
