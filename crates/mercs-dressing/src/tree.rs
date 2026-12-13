//! Trees: a skeleton grown by space colonisation (broadleaf crowns, dead
//! snags) or laid out in whorls (conifers), then skinned as tapered tubes
//! with foliage cards at the twigs.
//!
//! **Space colonisation** (Runions, Lane and Prusinkiewicz, 2007): points
//! are scattered through the crown's envelope; every growth step, each point
//! pulls on the nearest branch node within the influence distance, each
//! pulled node grows one step toward the mean of its pulls, and points a
//! node has reached are removed. The crown fills its envelope the way a tree
//! competes for light, without a rule per branch.
//!
//! **Radii** follow the pipe model: a node's radius to the power `pipe` is
//! the sum of its children's, so a fork conserves cross-section. The whole
//! tree is then scaled so its foot has the species' radius.
//!
//! Everything is in metres; the foot of the trunk is the origin.

use std::collections::HashMap;

use crate::maps::FoliageCell;
use crate::mesh::{
    V3, add, cross, dot, length, lerp3, normalize, normalize_or, perpendicular, rotate, scale, sub,
};
use crate::rng::Rng;

/// One node of a tree's skeleton.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub position: V3,
    pub parent: Option<usize>,
    pub radius: f32,
}

/// A tree's branching, nodes in growth order (a parent before its children).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Skeleton {
    pub nodes: Vec<Node>,
}

impl Skeleton {
    fn children(&self) -> Vec<Vec<usize>> {
        let mut children = vec![Vec::new(); self.nodes.len()];
        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(p) = n.parent {
                children[p].push(i);
            }
        }
        children
    }

    /// Set every radius by the pipe model from `tip` at the tips, then scale
    /// the tree so the foot is `foot`.
    pub fn pipe_radii(&mut self, tip: f32, pipe: f32, foot: f32) {
        let children = self.children();
        for i in (0..self.nodes.len()).rev() {
            let sum: f32 = children[i]
                .iter()
                .map(|&c| self.nodes[c].radius.powf(pipe))
                .sum();
            self.nodes[i].radius = if children[i].is_empty() {
                tip
            } else {
                sum.powf(1.0 / pipe)
            };
        }
        let root = self.nodes.first().map_or(1.0, |n| n.radius).max(1e-6);
        let k = foot / root;
        for n in &mut self.nodes {
            n.radius = (n.radius * k).max(0.004);
        }
    }

    /// The highest point any node reaches.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.nodes.iter().map(|n| n.position[1]).fold(0.0, f32::max)
    }
}

/// Where a crown's attraction points are scattered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Envelope {
    /// An ellipsoid about `centre` with half-axes `radii`.
    Ellipsoid { centre: V3, radii: V3 },
    /// A cone standing on `base` (its height) up to `top`, `radius` wide at
    /// its base.
    Cone { base: f32, top: f32, radius: f32 },
}

impl Envelope {
    fn sample(&self, rng: &mut Rng) -> V3 {
        match *self {
            Envelope::Ellipsoid { centre, radii } => {
                let p = rng.in_ball();
                add(centre, [p[0] * radii[0], p[1] * radii[1], p[2] * radii[2]])
            }
            Envelope::Cone { base, top, radius } => loop {
                let p = rng.in_ball();
                let y = rng.unit();
                let r = radius * (1.0 - y);
                if p[0] * p[0] + p[2] * p[2] <= 1.0 {
                    return [p[0] * r, base + y * (top - base), p[2] * r];
                }
            },
        }
    }

    fn centre(&self) -> V3 {
        match *self {
            Envelope::Ellipsoid { centre, .. } => centre,
            Envelope::Cone { base, top, .. } => [0.0, base + (top - base) * 0.35, 0.0],
        }
    }
}

/// The parameters of a colonised tree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colonise {
    /// The clear trunk below the crown, metres.
    pub trunk: f32,
    pub crown: Envelope,
    pub attractors: u32,
    pub influence: f32,
    pub kill: f32,
    pub step: f32,
    /// Added to every growth direction: up for a reaching crown, down for a
    /// weeping one.
    pub tropism: V3,
    /// Random turn per step, `0` for none.
    pub wobble: f32,
    pub foot_radius: f32,
    pub pipe: f32,
    pub iterations: u32,
}

/// Grow a skeleton by space colonisation.
#[must_use]
pub fn colonise(p: &Colonise, rng: &mut Rng) -> Skeleton {
    let mut nodes = vec![Node {
        position: [0.0; 3],
        parent: None,
        radius: 0.0,
    }];
    // The trunk, with a lean.
    let lean = [rng.signed() * 0.08, 1.0, rng.signed() * 0.08];
    while nodes.last().unwrap().position[1] < p.trunk {
        let last = nodes.len() - 1;
        let dir = normalize(add(lean, scale(rng.in_ball(), p.wobble * 0.5)));
        nodes.push(Node {
            position: add(nodes[last].position, scale(dir, p.step)),
            parent: Some(last),
            radius: 0.0,
        });
    }
    let mut points: Vec<V3> = (0..p.attractors).map(|_| p.crown.sample(rng)).collect();
    let cell = p.influence.max(1e-3);
    let key = |v: V3| -> (i32, i32, i32) {
        (
            (v[0] / cell).floor() as i32,
            (v[1] / cell).floor() as i32,
            (v[2] / cell).floor() as i32,
        )
    };
    let mut grid: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
    for (i, n) in nodes.iter().enumerate() {
        grid.entry(key(n.position)).or_default().push(i);
    }
    // Reach toward the crown until a node comes within influence of a point.
    let mut reached = false;
    for _ in 0..200 {
        let last = nodes.len() - 1;
        let tip = nodes[last].position;
        if points.iter().any(|&a| length(sub(a, tip)) < p.influence) {
            reached = true;
            break;
        }
        let dir = normalize(add(sub(p.crown.centre(), tip), scale(rng.in_ball(), 0.2)));
        let position = add(tip, scale(dir, p.step));
        grid.entry(key(position)).or_default().push(nodes.len());
        nodes.push(Node {
            position,
            parent: Some(last),
            radius: 0.0,
        });
    }
    if reached {
        for _ in 0..p.iterations {
            if points.is_empty() {
                break;
            }
            let mut pull: Vec<(V3, u32)> = vec![([0.0; 3], 0); nodes.len()];
            for &a in &points {
                let (kx, ky, kz) = key(a);
                let mut best: Option<(f32, usize)> = None;
                for dz in -1..=1 {
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let Some(list) = grid.get(&(kx + dx, ky + dy, kz + dz)) else {
                                continue;
                            };
                            for &i in list {
                                let d = length(sub(a, nodes[i].position));
                                if d < p.influence
                                    && best.is_none_or(|(bd, bi)| d < bd || (d == bd && i < bi))
                                {
                                    best = Some((d, i));
                                }
                            }
                        }
                    }
                }
                if let Some((_, i)) = best {
                    let d = normalize(sub(a, nodes[i].position));
                    pull[i].0 = add(pull[i].0, d);
                    pull[i].1 += 1;
                }
            }
            let before = nodes.len();
            for (i, &(sum, count)) in pull.iter().enumerate() {
                if count == 0 {
                    continue;
                }
                let dir = normalize_or(
                    add(
                        add(scale(sum, 1.0 / count as f32), p.tropism),
                        scale(rng.in_ball(), p.wobble),
                    ),
                    [0.0, 1.0, 0.0],
                );
                let position = add(nodes[i].position, scale(dir, p.step));
                // Two points either side of a node pull it nowhere; refuse a
                // second child where the first already stands.
                let crowded = grid.get(&key(position)).is_some_and(|list| {
                    list.iter()
                        .any(|&j| length(sub(nodes[j].position, position)) < p.step * 0.3)
                });
                if crowded {
                    continue;
                }
                grid.entry(key(position)).or_default().push(nodes.len());
                nodes.push(Node {
                    position,
                    parent: Some(i),
                    radius: 0.0,
                });
            }
            if nodes.len() == before {
                break;
            }
            let fresh = &nodes[before..];
            points.retain(|&a| fresh.iter().all(|n| length(sub(a, n.position)) > p.kill));
        }
    }
    let mut skeleton = Skeleton { nodes };
    skeleton.pipe_radii(0.006, p.pipe, p.foot_radius);
    skeleton
}

/// The parameters of a conifer laid out in whorls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Whorls {
    pub height: f32,
    /// Where the lowest whorl starts, as a share of the height.
    pub crown_base: f32,
    pub whorls: u32,
    pub per_whorl: u32,
    /// The longest branch, at the crown's foot.
    pub reach: f32,
    /// How far a branch falls over its length, a share of its reach.
    pub droop: f32,
    pub foot_radius: f32,
    pub pipe: f32,
    /// How much a whorl's branches vary in length, `0` to `1`.
    pub ragged: f32,
}

/// Lay out a conifer: a straight trunk and drooping whorls of branches,
/// longest at the bottom.
#[must_use]
pub fn whorls(p: &Whorls, rng: &mut Rng) -> Skeleton {
    let segments = 24u32;
    let mut nodes = vec![Node {
        position: [0.0; 3],
        parent: None,
        radius: 0.0,
    }];
    let mut trunk = vec![0usize];
    let sway = [rng.signed() * 0.03, 0.0, rng.signed() * 0.03];
    for k in 1..=segments {
        let t = k as f32 / segments as f32;
        let position = [
            sway[0] * t * t * p.height,
            t * p.height,
            sway[2] * t * t * p.height,
        ];
        nodes.push(Node {
            position,
            parent: Some(nodes.len() - 1),
            radius: 0.0,
        });
        trunk.push(nodes.len() - 1);
    }
    let golden = 2.399_963;
    let mut azimuth = rng.range(0.0, std::f32::consts::TAU);
    for w in 0..p.whorls {
        let t = p.crown_base
            + (1.0 - p.crown_base) * (w as f32 + rng.range(0.0, 0.6)) / p.whorls as f32;
        let at = trunk[((t * segments as f32).round() as usize).min(segments as usize)];
        let along = 1.0 - (t - p.crown_base) / (1.0 - p.crown_base);
        let reach = p.reach * (0.12 + 0.88 * along.powf(0.9));
        for _ in 0..p.per_whorl {
            azimuth += golden + rng.signed() * 0.3;
            let out = [azimuth.cos(), 0.0, azimuth.sin()];
            let len = reach * (1.0 - p.ragged * rng.unit());
            let mut parent = at;
            let pieces = 3;
            for s in 1..=pieces {
                let u = s as f32 / pieces as f32;
                let rise = 0.25 * u * len - p.droop * len * u * u;
                let position = add(
                    nodes[at].position,
                    add(scale(out, len * u), [0.0, rise, 0.0]),
                );
                nodes.push(Node {
                    position,
                    parent: Some(parent),
                    radius: 0.0,
                });
                parent = nodes.len() - 1;
            }
        }
    }
    // A child is pushed after its parent; the branches hang off trunk nodes
    // already in place, so the order holds.
    let mut skeleton = Skeleton { nodes };
    skeleton.pipe_radii(0.008, p.pipe, p.foot_radius);
    skeleton
}

/// How much detail one level of a tree gets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Detail {
    /// Branches thinner than this at their start are left out, metres.
    pub min_radius: f32,
    /// Sides of the trunk's tube; thinner branches get fewer, down to 3.
    pub sides: u32,
    /// Keep every `stride`-th node along a branch (and its ends).
    pub stride: usize,
}

/// One branch: a run of nodes, from its parent's node out.
fn branches(skeleton: &Skeleton) -> Vec<Vec<usize>> {
    let children = skeleton.children();
    let mut out = Vec::new();
    let mut starts = vec![(None, 0usize)];
    while let Some((from, first)) = starts.pop() {
        let mut path: Vec<usize> = from.into_iter().collect();
        let mut at = first;
        loop {
            path.push(at);
            let kids = &children[at];
            if kids.is_empty() {
                break;
            }
            // Continue along the thickest child; the rest start branches.
            let mut thickest = kids[0];
            for &k in kids {
                if skeleton.nodes[k].radius > skeleton.nodes[thickest].radius {
                    thickest = k;
                }
            }
            for &k in kids.iter().rev() {
                if k != thickest {
                    starts.push((Some(at), k));
                }
            }
            at = thickest;
        }
        out.push(path);
    }
    out
}

/// Skin the skeleton as tubes. Returns the mesh and the bark tile: `u`
/// goes once round a branch, `v` runs along it one tile per `tile` metres.
#[must_use]
pub fn wood(skeleton: &Skeleton, detail: &Detail, tile: f32) -> crate::mesh::Mesh {
    wood_tubes(skeleton, detail, tile).0
}

/// One ring of a skinned branch, as [`wood_tubes`] laid it (N10).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    /// Its place along the branch's path (an index into the path).
    pub at: usize,
    pub centre: V3,
    /// The ring's frame: `dir(a) = r cos a + b sin a`.
    pub r: V3,
    pub b: V3,
    pub radius: f32,
    pub v: f32,
    pub sway: f32,
    /// Its first vertex in the mesh; `sides + 1` follow, the seam doubled.
    pub start: u32,
}

/// One skinned branch (N10): the path it follows and the rings laid on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Tube {
    pub sides: u32,
    pub rings: Vec<Ring>,
}

/// [`wood`], and **each branch as it was skinned**: `None` for a branch
/// the level leaves out, indexed as [`branch_paths`] lists them. What a
/// finer level's morph onto this one reads (N10). The mesh is `wood`'s
/// to the byte.
#[must_use]
pub fn wood_tubes(
    skeleton: &Skeleton,
    detail: &Detail,
    tile: f32,
) -> (crate::mesh::Mesh, Vec<Option<Tube>>) {
    let mut mesh = crate::mesh::Mesh::default();
    let mut tubes = Vec::new();
    let foot = skeleton.nodes.first().map_or(1.0, |n| n.radius).max(1e-6);
    let height = skeleton.height().max(1e-3);
    for path in branches(skeleton) {
        tubes.push(None);
        if path.len() < 2 {
            continue;
        }
        let first_radius = skeleton.nodes[path[1]].radius;
        if first_radius < detail.min_radius {
            continue;
        }
        let mut kept: Vec<usize> = path
            .iter()
            .enumerate()
            .filter(|(k, _)| k % detail.stride.max(1) == 0)
            .map(|(_, &i)| i)
            .collect();
        let mut places: Vec<usize> = (0..path.len())
            .filter(|k| k % detail.stride.max(1) == 0)
            .collect();
        if kept.last() != path.last() {
            kept.push(*path.last().unwrap());
            places.push(path.len() - 1);
        }
        // Stop where the branch thins past the limit.
        while kept.len() > 2
            && skeleton.nodes[kept[kept.len() - 1]].radius < detail.min_radius * 0.5
        {
            kept.pop();
        }
        places.truncate(kept.len());
        if kept.len() < 2 {
            continue;
        }
        let sides = ((detail.sides as f32 * (first_radius / foot).sqrt()).round() as u32)
            .clamp(3, detail.sides.max(3));
        let mut reference: Option<V3> = None;
        let mut v = 0.0f32;
        let mut rings: Vec<u32> = Vec::new();
        let mut laid: Vec<Ring> = Vec::new();
        for (k, &i) in kept.iter().enumerate() {
            let here = skeleton.nodes[i].position;
            let prev = if k > 0 {
                skeleton.nodes[kept[k - 1]].position
            } else {
                here
            };
            let next = if k + 1 < kept.len() {
                skeleton.nodes[kept[k + 1]].position
            } else {
                here
            };
            let tangent = normalize(sub(next, prev));
            let r = match reference {
                None => perpendicular(tangent),
                Some(r) => normalize_or(
                    sub(r, scale(tangent, dot(r, tangent))),
                    perpendicular(tangent),
                ),
            };
            reference = Some(r);
            let b = cross(tangent, r);
            if k > 0 {
                v += length(sub(here, prev)) / tile;
            }
            // The branch's first ring takes the child's radius at the
            // parent's node, so a limb does not start as thick as the trunk.
            let radius = if k == 0 {
                first_radius
            } else {
                skeleton.nodes[i].radius
            };
            let is_tip = k + 1 == kept.len() && skeleton.nodes[i].radius < detail.min_radius;
            let radius = if is_tip { radius * 0.3 } else { radius };
            let sway = ((1.0 - skeleton.nodes[i].radius / foot).max(0.0)
                * (here[1] / height).clamp(0.0, 1.0))
            .clamp(0.0, 1.0);
            let start = mesh.positions.len() as u32;
            for s in 0..=sides {
                let a = s as f32 / sides as f32 * std::f32::consts::TAU;
                let dir = add(scale(r, a.cos()), scale(b, a.sin()));
                mesh.vertex(
                    add(here, scale(dir, radius)),
                    dir,
                    [s as f32 / sides as f32, v],
                    sway,
                );
            }
            rings.push(start);
            laid.push(Ring {
                at: places[k],
                centre: here,
                r,
                b,
                radius,
                v,
                sway,
                start,
            });
        }
        for w in rings.windows(2) {
            for s in 0..sides {
                let (a0, a1) = (w[0] + s, w[0] + s + 1);
                let (b0, b1) = (w[1] + s, w[1] + s + 1);
                mesh.quad(a0, a1, b1, b0);
            }
        }
        *tubes.last_mut().unwrap() = Some(Tube { sides, rings: laid });
    }
    (mesh, tubes)
}

/// Every branch's path through the skeleton, in the order [`wood_tubes`]
/// skins them: each from its parent's node out (N10).
#[must_use]
pub fn branch_paths(skeleton: &Skeleton) -> Vec<Vec<usize>> {
    branches(skeleton)
}

/// A point on a ring's polygon in the direction `dir`, with the polygon's
/// normal and `u` there: the coarser level's surface where a finer
/// level's vertex goes. `near` is the finer vertex's own angle, which
/// keeps the seam's two copies on their own sides of it.
fn angle_on(ring: &Ring, dir: V3, near: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let angle = dot(dir, ring.b).atan2(dot(dir, ring.r));
    let mut delta = (angle - near).rem_euclid(TAU);
    if delta > PI {
        delta -= TAU;
    }
    (near + delta).clamp(0.0, TAU)
}

/// **A finer ring's vertices on a coarser ring's polygon** (N10): for each
/// of the finer ring's `fine_sides + 1` vertices (directions `dirs`, the
/// seam doubled), its point, normal and `u` there. Each of the coarser
/// polygon's corners takes the finer vertex nearest it in angle, exactly,
/// and the vertices between two such go along the edge between those
/// corners, in order; so the finer ring, fully morphed, *is* the coarser
/// polygon, its corners included, and never folds.
fn onto_ring(ring: &Ring, sides: u32, dirs: &[V3]) -> Vec<(usize, f32)> {
    use std::f32::consts::TAU;
    let fine = dirs.len() - 1;
    let angles: Vec<f32> = dirs
        .iter()
        .enumerate()
        .map(|(s, &d)| angle_on(ring, d, s as f32 / fine as f32 * TAU))
        .collect();
    let step = TAU / sides as f32;
    // The finer vertex each corner takes: the seam's two at the seam's.
    let sides = sides as usize;
    let mut taken = vec![0usize; sides + 1];
    taken[sides] = fine;
    for k in 1..sides {
        let want = k as f32 * step;
        let nearest = (0..=fine)
            .min_by(|&a, &b| {
                (angles[a] - want)
                    .abs()
                    .total_cmp(&(angles[b] - want).abs())
            })
            .unwrap_or(0);
        // Strictly in order, and room left for the corners after.
        taken[k] = nearest.max(taken[k - 1] + 1).min(fine - (sides - k));
    }
    let mut out = Vec::with_capacity(fine + 1);
    for k in 0..sides {
        let (s0, s1) = (taken[k], taken[k + 1]);
        let span = angles[s1] - angles[s0];
        for s in s0..s1 {
            let f = if span.abs() > 1e-9 {
                ((angles[s] - angles[s0]) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            out.push((k, f));
        }
    }
    out.push((sides - 1, 1.0));
    out
}

/// The point, normal and `u` a fraction `f` along edge `k` of a ring's
/// polygon of `sides`.
fn on_edge(ring: &Ring, sides: u32, (k, f): (usize, f32)) -> (V3, V3, f32) {
    let step = std::f32::consts::TAU / sides as f32;
    let corner = |k: usize| {
        let t = k as f32 * step;
        add(scale(ring.r, t.cos()), scale(ring.b, t.sin()))
    };
    let (n0, n1) = (corner(k), corner(k + 1));
    let p0 = add(ring.centre, scale(n0, ring.radius));
    let p1 = add(ring.centre, scale(n1, ring.radius));
    (
        lerp3(p0, p1, f),
        lerp3(n0, n1, f),
        (k as f32 + f) / sides as f32,
    )
}

/// The coarser level's axis at a place along a branch's path: between its
/// two rings either side, by the path's length, or its last ring's centre
/// past its tip. With its sway and `v` there.
fn on_axis(skeleton: &Skeleton, path: &[usize], tube: &Tube, at: usize) -> (V3, f32, f32) {
    let last = tube.rings.last().expect("a skinned branch has rings");
    if at >= last.at {
        return (last.centre, last.sway, last.v);
    }
    let k = tube.rings.iter().rposition(|r| r.at <= at).unwrap_or(0);
    let (r0, r1) = (&tube.rings[k], &tube.rings[k + 1]);
    let t = along(skeleton, path, r0.at, r1.at, at);
    (
        lerp3(r0.centre, r1.centre, t),
        r0.sway + (r1.sway - r0.sway) * t,
        r0.v + (r1.v - r0.v) * t,
    )
}

/// How far `at` lies from `from` to `to` along the path, by its length.
fn along(skeleton: &Skeleton, path: &[usize], from: usize, to: usize, at: usize) -> f32 {
    let step = |k: usize| {
        length(sub(
            skeleton.nodes[path[k + 1]].position,
            skeleton.nodes[path[k]].position,
        ))
    };
    let total: f32 = (from..to).map(step).sum();
    let part: f32 = (from..at).map(step).sum();
    if total > 1e-9 { part / total } else { 0.0 }
}

/// **The finer wood's morph onto the coarser** (N10): each vertex of
/// `fine` (laid as `fine_tubes`) taken to the coarser level's surface
/// (`coarse_tubes`). A ring the coarser level keeps goes onto its polygon;
/// a ring between two it keeps goes onto the face between them; a ring
/// past its tip goes to the tip; and a branch it leaves out collapses,
/// with everything hanging from it, to the point on the coarser wood it
/// hangs from. Fully morphed, the finer wood draws the coarser wood's
/// surface, so the change of level shows nothing.
#[must_use]
pub fn wood_morph(
    skeleton: &Skeleton,
    fine: &crate::mesh::Mesh,
    fine_tubes: &[Option<Tube>],
    coarse_tubes: &[Option<Tube>],
) -> crate::mesh::Morph {
    let paths = branches(skeleton);
    // Each node's branch and place on it (as a node past a path's start).
    let mut owner = vec![(0usize, 0usize); skeleton.nodes.len()];
    for (b, path) in paths.iter().enumerate() {
        let first = usize::from(b > 0);
        for (k, &n) in path.iter().enumerate().skip(first) {
            owner[n] = (b, k);
        }
    }
    // Where a node lies on the coarser wood, with the sway there: on its
    // own branch's axis if the coarser level skins it, else where that
    // branch hangs from, recursively.
    let anchor = |mut node: usize| -> (V3, f32) {
        for _ in 0..skeleton.nodes.len() {
            let (b, k) = owner[node];
            if let Some(tube) = &coarse_tubes[b] {
                let (p, sway, _) = on_axis(skeleton, &paths[b], tube, k);
                return (p, sway);
            }
            if paths[b].len() < 2 || k == 0 {
                break;
            }
            node = paths[b][0];
        }
        (skeleton.nodes[node].position, 0.0)
    };
    let mut morph = crate::mesh::Morph::identity(fine);
    for (b, tube) in fine_tubes.iter().enumerate() {
        let Some(tube) = tube else { continue };
        let path = &paths[b];
        let coarse = coarse_tubes.get(b).and_then(Option::as_ref);
        for ring in &tube.rings {
            let first = ring.start as usize;
            let vertices = first..first + tube.sides as usize + 1;
            let Some(coarse) = coarse else {
                let (p, sway) = anchor(path[0]);
                for i in vertices {
                    morph.positions[i] = p;
                    morph.sway[i] = sway;
                }
                continue;
            };
            let last = coarse.rings.last().expect("rings");
            if ring.at > last.at {
                for i in vertices {
                    morph.positions[i] = last.centre;
                    morph.sway[i] = last.sway;
                    morph.uvs[i] = [fine.uvs[i][0], last.v];
                }
                continue;
            }
            let dirs = &fine.normals[vertices.clone()];
            let k = coarse
                .rings
                .iter()
                .rposition(|r| r.at <= ring.at)
                .unwrap_or(0);
            let r0 = &coarse.rings[k];
            // One assignment of the finer vertices to the coarser edges, on
            // both coarser rings either side, so the finer ring lands on the
            // face between them.
            let edges = onto_ring(r0, coarse.sides, dirs);
            let between = (r0.at != ring.at && k + 1 < coarse.rings.len())
                .then(|| &coarse.rings[k + 1])
                .map(|r1| (r1, along(skeleton, path, r0.at, r1.at, ring.at)));
            for (s, i) in vertices.enumerate() {
                let (p0, n0, u0) = on_edge(r0, coarse.sides, edges[s]);
                let (p, n, u, v, sway) = match &between {
                    None => (p0, n0, u0, r0.v, r0.sway),
                    Some((r1, t)) => {
                        let (p1, n1, u1) = on_edge(r1, coarse.sides, edges[s]);
                        (
                            lerp3(p0, p1, *t),
                            lerp3(n0, n1, *t),
                            u0 + (u1 - u0) * t,
                            r0.v + (r1.v - r0.v) * t,
                            r0.sway + (r1.sway - r0.sway) * t,
                        )
                    }
                };
                morph.positions[i] = p;
                morph.normals[i] = n;
                morph.uvs[i] = [u, v];
                morph.sway[i] = sway.clamp(0.0, 1.0);
            }
        }
    }
    morph
}

/// How a tree's foliage cards sit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CardStyle {
    /// Clusters facing every way, normals bent out of the crown's centre.
    Cluster,
    /// Sprays along the branch, near flat, with a crossed second card.
    AlongBranch,
}

/// The parameters of a tree's foliage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Foliage {
    pub cell: FoliageCell,
    pub style: CardStyle,
    /// Twigs thinner than this carry cards, metres.
    pub site_radius: f32,
    /// A card's side, metres.
    pub size: f32,
    pub per_site: u32,
}

/// Cards at the skeleton's twigs and tips, at most `max_cards` of them.
/// With fewer allowed than there are sites, sites are thinned evenly and the
/// cards grow, a little, so the crown keeps most of its cover without
/// swelling past its outline.
#[must_use]
pub fn cards(
    skeleton: &Skeleton,
    foliage: &Foliage,
    max_cards: u32,
    rng: &mut Rng,
) -> crate::mesh::Mesh {
    let mut mesh = crate::mesh::Mesh::default();
    let children = skeleton.children();
    let sites: Vec<usize> = (1..skeleton.nodes.len())
        .filter(|&i| skeleton.nodes[i].radius <= foliage.site_radius || children[i].is_empty())
        .collect();
    let per_site = match foliage.style {
        CardStyle::Cluster => foliage.per_site,
        CardStyle::AlongBranch => foliage.per_site * 2,
    };
    let wanted = sites.len() as u32 * per_site;
    if wanted == 0 || max_cards == 0 {
        return mesh;
    }
    let stride = wanted.div_ceil(max_cards).max(1) as usize;
    let grow = (stride as f32).powf(0.4);
    let height = skeleton.height().max(1e-3);
    let (lo, hi) = skeleton
        .nodes
        .iter()
        .fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), n| {
            (
                [
                    lo[0].min(n.position[0]),
                    lo[1].min(n.position[1]),
                    lo[2].min(n.position[2]),
                ],
                [
                    hi[0].max(n.position[0]),
                    hi[1].max(n.position[1]),
                    hi[2].max(n.position[2]),
                ],
            )
        });
    let mut centre = lerp3(lo, hi, 0.5);
    centre[1] = lo[1] + (hi[1] - lo[1]) * 0.55;
    let mut made = 0u32;
    for (k, &i) in sites.iter().enumerate() {
        if k % stride != 0 {
            continue;
        }
        let node = &skeleton.nodes[i];
        let parent = node
            .parent
            .map_or(node.position, |p| skeleton.nodes[p].position);
        let along = normalize(sub(node.position, parent));
        for c in 0..per_site {
            if made >= max_cards {
                return mesh;
            }
            let size = foliage.size * grow * rng.range(0.8, 1.2);
            let (dir, side) = match foliage.style {
                CardStyle::Cluster => {
                    let outward =
                        normalize(add(sub(node.position, centre), scale(rng.in_ball(), 0.9)));
                    let side = normalize(cross(outward, normalize(rng.in_ball())));
                    (outward, side)
                }
                CardStyle::AlongBranch => {
                    let flat = normalize_or(cross(along, [0.0, 1.0, 0.0]), perpendicular(along));
                    let side = if c % 2 == 0 {
                        flat
                    } else {
                        rotate(flat, along, 1.1)
                    };
                    (along, side)
                }
            };
            let foot = add(node.position, scale(rng.in_ball(), size * 0.1));
            let face = normalize(cross(side, dir));
            let outward = normalize(sub(foot, centre));
            let normal = normalize(add(scale(outward, 0.7), scale(face, 0.3)));
            let sway = (0.5 + 0.5 * foot[1] / height).clamp(0.0, 1.0);
            let half = scale(side, size * 0.5);
            let tip = add(foot, scale(dir, size));
            let corners = [
                sub(foot, half),
                add(foot, half),
                add(tip, half),
                sub(tip, half),
            ];
            let uvs = [
                foliage.cell.uv(0.0, 0.0),
                foliage.cell.uv(1.0, 0.0),
                foliage.cell.uv(1.0, 1.0),
                foliage.cell.uv(0.0, 1.0),
            ];
            let base = mesh.positions.len() as u32;
            for (p, uv) in corners.iter().zip(uvs) {
                mesh.vertex(*p, normal, uv, sway);
            }
            mesh.quad(base, base + 1, base + 2, base + 3);
            made += 1;
        }
    }
    mesh
}

/// One foliage card as [`cards`] lays it: from its foot along `dir`,
/// `size` long and wide across `side` (N10).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Card {
    foot: V3,
    dir: V3,
    side: V3,
    size: f32,
    normal: V3,
    sway: f32,
}

impl Card {
    fn corners(&self, size: f32) -> [V3; 4] {
        let half = scale(self.side, size * 0.5);
        let tip = add(self.foot, scale(self.dir, size));
        [
            sub(self.foot, half),
            add(self.foot, half),
            add(tip, half),
            sub(tip, half),
        ]
    }
}

/// The radical inverse of `k` in base two: `0, 1/2, 1/4, 3/4, ...`. The
/// first `n` cards in its order are spread evenly through any list, and
/// the first `n` of a smaller count are among them.
fn radical_inverse(k: u32) -> f64 {
    f64::from(k.reverse_bits()) / 4_294_967_296.0
}

/// **A tree's foliage at every level, nested** (N10): level 0 is
/// [`cards`] at `rooms[0]` to the vertex; each coarser level keeps a
/// subset of the finer level's cards, spread evenly through them and grown
/// as `cards` grows a thinned level's, so a coarser crown is the finer
/// crown with fewer, larger leaves. Every level but the last carries its
/// morph onto the next: a card the next level keeps grows to its size
/// there, and one it leaves out shrinks to its foot.
#[must_use]
pub fn nested_cards(
    skeleton: &Skeleton,
    foliage: &Foliage,
    rooms: &[u32],
    rng: &mut Rng,
) -> Vec<crate::mesh::Mesh> {
    let children = skeleton.children();
    let sites: Vec<usize> = (1..skeleton.nodes.len())
        .filter(|&i| skeleton.nodes[i].radius <= foliage.site_radius || children[i].is_empty())
        .collect();
    let per_site = match foliage.style {
        CardStyle::Cluster => foliage.per_site,
        CardStyle::AlongBranch => foliage.per_site * 2,
    };
    let wanted = sites.len() as u32 * per_site;
    if wanted == 0 || rooms.first().is_none_or(|&r| r == 0) {
        return rooms.iter().map(|_| crate::mesh::Mesh::default()).collect();
    }
    // How many cards `cards` makes at each room, and how much it grows them.
    let stride_of = |room: u32| wanted.div_ceil(room.max(1)).max(1) as usize;
    let made_at = |room: u32| {
        let stride = stride_of(room);
        (sites.len().div_ceil(stride) as u32 * per_site).min(room)
    };
    let grow_of = |room: u32| (stride_of(room) as f32).powf(0.4);
    let stride = stride_of(rooms[0]);
    let grow = grow_of(rooms[0]);
    let height = skeleton.height().max(1e-3);
    let (lo, hi) = skeleton
        .nodes
        .iter()
        .fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), n| {
            (
                [
                    lo[0].min(n.position[0]),
                    lo[1].min(n.position[1]),
                    lo[2].min(n.position[2]),
                ],
                [
                    hi[0].max(n.position[0]),
                    hi[1].max(n.position[1]),
                    hi[2].max(n.position[2]),
                ],
            )
        });
    let mut centre = lerp3(lo, hi, 0.5);
    centre[1] = lo[1] + (hi[1] - lo[1]) * 0.55;
    // Level 0's cards, drawn from the stream exactly as `cards` draws them.
    let mut laid: Vec<Card> = Vec::new();
    'sites: for (k, &i) in sites.iter().enumerate() {
        if k % stride != 0 {
            continue;
        }
        let node = &skeleton.nodes[i];
        let parent = node
            .parent
            .map_or(node.position, |p| skeleton.nodes[p].position);
        let along = normalize(sub(node.position, parent));
        for c in 0..per_site {
            if laid.len() as u32 >= rooms[0] {
                break 'sites;
            }
            let size = foliage.size * grow * rng.range(0.8, 1.2);
            let (dir, side) = match foliage.style {
                CardStyle::Cluster => {
                    let outward =
                        normalize(add(sub(node.position, centre), scale(rng.in_ball(), 0.9)));
                    let side = normalize(cross(outward, normalize(rng.in_ball())));
                    (outward, side)
                }
                CardStyle::AlongBranch => {
                    let flat = normalize_or(cross(along, [0.0, 1.0, 0.0]), perpendicular(along));
                    let side = if c % 2 == 0 {
                        flat
                    } else {
                        rotate(flat, along, 1.1)
                    };
                    (along, side)
                }
            };
            let foot = add(node.position, scale(rng.in_ball(), size * 0.1));
            let face = normalize(cross(side, dir));
            let outward = normalize(sub(foot, centre));
            let normal = normalize(add(scale(outward, 0.7), scale(face, 0.3)));
            let sway = (0.5 + 0.5 * foot[1] / height).clamp(0.0, 1.0);
            laid.push(Card {
                foot,
                dir,
                side,
                size,
                normal,
                sway,
            });
        }
    }
    // The order the coarser levels thin in, and each level's count and
    // growth over level 0's.
    let mut order: Vec<u32> = (0..laid.len() as u32).collect();
    order.sort_by(|a, b| radical_inverse(*a).total_cmp(&radical_inverse(*b)));
    let mut rank = vec![0usize; laid.len()];
    for (r, &k) in order.iter().enumerate() {
        rank[k as usize] = r;
    }
    let mut counts: Vec<usize> = Vec::with_capacity(rooms.len());
    for (l, &room) in rooms.iter().enumerate() {
        let n = if l == 0 {
            laid.len()
        } else {
            (made_at(room) as usize).min(counts[l - 1])
        };
        counts.push(n);
    }
    let growth: Vec<f32> = rooms.iter().map(|&r| grow_of(r) / grow).collect();
    let uvs = [
        foliage.cell.uv(0.0, 0.0),
        foliage.cell.uv(1.0, 0.0),
        foliage.cell.uv(1.0, 1.0),
        foliage.cell.uv(0.0, 1.0),
    ];
    (0..rooms.len())
        .map(|l| {
            let mut mesh = crate::mesh::Mesh::default();
            let mut morph = crate::mesh::Morph::default();
            let next = (l + 1 < rooms.len()).then(|| (counts[l + 1], growth[l + 1]));
            for (k, card) in laid.iter().enumerate() {
                if rank[k] >= counts[l] {
                    continue;
                }
                let size = if l == 0 {
                    card.size
                } else {
                    card.size * growth[l]
                };
                let targets = match next {
                    Some((n, g)) if rank[k] < n => card.corners(card.size * g),
                    _ => [card.foot; 4],
                };
                let base = mesh.positions.len() as u32;
                for ((p, t), uv) in card.corners(size).iter().zip(targets).zip(uvs) {
                    mesh.vertex(*p, card.normal, uv, card.sway);
                    morph.push(t, card.normal, uv, card.sway);
                }
                mesh.quad(base, base + 1, base + 2, base + 3);
            }
            if next.is_some() && !mesh.is_empty() {
                mesh.morph = Some(morph);
            }
            mesh
        })
        .collect()
}
