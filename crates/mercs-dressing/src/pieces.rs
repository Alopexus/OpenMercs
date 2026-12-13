//! **The set pieces** (item 11, ADR 0201; the owner's answer, 2026-11-13:
//! "Rock outcrops and scree fans, Burnt stumps and fallen logs, Frosted ice
//! shards, Desert brush and bleached bones", and "Perhaps occasional
//! tumbleweeds for desert biomes as well"): the generators the library's
//! [`crate::props::Build`] calls for the pieces that no other generator
//! makes, a fallen log, a burnt stump, a ribcage and a tumbleweed.
//!
//! The wooden and bony pieces are **tubes** ([`Tube`]): rings along a path,
//! laid once at level 0's resolution. Each coarser level keeps every
//! [`STRIDE`]th ring and every other side or so of the finer, so it is a
//! subset of level 0's vertices, and each level but the last carries a
//! morph that slides its dropped vertices onto the coarser level's edges
//! and faces (between the kept rings and sides on either side), so the
//! change of level shows nothing; a tube a level leaves out (a stub, a
//! root) collapses onto its foot over the level before. Every piece is
//! rigid: sway 0 at every vertex.
//!
//! The stony pieces (the owner's second answer, 2026-11-13: "Bigger
//! outcrops, shard clusters") are **the rock generator's** ([`crate::rock`])
//! several to a piece: an outcrop's beds ([`beds`]) and a cluster's ice
//! shards ([`shards`]), each nested as a rock is (its icosphere's coarser
//! subdivision a subset of the finer), a shard a level leaves out
//! collapsing onto its foot over the level before.

use crate::maps::FoliageCell;
use crate::mesh::{
    Mesh, Morph, V3, add, cross, dot, length, lerp3, normalize, perpendicular, rotate, scale, sub,
};
use crate::props::LEVELS;
use crate::rng::Rng;
use crate::rock::{self, Shape};

/// The ring stride along a tube at each level, of level 0's rings: a
/// tube's ring count is `1 + 4k`, so every level keeps both ends.
pub const STRIDE: [usize; LEVELS] = [1, 2, 4];

/// **One tube of a piece**, laid at level 0's resolution.
#[derive(Debug, Clone, PartialEq)]
pub struct Tube {
    /// Its rings' centres, foot first: `1 + 4k` of them.
    pub centres: Vec<V3>,
    /// Each ring's radius, metres.
    pub radii: Vec<f32>,
    /// The sides round it at each level, each a multiple of the next.
    pub sides: [u32; LEVELS],
    /// How far each of level 0's sides stands out past the foot and past
    /// the end, along the tube, metres (a broken end's splinters): empty
    /// for a clean end, else one per side.
    pub splinters: [Vec<f32>; 2],
    /// Whether the foot and the end are closed.
    pub caps: [bool; 2],
    /// The first level it is left out of ([`LEVELS`] for none): the level
    /// before collapses it onto its foot.
    pub gone: usize,
    /// Metres of the map a tile covers.
    pub tile: f32,
}

/// One of level 0's vertices: position, normal, texture coordinates.
type Vertex = (V3, V3, [f32; 2]);

impl Tube {
    fn rings(&self) -> usize {
        self.centres.len()
    }

    /// Level 0's grid: per ring, `sides[0] + 1` vertices (the seam twice,
    /// for the map's wrap).
    fn grid(&self) -> Vec<Vec<Vertex>> {
        let n = self.rings();
        let s0 = self.sides[0] as usize;
        let tangents: Vec<V3> = (0..n)
            .map(|i| {
                let a = self.centres[i.saturating_sub(1)];
                let b = self.centres[(i + 1).min(n - 1)];
                normalize(sub(b, a))
            })
            .collect();
        // A frame carried along the path, so the sides do not twist.
        let mut normal = perpendicular(tangents[0]);
        let mean_radius = self.radii.iter().sum::<f32>() / n as f32;
        let around = (std::f32::consts::TAU * mean_radius / self.tile)
            .round()
            .max(1.0);
        let mut along = 0.0f32;
        let mut grid = Vec::with_capacity(n);
        for (i, &t) in tangents.iter().enumerate() {
            normal = normalize(sub(normal, scale(t, dot(normal, t))));
            let binormal = cross(t, normal);
            if i > 0 {
                along += length(sub(self.centres[i], self.centres[i - 1]));
            }
            let mut ring = Vec::with_capacity(s0 + 1);
            for j in 0..=s0 {
                let a = j as f32 / s0 as f32 * std::f32::consts::TAU;
                let d = add(scale(normal, a.cos()), scale(binormal, a.sin()));
                let mut p = add(self.centres[i], scale(d, self.radii[i]));
                let jagged = |end: usize| self.splinters[end].get(j % s0).copied().unwrap_or(0.0);
                if i == 0 {
                    p = sub(p, scale(t, jagged(0)));
                }
                if i + 1 == n {
                    p = add(p, scale(t, jagged(1)));
                }
                ring.push((p, d, [j as f32 / s0 as f32 * around, along / self.tile]));
            }
            grid.push(ring);
        }
        grid
    }
}

fn bilinear(
    grid: &[Vec<Vertex>],
    (i0, i1, t): (usize, usize, f32),
    (j0, j1, u): (usize, usize, f32),
) -> Vertex {
    let corner = |i: usize, j: usize| grid[i][j];
    let mix = |a: Vertex, b: Vertex, f: f32| -> Vertex {
        (
            lerp3(a.0, b.0, f),
            lerp3(a.1, b.1, f),
            [
                a.2[0] + (b.2[0] - a.2[0]) * f,
                a.2[1] + (b.2[1] - a.2[1]) * f,
            ],
        )
    };
    let low = mix(corner(i0, j0), corner(i0, j1), u);
    let high = mix(corner(i1, j0), corner(i1, j1), u);
    let (p, n, uv) = mix(low, high, t);
    (p, normalize(n), uv)
}

/// Where a level's index `k` (of level 0's) lies between the next level's
/// kept indices, every `step`th up to `last`.
fn between(k: usize, step: usize, last: usize) -> (usize, usize, f32) {
    let a = (k / step) * step;
    let b = (a + step).min(last);
    let f = if b > a {
        (k - a) as f32 / (b - a) as f32
    } else {
        0.0
    };
    (a, b, f)
}

/// **The tubes' three levels**, nested, each but the last with its morph
/// onto the next.
#[must_use]
pub fn tubes(tubes: &[Tube]) -> Vec<Mesh> {
    let grids: Vec<Vec<Vec<Vertex>>> = tubes.iter().map(Tube::grid).collect();
    (0..LEVELS)
        .map(|l| {
            let mut mesh = Mesh::default();
            let mut morph = Morph::default();
            for (tube, grid) in tubes.iter().zip(&grids) {
                if l >= tube.gone {
                    continue;
                }
                let n = tube.rings();
                let s0 = tube.sides[0] as usize;
                let rings: Vec<usize> = (0..n).step_by(STRIDE[l]).collect();
                let step = s0 / tube.sides[l] as usize;
                let sides: Vec<usize> = (0..=s0).step_by(step).collect();
                let target = |i: usize, j: usize| -> Vertex {
                    if l + 1 >= LEVELS {
                        return grid[i][j];
                    }
                    if l + 1 >= tube.gone {
                        let (_, n, uv) = grid[i][j];
                        return (tube.centres[0], n, uv);
                    }
                    let next = s0 / tube.sides[l + 1] as usize;
                    bilinear(grid, between(i, STRIDE[l + 1], n - 1), between(j, next, s0))
                };
                let push = |mesh: &mut Mesh, morph: &mut Morph, v: Vertex, m: Vertex| {
                    morph.push(m.0, m.1, m.2, 0.0);
                    mesh.vertex(v.0, v.1, v.2, 0.0)
                };
                let mut index = vec![vec![0u32; sides.len()]; rings.len()];
                for (a, &i) in rings.iter().enumerate() {
                    for (b, &j) in sides.iter().enumerate() {
                        index[a][b] = push(&mut mesh, &mut morph, grid[i][j], target(i, j));
                    }
                }
                for a in 0..rings.len() - 1 {
                    for b in 0..sides.len() - 1 {
                        mesh.quad(
                            index[a][b],
                            index[a][b + 1],
                            index[a + 1][b + 1],
                            index[a + 1][b],
                        );
                    }
                }
                // The caps: a fan round the ring's centre (moved as far as
                // its splinters on average), the foot's turned the other way.
                for (end, &capped) in tube.caps.iter().enumerate() {
                    if !capped {
                        continue;
                    }
                    let i = if end == 0 { 0 } else { n - 1 };
                    let t = normalize(if end == 0 {
                        sub(tube.centres[0], tube.centres[1])
                    } else {
                        sub(tube.centres[n - 1], tube.centres[n - 2])
                    });
                    let splinters = &tube.splinters[end];
                    let mean = if splinters.is_empty() {
                        0.0
                    } else {
                        splinters.iter().sum::<f32>() / splinters.len() as f32
                    };
                    let centre = add(tube.centres[i], scale(t, mean));
                    let middle = if l + 1 < LEVELS && l + 1 >= tube.gone {
                        tube.centres[0]
                    } else {
                        centre
                    };
                    let c = push(
                        &mut mesh,
                        &mut morph,
                        (centre, t, [0.5, 0.5]),
                        (middle, t, [0.5, 0.5]),
                    );
                    let mut ring = Vec::with_capacity(sides.len());
                    for &j in &sides {
                        let (p, _, _) = grid[i][j];
                        let (m, _, _) = target(i, j);
                        let a = j as f32 / s0 as f32 * std::f32::consts::TAU;
                        let uv = [0.5 + 0.4 * a.cos(), 0.5 + 0.4 * a.sin()];
                        ring.push(push(&mut mesh, &mut morph, (p, t, uv), (m, t, uv)));
                    }
                    for w in ring.windows(2) {
                        if end == 0 {
                            mesh.triangle(c, w[1], w[0]);
                        } else {
                            mesh.triangle(c, w[0], w[1]);
                        }
                    }
                }
            }
            if l + 1 < LEVELS {
                mesh.morph = Some(morph);
            }
            mesh
        })
        .collect()
}

/// Ring centres along a curve `at(s)` for `s` in `0..=1`, `1 + 4k` of them.
fn along(k: usize, at: impl Fn(f32) -> V3) -> Vec<V3> {
    let n = 1 + 4 * k;
    (0..n).map(|i| at(i as f32 / (n - 1) as f32)).collect()
}

/// A short tube from `from` along `dir`, `length` long, its radius
/// narrowing from `radius` to `tip`, its end capped and splintered, gone at
/// level 2: a stub, a root.
fn stub(
    from: V3,
    dir: V3,
    length: f32,
    (radius, tip): (f32, f32),
    tile: f32,
    rng: &mut Rng,
) -> Tube {
    let dir = normalize(dir);
    let sag = rng.range(-0.15, 0.15);
    let bend = perpendicular(dir);
    let centres = along(1, |s| {
        add(
            add(from, scale(dir, length * s)),
            scale(bend, sag * length * s * s),
        )
    });
    let radii = (0..centres.len())
        .map(|i| radius + (tip - radius) * i as f32 / (centres.len() - 1) as f32)
        .collect();
    Tube {
        centres,
        radii,
        sides: [4, 4, 4],
        splinters: [
            Vec::new(),
            (0..4).map(|_| rng.range(0.0, 0.6) * radius).collect(),
        ],
        caps: [false, true],
        gone: 2,
        tile,
    }
}

/// **A fallen log**: a trunk lying on the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Log {
    /// Its length and its radius at the foot, metres (ranges).
    pub length: [f32; 2],
    pub radius: [f32; 2],
    /// Branch stubs along it.
    pub stubs: u32,
}

/// A fallen log's three levels: a tapering trunk along `x` (its root end
/// at `-x`, flared and torn; its top snapped), lying sunk a fifth of its
/// radius, wandering a little; stubs of branches standing off it, gone at
/// level 2.
#[must_use]
pub fn log(p: &Log, rng: &mut Rng) -> Vec<Mesh> {
    let length = rng.range(p.length[0], p.length[1]);
    let radius = rng.range(p.radius[0], p.radius[1]);
    let wander = rng.range(-0.04, 0.04) * length;
    let phase = rng.range(0.0, std::f32::consts::PI);
    let width = |s: f32| {
        let flare = if s < 0.05 {
            1.35
        } else if s < 0.12 {
            1.1
        } else {
            1.0
        };
        radius * (1.0 - 0.35 * s) * flare
    };
    let centre = |s: f32| -> V3 {
        [
            length * (s - 0.5),
            0.8 * width(s),
            wander * (std::f32::consts::PI * s + phase).sin(),
        ]
    };
    let centres = along(3, centre);
    let radii = (0..centres.len())
        .map(|i| width(i as f32 / (centres.len() - 1) as f32))
        .collect();
    let tile = 1.2;
    let mut pieces = vec![Tube {
        centres,
        radii,
        sides: [8, 4, 4],
        splinters: [
            (0..8).map(|_| rng.range(0.0, 0.35) * radius).collect(),
            (0..8).map(|_| rng.range(0.0, 1.2) * radius).collect(),
        ],
        caps: [true, true],
        gone: LEVELS,
        tile,
    }];
    for _ in 0..p.stubs {
        let s = rng.range(0.3, 0.85);
        let around = rng.range(-1.2, 1.2);
        let dir = [0.5, around.cos(), around.sin()];
        let r = width(s);
        let from = add(centre(s), scale(normalize(dir), r * 0.4));
        pieces.push(stub(
            from,
            dir,
            rng.range(0.4, 1.0),
            (r * 0.28, r * 0.15),
            tile,
            rng,
        ));
    }
    tubes(&pieces)
}

/// **A burnt stump**: a trunk broken off a metre or two up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stump {
    /// Its height and its radius, metres (ranges).
    pub height: [f32; 2],
    pub radius: [f32; 2],
    /// Roots running off its foot into the ground.
    pub roots: u32,
}

/// A burnt stump's three levels: a trunk from under the ground to its
/// splintered top (capped), flared at its foot, leaning a little; roots
/// running out and down into the ground, gone at level 2.
#[must_use]
pub fn stump(p: &Stump, rng: &mut Rng) -> Vec<Mesh> {
    let height = rng.range(p.height[0], p.height[1]);
    let radius = rng.range(p.radius[0], p.radius[1]);
    let lean = [rng.range(-0.06, 0.06), rng.range(-0.06, 0.06)];
    let foot = -0.15;
    let centre = |s: f32| -> V3 {
        let y = foot + (height - foot) * s;
        [lean[0] * y, y, lean[1] * y]
    };
    let width = |y: f32| radius * (1.0 + 0.6 * (-(y.max(0.0)) / 0.35).exp());
    let centres = along(2, centre);
    let radii = centres.iter().map(|c| width(c[1])).collect();
    let tile = 1.2;
    let mut pieces = vec![Tube {
        centres,
        radii,
        sides: [8, 4, 4],
        splinters: [
            Vec::new(),
            (0..8)
                .map(|_| rng.range(0.0, 1.0) * rng.range(0.0, 1.0) * height * 0.35)
                .collect(),
        ],
        caps: [false, true],
        gone: LEVELS,
        tile,
    }];
    let turn = rng.range(0.0, std::f32::consts::TAU);
    for k in 0..p.roots {
        let a = turn + k as f32 / p.roots as f32 * std::f32::consts::TAU + rng.range(-0.4, 0.4);
        let out = [a.cos(), 0.0, a.sin()];
        let from = add([0.0, 0.25, 0.0], scale(out, radius * 0.6));
        let dir = add(out, [0.0, -0.55, 0.0]);
        pieces.push(stub(
            from,
            dir,
            rng.range(0.7, 1.1),
            (radius * 0.4, radius * 0.12),
            tile,
            rng,
        ));
    }
    tubes(&pieces)
}

/// **Bleached bones**: a great beast's ribcage lying on its back, half sunk.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bones {
    /// The spine's length and the ribs' radius of curve, metres (ranges).
    pub length: [f32; 2],
    pub ribs: [f32; 2],
    /// Rib pairs.
    pub pairs: u32,
}

/// A ribcage's three levels: a spine along `x`, half sunk, its ribs rising
/// from it in pairs and curving in over it, some broken short and some
/// gone; a skull lying at its head (`+x`). **Every level keeps every rib**
/// (round twenty-four, the owner: "several of the ribs don't appear at all
/// until the player gets close"; generator version 6 kept two pairs at
/// level 2 and collapsed the rest onto their feet over level 1): a rib is
/// nine rings, so level 2's three still bend over the spine.
#[must_use]
pub fn bones(p: &Bones, rng: &mut Rng) -> Vec<Mesh> {
    let length = rng.range(p.length[0], p.length[1]);
    let curve = rng.range(p.ribs[0], p.ribs[1]);
    let spine = 0.1 * curve;
    let tile = 0.8;
    let arch = rng.range(0.0, 0.12) * curve;
    let centre = |s: f32| -> V3 {
        [
            length * (s - 0.5),
            0.35 * spine + arch * (std::f32::consts::PI * s).sin(),
            0.0,
        ]
    };
    let centres = along(2, centre);
    let radii = (0..centres.len())
        .map(|i| {
            let s = i as f32 / (centres.len() - 1) as f32;
            spine * (0.45 + 0.55 * (std::f32::consts::PI * s).sin().max(0.35))
        })
        .collect();
    let mut pieces = vec![Tube {
        centres,
        radii,
        sides: [6, 3, 3],
        splinters: [Vec::new(), Vec::new()],
        caps: [true, true],
        gone: LEVELS,
        tile,
    }];
    // The ribs: arcs of a circle above the spine, from the spine (20
    // degrees off straight down) to between 100 and 150 degrees, so each
    // curves out and up and back in over it.
    let rib = curve * 0.075;
    for k in 0..p.pairs {
        let s = 0.2 + 0.6 * (k as f32 + 0.5) / p.pairs as f32;
        let station = centre(s);
        let size = curve * (0.6 + 0.4 * (std::f32::consts::PI * s).sin());
        for side in [-1.0f32, 1.0] {
            if rng.unit() < 0.12 {
                continue;
            }
            let end = rng.range(1.75, 2.6);
            let start = 0.35f32;
            let lift = station[1] - 0.15 * spine + size * start.cos();
            let sweep = rng.range(0.1, 0.25) * curve;
            let centres = along(2, |u| {
                let a = start + (end - start) * u;
                [
                    station[0] - sweep * u,
                    lift - size * a.cos(),
                    side * size * (a.sin() - start.sin()),
                ]
            });
            let radii = (0..centres.len())
                .map(|i| rib * (1.0 - 0.4 * i as f32 / (centres.len() - 1) as f32))
                .collect();
            pieces.push(Tube {
                centres,
                radii,
                sides: [4, 4, 4],
                splinters: [Vec::new(), Vec::new()],
                caps: [false, true],
                gone: LEVELS,
                tile,
            });
        }
    }
    // The skull: a long lump lying past the spine's head.
    let head = add(centre(1.0), [0.55 * curve * 0.5, 0.0, 0.0]);
    let skull = 0.55 * curve;
    let centres = along(1, |s| add(head, [skull * (s - 0.3), 0.05 * skull, 0.0]));
    let radii = [0.12, 0.3, 0.32, 0.24, 0.1]
        .iter()
        .map(|r| r * skull)
        .collect();
    pieces.push(Tube {
        centres,
        radii,
        sides: [6, 3, 3],
        splinters: [Vec::new(), Vec::new()],
        caps: [true, true],
        gone: LEVELS,
        tile,
    });
    tubes(&pieces)
}

/// **A tumbleweed**: a ball of twig cards, `radius` metres (a range).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tumbleweed {
    pub radius: [f32; 2],
}

/// A tumbleweed's three levels: twelve cards of the twig cell, each a twig
/// whose stem is at a centre one radius up (sunk a tenth) and whose branches
/// reach out a radius along its own way, the ways spread evenly over the
/// sphere and each card turned about its way at random, so the twigs
/// radiate into a ball that reads from any side and as it rolls (the
/// lane's first stills, 2026-11-13: six cards through the centre read as a
/// flat sprig). Level 1 keeps every other card, level 2 every fourth, a
/// dropped card collapsing onto the centre.
#[must_use]
pub fn tumbleweed(p: &Tumbleweed, rng: &mut Rng) -> Vec<Mesh> {
    const CARDS: usize = 12;
    let radius = rng.range(p.radius[0], p.radius[1]);
    let middle = [0.0, radius * 0.9, 0.0];
    // The ways out (a Fibonacci sphere, jittered), and each card's across.
    let mut planes: Vec<(V3, V3)> = Vec::new();
    for k in 0..CARDS {
        let y = 1.0 - 2.0 * (k as f32 + 0.5) / CARDS as f32;
        let ring = (1.0 - y * y).max(0.0).sqrt();
        let a = k as f32 * 2.399_963 + rng.range(-0.25, 0.25);
        let way = [ring * a.cos(), y, ring * a.sin()];
        let first = perpendicular(way);
        let second = cross(way, first);
        let turn = rng.range(0.0, std::f32::consts::TAU);
        let across = add(scale(first, turn.cos()), scale(second, turn.sin()));
        planes.push((across, way));
    }
    let kept: [&[usize]; LEVELS] = [
        &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        &[0, 2, 4, 6, 8, 10],
        &[0, 4, 8],
    ];
    let cell = FoliageCell::Twigs;
    (0..LEVELS)
        .map(|l| {
            let mut mesh = Mesh::default();
            let mut morph = Morph::default();
            for &k in kept[l] {
                let (u, v) = planes[k];
                let normal = cross(u, v);
                let stays = l + 1 >= LEVELS || kept[l + 1].contains(&k);
                let base = mesh.positions.len() as u32;
                for (s, t) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                    let p = add(
                        middle,
                        add(
                            scale(u, (s * 2.0 - 1.0) * 0.55 * radius),
                            scale(v, t * 1.05 * radius),
                        ),
                    );
                    let uv = cell.uv(s, t);
                    mesh.vertex(p, normal, uv, 0.0);
                    morph.push(if stays { p } else { middle }, normal, uv, 0.0);
                }
                mesh.quad(base, base + 1, base + 2, base + 3);
            }
            if l + 1 < LEVELS {
                mesh.morph = Some(morph);
            }
            mesh
        })
        .collect()
}

/// `mesh`, its morph's targets with it, its points taken by `at` and its
/// normals by `turn`.
fn moved(mesh: &mut Mesh, at: impl Fn(V3) -> V3, turn: impl Fn(V3) -> V3) {
    for p in &mut mesh.positions {
        *p = at(*p);
    }
    for n in &mut mesh.normals {
        *n = turn(*n);
    }
    if let Some(m) = &mut mesh.morph {
        for p in &mut m.positions {
            *p = at(*p);
        }
        for n in &mut m.normals {
            *n = turn(*n);
        }
    }
}

/// **A bedded outcrop** (the owner, 2026-11-13: "outcrops 6 to 15 m across
/// with real ledges and a scarp", in place of a boulder about 3 m across):
/// beds of the rock generator, each a rounded box ([`Shape::boxy`]) laid on
/// the one below and standing back from its `+x` edge, the stack tilted
/// about `z` (its `+x` side up) and sunk till that side's foot is in the
/// ground: a dipping outcrop whose stepped scarp faces `+x`, the lower beds'
/// tops its ledges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beds {
    /// Its length along the scarp (`z`), metres (a range).
    pub length: [f32; 2],
    /// Its breadth down the dip (`x`), a share of its length (a range).
    pub breadth: [f32; 2],
    /// Its beds, fewest and most: at most four, each a rock's 320
    /// triangles at level 0.
    pub beds: [u32; 2],
    /// A bed's thickness, a share of its half-length (a range), so a small
    /// outcrop's beds are thinner.
    pub thick: [f32; 2],
    /// How far a bed stands back from the one below at the scarp, a share
    /// of its half-breadth (a range): the ledge it leaves. Its `-x` end
    /// draws in by a quarter to a half of the most.
    pub ledge: [f32; 2],
    /// The dip, radians (a range).
    pub tilt: [f32; 2],
}

/// An outcrop's three levels: each bed a rock of subdivision 2, 1 and 0
/// (320, 80 and 20 triangles), morphing onto the next as a rock does.
#[must_use]
pub fn beds(p: &Beds, rng: &mut Rng) -> Vec<Mesh> {
    let half_z = rng.range(p.length[0], p.length[1]) * 0.5;
    let half_x = half_z * rng.range(p.breadth[0], p.breadth[1]);
    let count = p.beds[0] + rng.below(p.beds[1] - p.beds[0] + 1);
    let (sin, cos) = rng.range(p.tilt[0], p.tilt[1]).sin_cos();
    // Each bed's shape, seed and foot, bottom first: a bed of thickness `t`
    // stands from -0.15 t to 0.85 t over its foot (the rock generator's
    // flat foot at 0.15 of its height, sunk as far), and the next lies on it.
    let mut stack: Vec<(Shape, u64, V3)> = Vec::new();
    let (mut foot, mut front, mut back) = (0.0f32, half_x, -half_x);
    for i in 0..count {
        let thick = half_z * rng.range(p.thick[0], p.thick[1]);
        if i > 0 {
            front -= half_x * rng.range(p.ledge[0], p.ledge[1]);
            back += half_x * rng.range(0.25, 0.5) * p.ledge[1];
        }
        let shape = Shape {
            size: [
                (front - back) * 0.5,
                thick / 1.7,
                half_z * (1.0 - 0.1 * i as f32) * rng.range(0.9, 1.0),
            ],
            bumps: 0.08,
            frequency: rng.range(1.4, 2.2),
            sharp: 0.55,
            strata: 0.0,
            flat: 0.15,
            sunk: thick * 0.15,
            tile: 1.5,
            facets: 0,
            boxy: 3.0,
        };
        let at = [(front + back) * 0.5, foot, rng.range(-0.08, 0.08) * half_z];
        stack.push((shape, rng.next_u64(), at));
        foot += thick * 0.85;
    }
    // Turned about z, its +x side up, and lowered by as far as the bottom
    // bed's +x foot rose (its bumps' reach included).
    let drop = half_x * 1.08 * sin;
    let turn = move |v: V3| [v[0] * cos - v[1] * sin, v[0] * sin + v[1] * cos, v[2]];
    (0..LEVELS)
        .map(|l| {
            let level = (LEVELS - 1 - l) as u32;
            let mut mesh = Mesh::default();
            for (shape, seed, at) in &stack {
                let mut bed = rock::rock(shape, *seed, level);
                if l + 1 < LEVELS {
                    bed.morph = Some(rock::rock_morph(shape, *seed, level));
                }
                moved(&mut bed, |v| sub(turn(add(v, *at)), [0.0, drop, 0.0]), turn);
                mesh.append(&bed);
            }
            mesh
        })
        .collect()
}

/// **A cluster of ice shards** (the owner, 2026-11-13: "ice shards in
/// leaning clusters", in place of a single blade): three to six tall
/// faceted blades of the rock generator from one root, each leaning out
/// from the cluster's axis and all of them toward its `+x`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shards {
    /// The shards, fewest and most (at most six).
    pub count: [u32; 2],
    /// The tallest's height, metres (a range); the others 0.4 to 0.85 of
    /// it.
    pub height: [f32; 2],
    /// A shard's half-width, a share of its height (a range).
    pub width: [f32; 2],
    /// How far each but the tallest leans out from the cluster's axis,
    /// radians (a range).
    pub splay: [f32; 2],
    /// How far the whole cluster leans toward its `+x`, radians (a range).
    pub lean: [f32; 2],
    /// The farthest a shard's foot stands from the root, metres.
    pub spread: f32,
}

/// A cluster's three levels. The two tallest shards are rocks of
/// subdivision 2, 1 and 0, the others of 1, 0 and 0 (so six keep within a
/// piece's 1,280, 320 and 80 triangles); level 2 keeps the four tallest, the
/// others collapsing onto their feet over level 1.
#[must_use]
pub fn shards(p: &Shards, rng: &mut Rng) -> Vec<Mesh> {
    let count = p.count[0] + rng.below(p.count[1] - p.count[0] + 1);
    let tallest = rng.range(p.height[0], p.height[1]);
    let (lean_sin, lean_cos) = rng.range(p.lean[0], p.lean[1]).sin_cos();
    let first = rng.range(0.0, std::f32::consts::TAU);
    // Each shard: its shape, seed, the way it stands and its foot.
    let mut blades: Vec<(Shape, u64, V3, V3)> = (0..count)
        .map(|i| {
            let h = if i == 0 {
                tallest
            } else {
                tallest * rng.range(0.4, 0.85)
            };
            let w = h * rng.range(p.width[0], p.width[1]);
            let shape = Shape {
                size: [w, h / 1.7, w * rng.range(0.55, 0.9)],
                bumps: 0.1,
                frequency: rng.range(1.2, 2.0),
                sharp: 0.9,
                strata: 0.0,
                flat: 0.15,
                sunk: w * 0.05,
                tile: 1.5,
                facets: 13,
                boxy: 0.0,
            };
            let around =
                first + i as f32 * std::f32::consts::TAU / count as f32 + rng.range(-0.35, 0.35);
            let (splay, out) = if i == 0 {
                (rng.range(0.0, 0.1), rng.range(0.0, 0.25))
            } else {
                (rng.range(p.splay[0], p.splay[1]), rng.range(0.35, 1.0))
            };
            let (s, c) = splay.sin_cos();
            let way = [s * around.cos(), c, s * around.sin()];
            // The cluster's lean: turned about z, toward +x.
            let way = [
                way[0] * lean_cos + way[1] * lean_sin,
                way[1] * lean_cos - way[0] * lean_sin,
                way[2],
            ];
            let foot = [
                out * p.spread * around.cos(),
                0.0,
                out * p.spread * around.sin(),
            ];
            (shape, rng.next_u64(), way, foot)
        })
        .collect();
    // Tallest first, so the levels keep the most of the cluster.
    blades.sort_by(|a, b| b.0.size[1].total_cmp(&a.0.size[1]));
    // Each stood along its way (turned about the axis square to it and up)
    // at its foot, the foot's high side sunk into the ground.
    let places: Vec<(V3, f32, V3)> = blades
        .iter()
        .map(|(shape, _, way, foot)| {
            let angle = way[1].clamp(-1.0, 1.0).acos();
            let drop = shape.size[0].max(shape.size[2]) * 1.1 * angle.sin();
            (
                normalize_or_up(cross([0.0, 1.0, 0.0], *way)),
                angle,
                sub(*foot, [0.0, drop, 0.0]),
            )
        })
        .collect();
    let stand = |k: usize, v: V3| {
        let (axis, angle, _) = places[k];
        if angle > 1e-5 {
            rotate(v, axis, angle)
        } else {
            v
        }
    };
    // A shard a level leaves out collapses onto the tallest's foot, inside
    // the coarser level.
    let root = places[0].2;
    let finest = |k: usize| if k < 2 { 2u32 } else { 1 };
    let kept = |k: usize, l: usize| l + 1 < LEVELS || k < 4;
    (0..LEVELS)
        .map(|l| {
            let mut mesh = Mesh::default();
            for (k, (shape, seed, _, _)) in blades.iter().enumerate() {
                if !kept(k, l) {
                    continue;
                }
                let level = finest(k).saturating_sub(l as u32);
                let mut blade = rock::rock(shape, *seed, level);
                let gone_next = l + 1 < LEVELS && !kept(k, l + 1);
                if l + 1 < LEVELS {
                    blade.morph = Some(
                        if !gone_next && level > 0 && finest(k).saturating_sub(l as u32 + 1) < level
                        {
                            rock::rock_morph(shape, *seed, level)
                        } else {
                            Morph::identity(&blade)
                        },
                    );
                }
                let at = places[k].2;
                moved(&mut blade, |v| add(stand(k, v), at), |n| stand(k, n));
                if let (true, Some(m)) = (gone_next, &mut blade.morph) {
                    m.positions.fill(root);
                }
                mesh.append(&blade);
            }
            mesh
        })
        .collect()
}

/// `v` made unit, or straight up where it has no length.
fn normalize_or_up(v: V3) -> V3 {
    crate::mesh::normalize_or(v, [0.0, 1.0, 0.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rng() -> Rng {
        Rng::new(7)
    }

    /// The rock biome's outcrop, four beds.
    const OUTCROP: Beds = Beds {
        length: [6.0, 15.0],
        breadth: [0.55, 0.8],
        beds: [4, 4],
        thick: [0.18, 0.3],
        ledge: [0.12, 0.25],
        tilt: [0.2, 0.42],
    };

    /// The ice's cluster, six shards.
    const SIX: Shards = Shards {
        count: [6, 6],
        height: [3.8, 6.5],
        width: [0.09, 0.14],
        splay: [0.12, 0.4],
        lean: [0.15, 0.35],
        spread: 1.0,
    };

    /// **An outcrop's scarp steps up in ledges** and its stack dips away
    /// from it: over many seeds, the highest ground at the scarp's end
    /// (`+x`) stands well above the far end's, the outcrop is 6 to 15 m
    /// along its scarp (bumps aside), and each bed's front (its farthest
    /// `+x`, its 960 vertices in the level's order) stands at least 0.2 m
    /// behind the one below's, the lower bed's top a ledge.
    #[test]
    fn an_outcrop_is_long_dips_and_steps_up_its_scarp() {
        let mut stepped = 0;
        for seed in 0..24 {
            let level = &beds(&OUTCROP, &mut Rng::new(seed))[0];
            assert_eq!(level.triangles(), 1280, "four beds of 320");
            let (lo, hi) = level.bounds().unwrap();
            assert!(
                hi[2] - lo[2] >= 5.5,
                "seed {seed}: {:.1} m long",
                hi[2] - lo[2]
            );
            assert!(
                hi[2] - lo[2] <= 17.0,
                "seed {seed}: {:.1} m long",
                hi[2] - lo[2]
            );
            // The dip: the far end sinks below the ground while the scarp's
            // end stands on it, and the crest stands well up.
            let width = hi[0] - lo[0];
            let scarp_foot = level
                .positions
                .iter()
                .filter(|p| p[0] > hi[0] - width * 0.1)
                .map(|p| p[1])
                .fold(f32::MAX, f32::min);
            assert!(
                lo[1] < scarp_foot - 0.4,
                "seed {seed}: no dip, {:.2} against {scarp_foot:.2}",
                lo[1]
            );
            assert!(
                scarp_foot > -1.0,
                "seed {seed}: the scarp's foot at {scarp_foot:.2} m"
            );
            // A crest about a third of its length up at most, never a
            // pebble: the 6 m outcrops' about 1.3 m, the 15 m ones' 4 to 6.
            let long = hi[2] - lo[2];
            println!(
                "seed {seed}: {long:.1} m long, crest {:.2} m, deepest {:.2} m",
                hi[1], lo[1]
            );
            assert!(
                hi[1] > 0.15 * long,
                "seed {seed}: the crest stands {:.2} m",
                hi[1]
            );
            let fronts: Vec<f32> = level
                .positions
                .chunks(960)
                .map(|bed| bed.iter().map(|p| p[0]).fold(f32::MIN, f32::max))
                .collect();
            assert_eq!(fronts.len(), 4);
            if fronts.windows(2).all(|w| w[1] < w[0] - 0.2) {
                stepped += 1;
            }
        }
        assert!(
            stepped >= 20,
            "{stepped} of 24 outcrops step up their scarps"
        );
    }

    /// **A cluster's shards lean**: the cluster leans toward `+x` (the same
    /// seed's cluster with no lean has its upper half's points farther
    /// `-x`), it is wider than one shard, and it keeps within a piece's
    /// budget at every level with six shards.
    #[test]
    fn a_cluster_of_shards_leans_together() {
        for seed in 0..24 {
            let levels = shards(&SIX, &mut Rng::new(seed));
            let counts: Vec<usize> = levels.iter().map(Mesh::triangles).collect();
            assert_eq!(counts, [960, 240, 80], "seed {seed}");
            let (lo, hi) = levels[0].bounds().unwrap();
            assert!(
                hi[1] >= 2.8 && hi[1] <= 7.0,
                "seed {seed}: {:.2} m tall",
                hi[1]
            );
            // Leaning toward +x: the upper half's mean x against the same
            // seed's cluster standing straight.
            let upper = |mesh: &Mesh| {
                let (_, top) = mesh.bounds().unwrap();
                let high: Vec<f32> = mesh
                    .positions
                    .iter()
                    .filter(|p| p[1] > top[1] * 0.5)
                    .map(|p| p[0])
                    .collect();
                high.iter().sum::<f32>() / high.len() as f32
            };
            let straight = shards(
                &Shards {
                    lean: [0.0, 0.0],
                    ..SIX
                },
                &mut Rng::new(seed),
            );
            let (leaning, standing) = (upper(&levels[0]), upper(&straight[0]));
            assert!(
                leaning > standing + 0.2,
                "seed {seed}: the upper half at x {leaning:.2} leaning, {standing:.2} straight"
            );
            // Spread: the cluster is wider than one shard.
            assert!(
                hi[2] - lo[2] > 1.5,
                "seed {seed}: {:.2} m across",
                hi[2] - lo[2]
            );
        }
    }

    /// Every level a subset of the finer one's vertices, its morph's
    /// targets each on the next level's surface (here: within its box),
    /// and the counts coarsening.
    #[test]
    fn the_pieces_coarsen_and_morph_onto_the_next_level() {
        let sets = [
            log(
                &Log {
                    length: [5.0, 8.0],
                    radius: [0.25, 0.4],
                    stubs: 3,
                },
                &mut rng(),
            ),
            stump(
                &Stump {
                    height: [0.8, 2.0],
                    radius: [0.3, 0.5],
                    roots: 3,
                },
                &mut rng(),
            ),
            bones(
                &Bones {
                    length: [4.0, 6.0],
                    ribs: [1.2, 1.8],
                    pairs: 6,
                },
                &mut rng(),
            ),
            tumbleweed(&Tumbleweed { radius: [0.4, 0.6] }, &mut rng()),
            beds(&OUTCROP, &mut rng()),
            shards(&SIX, &mut rng()),
        ];
        for levels in &sets {
            assert_eq!(levels.len(), LEVELS);
            for l in 0..LEVELS {
                levels[l].check().unwrap();
                assert!(levels[l].sway.iter().all(|&s| s == 0.0));
                assert_eq!(levels[l].morph.is_some(), l + 1 < LEVELS);
                if l > 0 {
                    assert!(levels[l].triangles() < levels[l - 1].triangles());
                    // Every vertex of the coarser level is one of the finer's.
                    for p in &levels[l].positions {
                        assert!(levels[l - 1].positions.contains(p));
                    }
                    let (lo, hi) = levels[l].bounds().unwrap();
                    for p in &levels[l - 1].morph.as_ref().unwrap().positions {
                        for k in 0..3 {
                            assert!(p[k] >= lo[k] - 1e-4 && p[k] <= hi[k] + 1e-4);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_tube_without_splinters_lays_its_rings_round_its_path() {
        let t = Tube {
            centres: along(1, |s| [s * 4.0, 1.0, 0.0]),
            radii: vec![0.5; 5],
            sides: [8, 4, 4],
            splinters: [Vec::new(), Vec::new()],
            caps: [false, false],
            gone: LEVELS,
            tile: 1.0,
        };
        let levels = tubes(&[t]);
        assert_eq!(levels[0].triangles(), 4 * 8 * 2);
        assert_eq!(levels[1].triangles(), 2 * 4 * 2);
        assert_eq!(levels[2].triangles(), 4 * 2);
        for p in &levels[0].positions {
            let r = ((p[1] - 1.0).powi(2) + p[2].powi(2)).sqrt();
            assert!((r - 0.5).abs() < 1e-5);
        }
    }
}
