//! **The desert city's succulents** (ADR 0180 as amended, round thirteen;
//! the owner, 2026-11-09: "perhaps even some succulent type plants in the
//! planters as well?"): a rosette of thick, tapered, keeled leaves (an agave
//! or an aloe) and a ribbed barrel cactus, built of solid closed triangles on
//! one opaque map ([`crate::maps::succulent`], the package's rock slot), so
//! they hold up from a cockpit across a street as cards would not.
//!
//! A leaf is a folded strip: its upper face flat between the margins (shaded
//! as a channel), its lower face folded over a keel, closed at its foot and
//! drawn to a point at its tip. A barrel is a ring of ribs, a crest and a
//! groove each, rounded over a dimpled crown and sunk a few centimetres into
//! the soil at its foot (its only open edge).
//!
//! **Each coarser level is a subset of the finer one**: a rosette keeps
//! fewer of its leaves and fewer rings along each (the last level a leaf's
//! foot and tip alone), a barrel fewer rings and every other side (its
//! grooves first). In a nested form every level but the last carries morph
//! targets onto the next: a kept vertex onto the coarser surface, a dropped
//! leaf onto its foot.

use std::collections::HashMap;

use crate::mesh::{Mesh, Morph, V3, add, cross, dot, lerp3, normalize, scale, sub};
use crate::props::LEVELS;
use crate::rng::Rng;

/// **The map's four columns** ([`crate::maps::succulent`]), each a quarter
/// of its width: a blue-grey agave leaf, a sage aloe leaf with red tips, a
/// golden barrel (green ribs, yellow spines along the crests, a woolly
/// crown) and a red-spined barrel (blue-green, red spines).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skin {
    Agave,
    Aloe,
    Golden,
    Red,
}

impl Skin {
    pub const ALL: [Skin; 4] = [Skin::Agave, Skin::Aloe, Skin::Golden, Skin::Red];

    /// The column's span of `u` a prop samples, kept clear of the
    /// neighbouring columns so the mip chain bleeds little.
    #[must_use]
    pub fn span(self) -> [f32; 2] {
        let k = self as usize as f32;
        [(k + 0.08) / 4.0, (k + 0.92) / 4.0]
    }
}

/// **A rosette's recipe**: its leaves' count (a range), its spread's radius
/// (metres, a range), the outer leaves' rise over the soil and how far their
/// tips bend down (radians, ranges; a negative bend curls them up), a leaf's
/// half-width at its foot over its length, its thickness over that
/// half-width, the tips' sway weight and the map's column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rosette {
    pub leaves: [u32; 2],
    pub spread: [f32; 2],
    pub rise: [f32; 2],
    pub bend: [f32; 2],
    pub width: f32,
    pub thick: f32,
    pub sway: f32,
    pub skin: Skin,
}

/// **A barrel's recipe**: its ribs (a range, even counts), its radius
/// (metres) and its height over that radius (ranges), how deep a groove
/// cuts (a share of the radius) and the map's column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Barrel {
    pub ribs: [u32; 2],
    pub radius: [f32; 2],
    pub aspect: [f32; 2],
    pub depth: f32,
    pub skin: Skin,
}

/// The golden angle, radians: each leaf's azimuth from the last.
const GOLDEN_ANGLE: f32 = 2.399_963;

/// Steps the spine is walked in: a multiple of every ring count (3 to 6).
const STEPS: usize = 240;

/// One ring across a leaf: its left margin, keel and right margin; the upper
/// face's normals at the two margins; the lower face's at its margins and
/// keel; its place along the leaf (0 at the foot) and its sway.
#[derive(Debug, Clone, Copy)]
struct Ring {
    at: [V3; 3],
    up: [V3; 2],
    down: [V3; 3],
    s: f32,
    sway: f32,
}

/// One leaf: its foot (where a dropped leaf collapses to), its rings from
/// the foot, its tip and the normal there, and the way its foot faces back.
#[derive(Debug, Clone)]
struct Leaf {
    foot: V3,
    rings: Vec<Ring>,
    tip: V3,
    tip_up: V3,
    tip_sway: f32,
    back: V3,
}

/// Where each slot of a leaf's cross-section draws its attributes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    UpperLeft,
    UpperRight,
    LowerLeft,
    Keel,
    LowerRight,
}

impl Leaf {
    /// A slot's position, normal, `u` and sway at ring `i` (the tip at
    /// `rings.len()`).
    fn attr(&self, i: usize, slot: Slot, span: [f32; 2]) -> (V3, V3, [f32; 2], f32) {
        let mid = 0.5 * (span[0] + span[1]);
        if i == self.rings.len() {
            let n = match slot {
                Slot::UpperLeft | Slot::UpperRight => self.tip_up,
                _ => scale(self.tip_up, -1.0),
            };
            return (self.tip, n, [mid, 1.0], self.tip_sway);
        }
        let r = &self.rings[i];
        let (p, n, u) = match slot {
            Slot::UpperLeft => (r.at[0], r.up[0], span[0]),
            Slot::UpperRight => (r.at[2], r.up[1], span[1]),
            Slot::LowerLeft => (r.at[0], r.down[0], span[0]),
            Slot::Keel => (r.at[1], r.down[1], mid),
            Slot::LowerRight => (r.at[2], r.down[2], span[1]),
        };
        (p, n, [u, r.s], r.sway)
    }

    fn s(&self, i: usize) -> f32 {
        self.rings.get(i).map_or(1.0, |r| r.s)
    }
}

/// A triangle wound so its face looks along `out`.
fn face(mesh: &mut Mesh, a: u32, b: u32, c: u32, out: V3) {
    let [pa, pb, pc] = [a, b, c].map(|k| mesh.positions[k as usize]);
    if dot(cross(sub(pb, pa), sub(pc, pa)), out) >= 0.0 {
        mesh.triangle(a, b, c);
    } else {
        mesh.triangle(a, c, b);
    }
}

/// A quad `a b c d` round its edge as two triangles split on `a`–`c`, wound
/// to look along `out`.
fn quad(mesh: &mut Mesh, [a, b, c, d]: [u32; 4], out: V3) {
    face(mesh, a, b, c, out);
    face(mesh, a, c, d, out);
}

/// **One leaf grown from `foot`** at `azimuth`, rising at `rise` and bent
/// down by `bend` towards its tip, `length` long, `half` wide at its foot
/// and `thick` thick there, in `rings` rings and a tip. Raised until no
/// part of it is under the soil.
#[allow(clippy::too_many_arguments)]
fn leaf(
    foot: V3,
    azimuth: f32,
    rise: f32,
    bend: f32,
    length: f32,
    half: f32,
    thick: f32,
    rings: usize,
    sway: f32,
) -> Leaf {
    let er = [azimuth.cos(), 0.0, azimuth.sin()];
    let el = [-azimuth.sin(), 0.0, azimuth.cos()];
    let up = [0.0, 1.0, 0.0];
    let mut rise = rise;
    loop {
        let alpha = |s: f32| rise - bend * s.powf(1.5);
        let tangent = |s: f32| add(scale(er, alpha(s).cos()), scale(up, alpha(s).sin()));
        let normal = |s: f32| add(scale(er, -alpha(s).sin()), scale(up, alpha(s).cos()));
        let mut spine = Vec::with_capacity(STEPS + 1);
        spine.push(foot);
        for k in 0..STEPS {
            let s = (k as f32 + 0.5) / STEPS as f32;
            spine.push(add(spine[k], scale(tangent(s), length / STEPS as f32)));
        }
        let at = |s: f32| -> Ring {
            let c = spine[(s * STEPS as f32).round() as usize];
            let n = normal(s);
            let w = half * (0.8 + 0.9 * s) * (1.0 - s).powf(0.9);
            let t = thick * (1.0 - s).powf(0.7);
            Ring {
                at: [
                    add(add(c, scale(el, -w)), scale(n, 0.25 * t)),
                    add(c, scale(n, -t)),
                    add(add(c, scale(el, w)), scale(n, 0.25 * t)),
                ],
                up: [
                    normalize(add(n, scale(el, 0.3))),
                    normalize(add(n, scale(el, -0.3))),
                ],
                down: [
                    normalize(add(scale(el, -0.9), scale(n, -0.45))),
                    scale(n, -1.0),
                    normalize(add(scale(el, 0.9), scale(n, -0.45))),
                ],
                s,
                sway: sway * s * s,
            }
        };
        let rings: Vec<Ring> = (0..rings).map(|i| at(i as f32 / rings as f32)).collect();
        let tip = spine[STEPS];
        let lowest = rings
            .iter()
            .flat_map(|r| r.at)
            .chain([tip])
            .map(|p| p[1])
            .fold(f32::MAX, f32::min);
        if lowest >= 0.0 || rise > 1.5 {
            return Leaf {
                foot,
                rings,
                tip,
                tip_up: normal(1.0),
                tip_sway: sway,
                back: scale(tangent(0.0), -1.0),
            };
        }
        rise += 0.06;
    }
}

/// A leaf scaled about the rosette's foot.
fn scaled(leaf: &mut Leaf, k: f32) {
    leaf.foot = scale(leaf.foot, k);
    leaf.tip = scale(leaf.tip, k);
    for r in &mut leaf.rings {
        r.at = r.at.map(|p| scale(p, k));
    }
}

/// Where a vertex goes as its level morphs into the next: the leaf's foot
/// when the next level drops the leaf, else the next level's surface along
/// the leaf (between the rings it keeps, or its tip).
fn leaf_target(
    leaf: &Leaf,
    i: usize,
    slot: Slot,
    span: [f32; 2],
    next: Option<&[usize]>,
) -> (V3, V3, [f32; 2], f32) {
    let (p, n, uv, sway) = leaf.attr(i, slot, span);
    let Some(next) = next else {
        return (leaf.foot, n, uv, sway);
    };
    if i == leaf.rings.len() || next.contains(&i) {
        return (p, n, uv, sway);
    }
    let a = next.iter().copied().filter(|&r| r < i).max().unwrap_or(0);
    let b = next
        .iter()
        .copied()
        .filter(|&r| r > i)
        .min()
        .unwrap_or(leaf.rings.len());
    let t = (leaf.s(i) - leaf.s(a)) / (leaf.s(b) - leaf.s(a));
    let (pa, na, ua, sa) = leaf.attr(a, slot, span);
    let (pb, nb, ub, sb) = leaf.attr(b, slot, span);
    (
        lerp3(pa, pb, t),
        lerp3(na, nb, t),
        [ua[0] + (ub[0] - ua[0]) * t, ua[1] + (ub[1] - ua[1]) * t],
        sa + (sb - sa) * t,
    )
}

/// A leaf's rings `keep` (from its foot) and its tip into `mesh`, with its
/// targets in `morph` where the level morphs (`next`: the rings the next
/// level keeps, `None` where it drops the leaf).
fn emit_leaf(
    mesh: &mut Mesh,
    morph: Option<(&mut Morph, Option<&[usize]>)>,
    leaf: &Leaf,
    keep: &[usize],
    span: [f32; 2],
) {
    let mut morph = morph;
    let mut put = |mesh: &mut Mesh, i: usize, slot: Slot, normal: Option<V3>| -> u32 {
        let (p, n, uv, sway) = leaf.attr(i, slot, span);
        if let Some((m, next)) = morph.as_mut() {
            let (tp, tn, tuv, ts) = leaf_target(leaf, i, slot, span, *next);
            m.push(tp, normal.unwrap_or(tn), tuv, ts);
        }
        mesh.vertex(p, normal.unwrap_or(n), uv, sway)
    };
    let slots = [
        Slot::UpperLeft,
        Slot::UpperRight,
        Slot::LowerLeft,
        Slot::Keel,
        Slot::LowerRight,
    ];
    let mut rows: Vec<[u32; 5]> = Vec::with_capacity(keep.len());
    for &i in keep {
        rows.push(slots.map(|slot| put(mesh, i, slot, None)));
    }
    let end = leaf.rings.len();
    let tip = [
        put(mesh, end, Slot::UpperLeft, None),
        put(mesh, end, Slot::LowerLeft, None),
    ];
    let normal = |mesh: &Mesh, k: u32| mesh.normals[k as usize];
    let out = |mesh: &Mesh, a: u32, b: u32| add(normal(mesh, a), normal(mesh, b));
    for pair in rows.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let o = out(mesh, a[0], a[1]);
        quad(mesh, [a[0], a[1], b[1], b[0]], o);
        let o = out(mesh, a[2], a[3]);
        quad(mesh, [a[2], a[3], b[3], b[2]], o);
        let o = out(mesh, a[3], a[4]);
        quad(mesh, [a[3], a[4], b[4], b[3]], o);
    }
    // The tip: one point, its upper and lower faces' own vertices.
    let a = rows[rows.len() - 1];
    let o = out(mesh, a[0], a[1]);
    face(mesh, a[0], a[1], tip[0], o);
    let o = out(mesh, a[2], a[3]);
    face(mesh, a[2], a[3], tip[1], o);
    let o = out(mesh, a[3], a[4]);
    face(mesh, a[3], a[4], tip[1], o);
    // The foot, closed across its first ring, facing back down the leaf.
    let cap = [Slot::LowerLeft, Slot::Keel, Slot::LowerRight]
        .map(|slot| put(mesh, keep[0], slot, Some(leaf.back)));
    face(mesh, cap[0], cap[1], cap[2], leaf.back);
}

/// **A rosette's three levels**, finest first, within `budget`: its leaves
/// in as many rings as level 0's budget allows (3 to 6), every other ring
/// at level 1 and the foot alone at level 2 (a leaf there a slim
/// tetrahedron), each level keeping as many leaves as its budget allows,
/// spread through the rosette. Morph targets on every level but the last
/// when `nested`.
#[must_use]
pub fn rosette(p: &Rosette, budget: &[u32; LEVELS], nested: bool, rng: &mut Rng) -> Vec<Mesh> {
    let span = p.skin.span();
    let n = (p.leaves[0] + (rng.unit() * (p.leaves[1] - p.leaves[0] + 1) as f32) as u32)
        .min(p.leaves[1])
        .max(1) as usize;
    let per_leaf = |rings: usize| 6 * rings - 2;
    let rings = ((budget[0] as usize / n + 2) / 6).clamp(3, 6);
    let n = n.min(budget[0] as usize / per_leaf(rings)).max(1);
    let spread = rng.range(p.spread[0], p.spread[1]);
    let rise = rng.range(p.rise[0], p.rise[1]);
    let bend = rng.range(p.bend[0], p.bend[1]);
    let mut leaves: Vec<Leaf> = (0..n)
        .map(|k| {
            let q = if n > 1 {
                k as f32 / (n - 1) as f32
            } else {
                0.0
            };
            let azimuth = k as f32 * GOLDEN_ANGLE + rng.signed() * 0.12;
            let up = rise + (1.3 - rise) * q.powf(0.85) + rng.signed() * 0.05;
            let length = (1.0 - 0.3 * q.powf(1.3)) * (1.0 + 0.08 * rng.signed());
            let half = length * p.width * (1.0 - 0.3 * q);
            let thick = half * p.thick;
            let er = [azimuth.cos(), 0.0, azimuth.sin()];
            let foot = add(
                scale(er, 0.05 * (1.0 - q)),
                [0.0, thick * up.cos() + 0.06 * q, 0.0],
            );
            let bend = bend * (1.0 - q).powf(1.2);
            leaf(foot, azimuth, up, bend, length, half, thick, rings, p.sway)
        })
        .collect();
    // The spread as asked: the whole rosette scaled about its foot.
    let widest = leaves
        .iter()
        .flat_map(|l| l.rings.iter().flat_map(|r| r.at).chain([l.tip]))
        .map(|q| q[0].hypot(q[2]))
        .fold(0.0f32, f32::max);
    for l in &mut leaves {
        scaled(l, spread / widest);
    }
    // Each level's rings and leaves, every coarser level's a subset.
    let ring_sets: [Vec<usize>; LEVELS] = [
        (0..rings).collect(),
        (0..rings).step_by(2).collect(),
        vec![0],
    ];
    let mut leaf_sets: [Vec<usize>; LEVELS] = Default::default();
    leaf_sets[0] = (0..n).collect();
    for l in 1..LEVELS {
        let room = budget[l] as usize / per_leaf(ring_sets[l].len());
        let finer = leaf_sets[l - 1].clone();
        let keep = room.min(finer.len()).max(1);
        leaf_sets[l] = (0..keep).map(|j| finer[j * finer.len() / keep]).collect();
    }
    (0..LEVELS)
        .map(|l| {
            let mut mesh = Mesh::default();
            let mut morph = Morph::default();
            let morphs = nested && l + 1 < LEVELS;
            for &k in &leaf_sets[l] {
                let target = if morphs {
                    let next = leaf_sets[l + 1]
                        .contains(&k)
                        .then_some(&ring_sets[l + 1][..]);
                    Some((&mut morph, next))
                } else {
                    None
                };
                emit_leaf(&mut mesh, target, &leaves[k], &ring_sets[l], span);
            }
            if morphs {
                mesh.morph = Some(morph);
            }
            mesh
        })
        .collect()
}

/// The barrel's rings, as angles from its widest (radians): the foot sunk
/// under the soil, the top ring round the crown.
const BARREL_RINGS: [f32; 7] = [-0.75, -0.35, 0.05, 0.45, 0.8, 1.08, 1.32];

/// The rings each level keeps, and the stride round its sides (level 0's
/// sides: a crest, then a groove).
const BARREL_LEVELS: [(&[usize], usize); LEVELS] = [
    (&[0, 1, 2, 3, 4, 5, 6], 1),
    (&[0, 2, 4, 6], 2),
    (&[0, 4, 6], 4),
];

/// How deep the foot sits in the soil, metres.
pub const BARREL_SUNK: f32 = 0.03;

/// One level of a barrel: its mesh, its vertices by ring and side, and its
/// crown's apex.
struct Grid {
    mesh: Mesh,
    index: HashMap<(usize, usize), u32>,
    apex: u32,
}

/// Smooth normals, area-weighted, from a mesh's own triangles.
fn smooth_normals(mesh: &mut Mesh) {
    let mut sums = vec![[0.0f32; 3]; mesh.positions.len()];
    for t in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| mesh.positions[t[k] as usize]);
        let n = cross(sub(b, a), sub(c, a));
        for &k in t {
            sums[k as usize] = add(sums[k as usize], n);
        }
    }
    for (n, sum) in mesh.normals.iter_mut().zip(sums) {
        *n = normalize(sum);
    }
}

/// **A barrel's three levels**, finest first: level 0 every rib's crest and
/// groove over seven rings and a dimpled crown; level 1 the crests over four
/// rings, coloured crest and groove by turns (the ribs' stripes, half as
/// many); level 2 every other crest over three. Morph targets on every
/// level but the last when `nested`, each vertex onto the next level's
/// surface (a groove onto its crests' edge).
#[must_use]
pub fn barrel(p: &Barrel, budget: &[u32; LEVELS], nested: bool, rng: &mut Rng) -> Vec<Mesh> {
    let span = p.skin.span();
    let mid = 0.5 * (span[0] + span[1]);
    // Ribs in pairs of fours at the last level: a multiple of 2 (level 2 keeps
    // every other crest), within every level's budget.
    let wanted = p.ribs[0] / 2 + (rng.unit() * ((p.ribs[1] - p.ribs[0]) / 2 + 1) as f32) as u32;
    let fits = |ribs: u32| {
        let tris = |rings: usize, sides: u32| 2 * (rings as u32 - 1) * sides + sides;
        tris(7, 2 * ribs) <= budget[0]
            && tris(4, ribs) <= budget[1]
            && tris(3, ribs / 2) <= budget[2]
    };
    let mut ribs = (wanted * 2).max(4);
    while ribs > 4 && !fits(ribs) {
        ribs -= 2;
    }
    let sides = 2 * ribs as usize;
    let radius = rng.range(p.radius[0], p.radius[1]);
    let height = radius * rng.range(p.aspect[0], p.aspect[1]);
    let phase = rng.unit() * std::f32::consts::TAU;
    let centre = 0.45 * height;
    let low = BARREL_RINGS[0];
    let ring = |i: usize| -> (f32, f32, f32) {
        let theta = BARREL_RINGS[i];
        let y = if theta < 0.0 {
            centre + (centre + BARREL_SUNK) * theta.sin() / (-low).sin()
        } else {
            centre + (height - centre) * theta.sin()
        };
        let depth = p.depth * theta.cos().max(0.2);
        (radius * theta.cos(), y, depth)
    };
    let position = |i: usize, j: usize| -> V3 {
        let (r, y, depth) = ring(i);
        let r = if j % 2 == 1 { r * (1.0 - depth) } else { r };
        let w = phase + j as f32 * std::f32::consts::PI / ribs as f32;
        [r * w.cos(), y, r * w.sin()]
    };
    let v_of = |i: usize| 0.95 * (BARREL_RINGS[i] - low) / (BARREL_RINGS[6] - low);
    let apex_at = [0.0, centre + (height - centre) * 0.92, 0.0];
    let grids: Vec<Grid> = BARREL_LEVELS
        .iter()
        .enumerate()
        .map(|(l, &(rings, step))| {
            let mut mesh = Mesh::default();
            let mut index = HashMap::new();
            for &i in rings {
                for j in (0..sides).step_by(step) {
                    // A crest's colour, then a groove's, round the level:
                    // level 1, its crests alone, keeps the ribs' stripes at
                    // half as many; level 2 the body's colour.
                    let u = match l {
                        0 if j % 2 == 0 => span[1],
                        0 => span[0],
                        1 if j % 4 == 0 => span[1],
                        1 => span[0],
                        _ => mid,
                    };
                    let k = mesh.vertex(position(i, j), [0.0, 1.0, 0.0], [u, v_of(i)], 0.0);
                    index.insert((i, j), k);
                }
            }
            let apex = mesh.vertex(apex_at, [0.0, 1.0, 0.0], [mid, 1.0], 0.0);
            for pair in rings.windows(2) {
                for j in (0..sides).step_by(step) {
                    let jn = (j + step) % sides;
                    let corners = [(pair[0], j), (pair[0], jn), (pair[1], jn), (pair[1], j)]
                        .map(|key| index[&key]);
                    let centroid = scale(
                        corners
                            .iter()
                            .fold([0.0; 3], |s, &k| add(s, mesh.positions[k as usize])),
                        0.25,
                    );
                    quad(&mut mesh, corners, [centroid[0], 0.0, centroid[2]]);
                }
            }
            let top = rings[rings.len() - 1];
            for j in (0..sides).step_by(step) {
                let jn = (j + step) % sides;
                face(
                    &mut mesh,
                    index[&(top, j)],
                    index[&(top, jn)],
                    apex,
                    [0.0, 1.0, 0.0],
                );
            }
            smooth_normals(&mut mesh);
            Grid { mesh, index, apex }
        })
        .collect();
    let mut meshes: Vec<Mesh> = grids.iter().map(|g| g.mesh.clone()).collect();
    if nested {
        for l in 0..LEVELS - 1 {
            let (rings, step) = BARREL_LEVELS[l + 1];
            let coarse = &grids[l + 1];
            let attr = |k: u32| {
                let k = k as usize;
                (
                    coarse.mesh.positions[k],
                    coarse.mesh.normals[k],
                    coarse.mesh.uvs[k],
                )
            };
            let mut morph = Morph::default();
            let fine = &grids[l];
            let mut by_vertex: Vec<Option<(usize, usize)>> = vec![None; fine.mesh.positions.len()];
            for (&key, &k) in &fine.index {
                by_vertex[k as usize] = Some(key);
            }
            for key in by_vertex {
                let Some((i, j)) = key else {
                    let (p, n, uv) = attr(coarse.apex);
                    morph.push(p, n, uv, 0.0);
                    continue;
                };
                let a = rings.iter().copied().filter(|&r| r <= i).max().unwrap_or(0);
                let b = rings.iter().copied().filter(|&r| r >= i).min().unwrap_or(a);
                let j0 = j / step * step;
                let j1 = (j0 + step) % sides;
                let tx = (j - j0) as f32 / step as f32;
                let ty = if b == a {
                    0.0
                } else {
                    (i - a) as f32 / (b - a) as f32
                };
                let corner = |key: (usize, usize)| attr(coarse.index[&key]);
                let weights = if tx >= ty {
                    [((a, j0), 1.0 - tx), ((a, j1), tx - ty), ((b, j1), ty)]
                } else {
                    [((a, j0), 1.0 - ty), ((b, j0), ty - tx), ((b, j1), tx)]
                };
                let (mut p, mut n, mut uv) = ([0.0; 3], [0.0; 3], [0.0; 2]);
                for (key, w) in weights {
                    let (cp, cn, cuv) = corner(key);
                    p = add(p, scale(cp, w));
                    n = add(n, scale(cn, w));
                    uv = [uv[0] + cuv[0] * w, uv[1] + cuv[1] * w];
                }
                morph.push(p, n, uv, 0.0);
            }
            meshes[l].morph = Some(morph);
        }
    }
    meshes
}
