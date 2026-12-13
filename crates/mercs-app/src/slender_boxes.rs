//! **A slender box collider collides as it is drawn** (`RULE` 113; the
//! owner's flight of `mou1scn1`, 2026-12-06: "the collision volumes around
//! the disk itself seem to be a bit janky", and to the fix: "We'll fix it for
//! enhanced and classic").
//!
//! **Both original builds box a node of kind 0 or 1 by its vertices' world
//! box** ([`crate::turned_boxes`] has the reads): the slab test stops a shot
//! and a Mech's swept movement anywhere inside it, and the support query
//! holds a Mech up on its top. For a solid piece (a building, a tank, a
//! wall) that box is the piece. For a **slender** one it is not: the four
//! arms of `mou1scn1`'s dish (`S_1FOCLA` to `D`) are each drawn as one thin
//! sloped slab, 3.3 to 4.7 m thick, from the dish's rim up to its mount, and
//! each collides as the whole box round that slope, 12 by 182 by 217 m for
//! arm A: a wall in the open air beside the drawn arm (the owner's Mech was
//! stopped there, 40 m from it), a floor up to 215 m over its drawn top, and
//! a volume every shot through the open air under the arm stops in. The
//! slope is in the vertices, not in the node's matrix, so the own frame of
//! `RULE` 102 leaves them as they are.
//!
//! **[`SlenderBoxes::Drawn`] gives a slender piece its drawn faces as its
//! collider**: a standing kind-0 or kind-1 piece whose drawn mesh is closed
//! and whose convex hull fills less than [`SLENDER_SHARE`] of its box
//! ([`selects`]) stops a shot and a Mech by its own triangles, wound out of
//! the mesh, under its world box as the root the descent starts from (the
//! form `RULE` 102's own frame and a kind-5 sheet take), and holds a Mech up
//! by its upward triangles. Nothing else about the piece changes: its sphere,
//! its world box, its key and category, its hit points. Every other piece is
//! left exactly as it was; a box a path task moves keeps its world box.
//!
//! The predicate came from the census of every kind-0 and kind-1 box
//! collider in the 108 scenes (`mercs-session`'s `slender_boxes` test, ADR
//! 0234): see [`SLENDER_SHARE`] for where it falls.
//!
//! **A piece the slender pieces carry collides as it is drawn too** (the
//! rule's second step; the owner, 2026-12-06, of the dish's mount
//! `S_1FOCAL`, whose box stands up to 72 m over its drawn top 230 m over
//! the bowl: "Change it too"): a standing boxed piece whose closed mesh
//! encloses a volume, that a selected slender piece's drawn corner reaches
//! ([`CARRY_REACH`]) and that rests on neither the ground nor any other
//! collider ([`rest`], [`carried`]). The census selects the mount and
//! nothing else; it takes the same collider, by the same form.

use mercs_sim::movement::Vector3;

/// **How a standing slender box collider is measured.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SlenderBoxes {
    /// Both original builds': the world box of its vertices, for shots, a
    /// Mech's movement and the support alike. Every recording made before
    /// `RULE` 113, and the soak and the harnesses.
    #[default]
    Boxed,
    /// The departure, both columns': a piece [`selects`] collides as its
    /// drawn triangles and is stood on by its upward ones.
    Drawn,
}

/// **The share of its box a piece's convex hull must fill less than to be
/// slender.** The census of the 108 scenes' 1,992 kind-0 and kind-1 box
/// colliders (ADR 0234) puts the dish's four arms at 0.005 (B and D, which
/// run across both ground axes), 0.021 (A) and 0.028 (C); the next closed
/// piece with a volume is `buz1scn1`'s four `S_1GRLG` at 0.054, boxes 3.3 m
/// across that no Mech fits beside, then `gra1scn1`'s boats at 0.14 and
/// 0.24 and the dish's mount at 0.41. The threshold sits between 0.028 and
/// 0.054, where the arms are in and nothing else is.
pub const SLENDER_SHARE: f64 = 0.04;

/// The cells along each side of the raster [`measure`] takes a box's free
/// gaps from.
const GAP_CELLS: usize = 32;

/// Vertices closer than this, in world units, are one vertex: a centimetre.
const WELD: f32 = 1.0;

/// **What a piece's drawn mesh fills of its box.**
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// The box of its vertices (the collider both builds test).
    pub min: Vector3,
    pub max: Vector3,
    /// The convex hull of its vertices, in cubic world units.
    pub hull_volume: f64,
    /// Every edge of its welded triangles met by exactly two of them, once
    /// each way: a closed surface consistently wound.
    pub closed: bool,
    /// The volume it encloses, signed by its winding (positive when its
    /// triangles wind out), when [`Self::closed`]; zero otherwise.
    pub enclosed_volume: f64,
    /// The largest free gap between each face of the box and the drawn mesh,
    /// in world units, along the axis that face is across: `-x`, `+x`,
    /// `-y` (the box's floor up to the mesh's underside), `+y` (the box's
    /// top down to the drawn top), `-z`, `+z`. A cell of the raster the mesh
    /// does not cover is free across the whole box.
    pub gaps: [f32; 6],
    /// The share of the box's footprint (its `x`, `z` raster) the drawn mesh
    /// covers seen from above.
    pub covered: f64,
}

impl Shape {
    /// The box's volume, in cubic world units.
    #[must_use]
    pub fn box_volume(&self) -> f64 {
        f64::from(self.max.x - self.min.x)
            * f64::from(self.max.y - self.min.y)
            * f64::from(self.max.z - self.min.z)
    }

    /// The share of the box its convex hull fills, 0 to 1 (1 for a box with
    /// no volume).
    #[must_use]
    pub fn hull_share(&self) -> f64 {
        let volume = self.box_volume();
        if volume <= 0.0 {
            return 1.0;
        }
        (self.hull_volume / volume).clamp(0.0, 1.0)
    }
}

/// **Whether a piece collides as it is drawn** under [`SlenderBoxes::Drawn`]:
/// its mesh is closed (so its triangles, wound out, stop a shot and a Mech
/// from every side and hold one up from above alone), and its convex hull
/// fills less than [`SLENDER_SHARE`] of its box.
#[must_use]
pub fn selects(shape: &Shape) -> bool {
    shape.closed && shape.enclosed_volume != 0.0 && shape.hull_share() < SLENDER_SHARE
}

/// **A piece's drawn triangles measured against its box**, or `None` for a
/// piece with no triangles.
#[must_use]
pub fn measure(triangles: &[[Vector3; 3]]) -> Option<Shape> {
    let first = triangles.first()?[0];
    let (mut min, mut max) = (first, first);
    for corner in triangles.iter().flatten() {
        min.x = min.x.min(corner.x);
        min.y = min.y.min(corner.y);
        min.z = min.z.min(corner.z);
        max.x = max.x.max(corner.x);
        max.y = max.y.max(corner.y);
        max.z = max.z.max(corner.z);
    }
    let (points, welded) = weld(triangles);
    let hull_volume = hull_volume(&points);
    let closed = is_closed(&welded);
    let enclosed_volume = if closed {
        signed_volume(&points, &welded)
    } else {
        0.0
    };
    let mut gaps = [0.0f32; 6];
    let mut covered = 0.0;
    for axis in 0..3 {
        let (low, high, share) = free_gaps(triangles, axis, min, max);
        gaps[axis * 2] = low;
        gaps[axis * 2 + 1] = high;
        if axis == 1 {
            covered = share;
        }
    }
    Some(Shape {
        min,
        max,
        hull_volume,
        closed,
        enclosed_volume,
        gaps,
        covered,
    })
}

/// **The collider of a piece [`selects`]**: its triangles, each wound out of
/// the mesh (all turned over when the mesh winds in), so the shot test,
/// which culls a face whose normal does not oppose the segment
/// (`mercs_sim::projectiles`), meets each from outside. Degenerate ones
/// (two corners welded together) are left out.
#[must_use]
pub fn collider(triangles: &[[Vector3; 3]], shape: &Shape) -> Vec<[Vector3; 3]> {
    let inward = shape.enclosed_volume < 0.0;
    triangles
        .iter()
        .filter(|t| {
            let q = t.map(quantise);
            q[0] != q[1] && q[1] != q[2] && q[0] != q[2]
        })
        .map(|t| if inward { [t[0], t[2], t[1]] } else { *t })
        .collect()
}

/// The triangles of a collider [`collider`] gave that hold a Mech up: those
/// whose winding normal points up (the support takes a polygon only from
/// above, W15).
#[must_use]
pub fn upward(collider: &[[Vector3; 3]]) -> Vec<[Vector3; 3]> {
    collider
        .iter()
        .copied()
        .filter(|[a, b, c]| (b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z) > 0.0)
        .collect()
}

/// **How near a selected slender piece's drawn corner must come to another
/// piece's box for that piece to be carried by it**, and how near another
/// collider must come to the box to hold it up: a metre, in world units.
/// The census (ADR 0234): the arms' upper corners lie inside the mount's
/// box (0 m); the nearest any other piece comes to an arm's corner is the
/// arms' own boxes (18.9 m and more) and the station `S_1HPGHQ` (22.0 m).
pub const CARRY_REACH: f32 = 100.0;

/// **What a box collider rests on** (`RULE` 113's second step: a piece the
/// slender pieces carry).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rest {
    /// The nearest a selected slender piece's drawn corner comes to the box,
    /// in world units (zero inside it); `None` with no slender piece.
    pub reach: Option<f32>,
    /// The first other collider (by its scenery index), not a slender
    /// piece, that comes within [`CARRY_REACH`] of the box and reaches down
    /// to its floor (within [`CARRY_REACH`] over it, or below): the
    /// terrain, or a piece it could rest on. `None` when nothing does.
    pub under: Option<usize>,
    /// Whether its floor is within [`CARRY_REACH`] of the ground plane
    /// (`mercs_sim::support::GROUND_PLANE`, the support's floor where
    /// nothing else is), or under it.
    pub grounded: bool,
}

/// **Whether a piece is carried by the slender pieces alone**: a selected
/// slender piece's drawn corner within [`CARRY_REACH`] of its box, and
/// neither the ground nor another collider under it (it rests on nothing
/// but slender pieces).
#[must_use]
pub fn carried(rest: &Rest) -> bool {
    rest.reach.is_some_and(|d| d <= CARRY_REACH) && rest.under.is_none() && !rest.grounded
}

/// **What scenery piece `index`'s box rests on**: the reach of the slender
/// pieces `slender` (scenery indices whose polygons are their drawn
/// triangles) to its box, the first other collider under it, and the
/// ground plane. A collider is under the box when it comes within
/// [`CARRY_REACH`] of it and reaches down to its floor: a box collider by
/// its box's floor, a polygon collider by a triangle that meets the box so
/// widened and has a corner no higher than [`CARRY_REACH`] over the floor.
#[must_use]
pub fn rest(
    index: usize,
    scenery: &[mercs_sim::projectiles::Target],
    polygons: &[[Vector3; 3]],
    slender: &[usize],
) -> Rest {
    let Some(piece) = scenery.get(index) else {
        return Rest {
            reach: None,
            under: None,
            grounded: false,
        };
    };
    let (min, max) = (piece.min, piece.max);
    let faces_of = |t: &mercs_sim::projectiles::Target| -> &[[Vector3; 3]] {
        t.polygons
            .and_then(|r| {
                let start = r.start as usize;
                polygons.get(start..start + r.count as usize)
            })
            .unwrap_or(&[])
    };
    let mut reach: Option<f32> = None;
    for &s in slender {
        if s == index {
            continue;
        }
        let Some(target) = scenery.get(s) else {
            continue;
        };
        for corner in faces_of(target).iter().flatten() {
            let d = box_distance(*corner, min, max);
            reach = Some(reach.map_or(d, |r| r.min(d)));
        }
    }
    let grow = CARRY_REACH;
    let (wmin, wmax) = (
        Vector3 {
            x: min.x - grow,
            y: min.y - grow,
            z: min.z - grow,
        },
        Vector3 {
            x: max.x + grow,
            y: max.y + grow,
            z: max.z + grow,
        },
    );
    let overlaps = |lo: Vector3, hi: Vector3| {
        lo.x <= wmax.x
            && hi.x >= wmin.x
            && lo.y <= wmax.y
            && hi.y >= wmin.y
            && lo.z <= wmax.z
            && hi.z >= wmin.z
    };
    let floor = min.y + CARRY_REACH;
    let under = scenery.iter().enumerate().position(|(j, t)| {
        if j == index || slender.contains(&j) || !overlaps(t.min, t.max) {
            return false;
        }
        match t.polygons {
            None => t.min.y <= floor,
            Some(_) => faces_of(t)
                .iter()
                .any(|tri| tri.iter().any(|c| c.y <= floor) && triangle_meets_box(tri, wmin, wmax)),
        }
    });
    Rest {
        reach,
        under,
        grounded: min.y <= mercs_sim::support::GROUND_PLANE + CARRY_REACH,
    }
}

/// The distance from `p` to the box `min`..`max`, zero inside it.
fn box_distance(p: Vector3, min: Vector3, max: Vector3) -> f32 {
    let d = |v: f32, lo: f32, hi: f32| (lo - v).max(0.0).max(v - hi);
    let (dx, dy, dz) = (
        d(p.x, min.x, max.x),
        d(p.y, min.y, max.y),
        d(p.z, min.z, max.z),
    );
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// **Whether a triangle meets the box `min`..`max`** (the separating axis
/// test: the box's three axes, the triangle's normal and the nine crosses
/// of their edges).
#[must_use]
pub fn triangle_meets_box(triangle: &[Vector3; 3], min: Vector3, max: Vector3) -> bool {
    let centre = [
        (f64::from(min.x) + f64::from(max.x)) / 2.0,
        (f64::from(min.y) + f64::from(max.y)) / 2.0,
        (f64::from(min.z) + f64::from(max.z)) / 2.0,
    ];
    let half = [
        (f64::from(max.x) - f64::from(min.x)) / 2.0,
        (f64::from(max.y) - f64::from(min.y)) / 2.0,
        (f64::from(max.z) - f64::from(min.z)) / 2.0,
    ];
    let v = triangle.map(|p| sub([f64::from(p.x), f64::from(p.y), f64::from(p.z)], centre));
    let edges = [sub(v[1], v[0]), sub(v[2], v[1]), sub(v[0], v[2])];
    let separates = |axis: [f64; 3]| {
        if dot(axis, axis) <= 1e-18 {
            return false;
        }
        let p = v.map(|c| dot(c, axis));
        let r = half[0] * axis[0].abs() + half[1] * axis[1].abs() + half[2] * axis[2].abs();
        p.iter().copied().fold(f64::MAX, f64::min) > r
            || p.iter().copied().fold(f64::MIN, f64::max) < -r
    };
    let units = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    if units.iter().any(|&u| separates(u)) {
        return false;
    }
    if separates(cross(edges[0], edges[1])) {
        return false;
    }
    !units
        .iter()
        .any(|&u| edges.iter().any(|&e| separates(cross(u, e))))
}

pub(crate) fn quantise(p: Vector3) -> (i64, i64, i64) {
    let q = |v: f32| (f64::from(v) / f64::from(WELD)).round() as i64;
    (q(p.x), q(p.y), q(p.z))
}

/// The distinct corners (welded at [`WELD`]) and each triangle by them.
pub(crate) fn weld(triangles: &[[Vector3; 3]]) -> (Vec<[f64; 3]>, Vec<[usize; 3]>) {
    let mut index: std::collections::HashMap<(i64, i64, i64), usize> =
        std::collections::HashMap::new();
    let mut points = Vec::new();
    let mut welded = Vec::with_capacity(triangles.len());
    for triangle in triangles {
        let corners = triangle.map(|p| {
            *index.entry(quantise(p)).or_insert_with(|| {
                points.push([f64::from(p.x), f64::from(p.y), f64::from(p.z)]);
                points.len() - 1
            })
        });
        welded.push(corners);
    }
    (points, welded)
}

/// Whether every edge of the non-degenerate triangles is met once each way.
fn is_closed(welded: &[[usize; 3]]) -> bool {
    let mut edges: std::collections::HashMap<(usize, usize), u32> =
        std::collections::HashMap::new();
    let mut any = false;
    for &[a, b, c] in welded {
        if a == b || b == c || a == c {
            continue;
        }
        any = true;
        for edge in [(a, b), (b, c), (c, a)] {
            *edges.entry(edge).or_insert(0) += 1;
        }
    }
    any && edges
        .iter()
        .all(|(&(a, b), &count)| count == 1 && edges.get(&(b, a)) == Some(&1))
}

/// The volume a closed mesh encloses, positive when it winds out.
fn signed_volume(points: &[[f64; 3]], welded: &[[usize; 3]]) -> f64 {
    let o = points.first().copied().unwrap_or([0.0; 3]);
    let mut six = 0.0;
    for &[a, b, c] in welded {
        if a == b || b == c || a == c {
            continue;
        }
        six += det(sub(points[a], o), sub(points[b], o), sub(points[c], o));
    }
    six / 6.0
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn det(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    dot(a, cross(b, c))
}

/// **The convex hull of a piece's drawn triangles**, as the planes of its
/// faces: what the census asks whether a point is inside of.
#[derive(Debug, Clone, PartialEq)]
pub struct Hull {
    planes: Vec<([f64; 3], f64)>,
}

impl Hull {
    /// The hull of `triangles`' corners, or `None` when they lie in a plane.
    #[must_use]
    pub fn of(triangles: &[[Vector3; 3]]) -> Option<Self> {
        let (points, _) = weld(triangles);
        let (_, planes, _) = hull(&points)?;
        Some(Self { planes })
    }

    /// Whether `p` is inside the hull or within [`WELD`] of it.
    #[must_use]
    pub fn contains(&self, p: Vector3) -> bool {
        let q = [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
        self.planes
            .iter()
            .all(|(n, d)| dot(*n, q) - d <= f64::from(WELD))
    }
}

/// **The volume of the convex hull of `points`**, zero for points that lie
/// in a plane.
fn hull_volume(points: &[[f64; 3]]) -> f64 {
    let Some((faces, _, inside)) = hull(points) else {
        return 0.0;
    };
    faces
        .iter()
        .map(|&[a, b, c]| {
            det(
                sub(points[a], inside),
                sub(points[b], inside),
                sub(points[c], inside),
            ) / 6.0
        })
        .sum::<f64>()
        .abs()
}

/// A hull's faces (corner indices, wound out), their planes (unit normal
/// out and offset) and a point inside it.
type HullFaces = (Vec<[usize; 3]>, Vec<([f64; 3], f64)>, [f64; 3]);

/// **The convex hull of `points`** (an incremental hull: each point outside
/// the hull so far replaces the faces it sees by a fan from their horizon),
/// or `None` for points that lie in a plane.
fn hull(points: &[[f64; 3]]) -> Option<HullFaces> {
    if points.len() < 4 {
        return None;
    }
    let mut extent = 0.0f64;
    for axis in 0..3 {
        let (lo, hi) = points.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
            (lo.min(p[axis]), hi.max(p[axis]))
        });
        extent = extent.max(hi - lo);
    }
    let eps = extent.max(1.0) * 1e-9;
    let length = |v: [f64; 3]| dot(v, v).sqrt();
    // The first simplex: the lowest-x point, the farthest from it, the
    // farthest from their line, the farthest from their plane.
    let i0 = (0..points.len())
        .min_by(|&a, &b| points[a][0].total_cmp(&points[b][0]))
        .unwrap_or(0);
    let farthest = |score: &dyn Fn(usize) -> f64| {
        (0..points.len())
            .max_by(|&a, &b| score(a).total_cmp(&score(b)))
            .unwrap_or(0)
    };
    let i1 = farthest(&|i| length(sub(points[i], points[i0])));
    let line = sub(points[i1], points[i0]);
    if length(line) <= eps {
        return None;
    }
    let i2 = farthest(&|i| length(cross(line, sub(points[i], points[i0]))));
    let normal = cross(line, sub(points[i2], points[i0]));
    if length(normal) <= eps * length(line) {
        return None;
    }
    let i3 = farthest(&|i| dot(normal, sub(points[i], points[i0])).abs());
    if dot(normal, sub(points[i3], points[i0])).abs() <= eps * length(normal) {
        return None;
    }
    let simplex = [i0, i1, i2, i3];
    let inside = {
        let mut c = [0.0; 3];
        for &i in &simplex {
            for k in 0..3 {
                c[k] += points[i][k] / 4.0;
            }
        }
        c
    };
    // A face's plane: its unit normal and offset, the normal out of the hull.
    let plane = |f: [usize; 3]| {
        let n = cross(
            sub(points[f[1]], points[f[0]]),
            sub(points[f[2]], points[f[0]]),
        );
        let l = length(n).max(f64::MIN_POSITIVE);
        let n = [n[0] / l, n[1] / l, n[2] / l];
        (n, dot(n, points[f[0]]))
    };
    let mut faces: Vec<[usize; 3]> = Vec::new();
    for f in [[i0, i1, i2], [i0, i1, i3], [i0, i2, i3], [i1, i2, i3]] {
        let (n, d) = plane(f);
        faces.push(if dot(n, inside) - d > 0.0 {
            [f[0], f[2], f[1]]
        } else {
            f
        });
    }
    let mut planes: Vec<([f64; 3], f64)> = faces.iter().map(|&f| plane(f)).collect();
    for (p, &point) in points.iter().enumerate() {
        if simplex.contains(&p) {
            continue;
        }
        let visible: Vec<usize> = (0..faces.len())
            .filter(|&f| dot(planes[f].0, point) - planes[f].1 > eps)
            .collect();
        if visible.is_empty() {
            continue;
        }
        let mut edges = std::collections::HashSet::new();
        for &f in &visible {
            let [a, b, c] = faces[f];
            edges.insert((a, b));
            edges.insert((b, c));
            edges.insert((c, a));
        }
        let horizon: Vec<(usize, usize)> = edges
            .iter()
            .copied()
            .filter(|&(a, b)| !edges.contains(&(b, a)))
            .collect();
        let mut keep = vec![true; faces.len()];
        for &f in &visible {
            keep[f] = false;
        }
        let mut kept_faces = Vec::with_capacity(faces.len() + horizon.len());
        let mut kept_planes = Vec::with_capacity(faces.len() + horizon.len());
        for (f, keep) in keep.iter().enumerate() {
            if *keep {
                kept_faces.push(faces[f]);
                kept_planes.push(planes[f]);
            }
        }
        for (a, b) in horizon {
            let face = [a, b, p];
            kept_faces.push(face);
            kept_planes.push(plane(face));
        }
        faces = kept_faces;
        planes = kept_planes;
    }
    Some((faces, planes, inside))
}

/// **The largest free gaps across the box along `axis`**: the mesh rastered
/// on a [`GAP_CELLS`]-square grid over the box's two other axes, each cell's
/// nearest and farthest drawn point along `axis` at its centre, and the
/// greatest distance from the box's low face to a cell's nearest point and
/// from a cell's farthest to the box's high face (the whole box's extent
/// where nothing is drawn across the cell); and the share of cells covered.
fn free_gaps(
    triangles: &[[Vector3; 3]],
    axis: usize,
    min: Vector3,
    max: Vector3,
) -> (f32, f32, f64) {
    let get = |p: &Vector3, k: usize| match k {
        0 => p.x,
        1 => p.y,
        _ => p.z,
    };
    let (u, v) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let (u0, u1) = (get(&min, u), get(&max, u));
    let (v0, v1) = (get(&min, v), get(&max, v));
    let (a0, a1) = (get(&min, axis), get(&max, axis));
    let n = GAP_CELLS;
    let du = (u1 - u0) / n as f32;
    let dv = (v1 - v0) / n as f32;
    let mut low = vec![f32::MAX; n * n];
    let mut high = vec![f32::MIN; n * n];
    for t in triangles {
        let (pu, pv, pa) = (
            t.map(|p| get(&p, u)),
            t.map(|p| get(&p, v)),
            t.map(|p| get(&p, axis)),
        );
        let area = (pu[1] - pu[0]) * (pv[2] - pv[0]) - (pu[2] - pu[0]) * (pv[1] - pv[0]);
        if area.abs() <= f32::EPSILON {
            continue;
        }
        let cell = |value: f32, origin: f32, step: f32| -> isize {
            if step <= 0.0 {
                0
            } else {
                ((value - origin) / step - 0.5).floor() as isize
            }
        };
        let (umin, umax) = (
            pu.iter().copied().fold(f32::MAX, f32::min),
            pu.iter().copied().fold(f32::MIN, f32::max),
        );
        let (vmin, vmax) = (
            pv.iter().copied().fold(f32::MAX, f32::min),
            pv.iter().copied().fold(f32::MIN, f32::max),
        );
        let clamp = |c: isize| c.clamp(0, n as isize - 1) as usize;
        for i in clamp(cell(umin, u0, du))..=clamp(cell(umax, u0, du) + 1) {
            for j in clamp(cell(vmin, v0, dv))..=clamp(cell(vmax, v0, dv) + 1) {
                let cu = u0 + (i as f32 + 0.5) * du;
                let cv = v0 + (j as f32 + 0.5) * dv;
                let w0 = ((pu[1] - cu) * (pv[2] - cv) - (pu[2] - cu) * (pv[1] - cv)) / area;
                let w1 = ((pu[2] - cu) * (pv[0] - cv) - (pu[0] - cu) * (pv[2] - cv)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let along = w0 * pa[0] + w1 * pa[1] + w2 * pa[2];
                let k = i * n + j;
                low[k] = low[k].min(along);
                high[k] = high[k].max(along);
            }
        }
    }
    let (mut gap_low, mut gap_high, mut hit) = (0.0f32, 0.0f32, 0usize);
    for k in 0..n * n {
        if low[k] > high[k] {
            gap_low = gap_low.max(a1 - a0);
            gap_high = gap_high.max(a1 - a0);
        } else {
            hit += 1;
            gap_low = gap_low.max((low[k] - a0).max(0.0));
            gap_high = gap_high.max((a1 - high[k]).max(0.0));
        }
    }
    (gap_low, gap_high, hit as f64 / (n * n) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// The twelve triangles of the hexahedron on `corners` (corner `i`
    /// takes the high end of axis `k` where bit `k` is set), wound out.
    fn hexahedron(corners: [Vector3; 8]) -> Vec<[Vector3; 3]> {
        let mut out = Vec::new();
        for (quad, flip) in [
            ([0, 4, 6, 2], false),
            ([1, 3, 7, 5], false),
            ([0, 1, 5, 4], false),
            ([2, 6, 7, 3], false),
            ([0, 2, 3, 1], false),
            ([4, 5, 7, 6], false),
        ] {
            let [a, b, c, d] = quad.map(|i: usize| corners[i]);
            let pair = [[a, b, c], [a, c, d]];
            for t in pair {
                out.push(if flip { [t[0], t[2], t[1]] } else { t });
            }
        }
        out
    }

    /// An axis box from `lo` to `hi`, wound out.
    fn cube(lo: Vector3, hi: Vector3) -> Vec<[Vector3; 3]> {
        hexahedron(std::array::from_fn(|i| {
            p(
                if i & 1 != 0 { hi.x } else { lo.x },
                if i & 2 != 0 { hi.y } else { lo.y },
                if i & 4 != 0 { hi.z } else { lo.z },
            )
        }))
    }

    /// **Arm A as the census measured it**: a slab 12 m wide and 4.7 m
    /// thick, sloped from the rim (y 347.6 m at z -243 m) up to the mount
    /// (y 564.2 m at z -428 m), in world units.
    pub(crate) fn arm_a() -> Vec<[Vector3; 3]> {
        sloped_slab(470.0)
    }

    /// Arm A's slope with its slab `thick` world units deep (vertically).
    fn sloped_slab(thick: f32) -> Vec<[Vector3; 3]> {
        let (x0, x1) = (33_018.0, 34_218.0);
        let (z_rim, z_mount) = (-24_319.0, -42_785.0);
        let (y_rim, y_mount) = (34_758.0, 55_951.0);
        hexahedron(std::array::from_fn(|i| {
            let x = if i & 1 != 0 { x1 } else { x0 };
            let high_end = i & 2 != 0;
            let top = i & 4 != 0;
            let (y, z) = if high_end {
                (y_mount, z_mount)
            } else {
                (y_rim, z_rim)
            };
            p(x, if top { y + thick } else { y }, z)
        }))
    }

    #[test]
    fn a_solid_box_is_not_slender() {
        let shape = measure(&cube(p(0.0, 0.0, 0.0), p(1_000.0, 2_000.0, 3_000.0))).expect("drawn");
        assert!(shape.closed);
        assert!(
            (shape.hull_share() - 1.0).abs() < 1e-6,
            "{}",
            shape.hull_share()
        );
        assert!(shape.enclosed_volume > 0.0, "wound out");
        assert!(!selects(&shape));
        assert!(shape.gaps.iter().all(|g| *g < 1.0), "{:?}", shape.gaps);
        assert!((shape.covered - 1.0).abs() < 1e-9);
    }

    /// **The arm is slender**: its hull is the slab, about 2 per cent of its
    /// box; its box's top stands over 200 m above its drawn top at the rim.
    #[test]
    fn the_dish_arm_is_slender() {
        let shape = measure(&arm_a()).expect("drawn");
        assert!(shape.closed);
        let share = shape.hull_share();
        assert!(share > 0.01 && share < 0.03, "{share}");
        assert!(selects(&shape));
        assert!(shape.gaps[3] > 20_000.0, "top gap {:?}", shape.gaps);
        assert!(shape.gaps[2] > 20_000.0, "bottom gap {:?}", shape.gaps);
    }

    /// **The census's edges**: the arms' leanest (C, 0.028) is in; a slab
    /// as lean as `buz1scn1`'s `S_1GRLG` (0.054) is not; a closed flat pane
    /// (`sig1scn1`'s `S_BAPGLS`, a sheet drawn both ways) has no volume and
    /// is not; an open sheet is not.
    #[test]
    fn the_threshold_sits_in_the_census_gap() {
        // Vertical thickness for a share s of a slope 21,193 units high:
        // s = t / (21,193 + t).
        let at = |share: f32| share * 21_193.0 / (1.0 - share);
        for (share, selected) in [
            (0.0279f32, true),
            (0.039, true),
            (0.041, false),
            (0.0543, false),
        ] {
            let shape = measure(&sloped_slab(at(share))).expect("drawn");
            assert!(
                (shape.hull_share() - f64::from(share)).abs() < 2e-3,
                "{share}: {}",
                shape.hull_share()
            );
            assert_eq!(selects(&shape), selected, "{share}");
        }
        let (a, b, c, d) = (
            p(0.0, 0.0, 0.0),
            p(1_520.0, 0.0, 170.0),
            p(1_520.0, 300.0, 170.0),
            p(0.0, 300.0, 0.0),
        );
        let pane = vec![[a, b, c], [a, c, d], [a, c, b], [a, d, c]];
        let shape = measure(&pane).expect("drawn");
        assert!(shape.hull_share() < 1e-6);
        assert!(!selects(&shape), "a flat pane is not slender");
    }

    /// **A mesh wound in is turned over**, so its collider winds out and its
    /// top holds a Mech up.
    #[test]
    fn a_mesh_wound_in_is_turned_out() {
        let inward: Vec<_> = arm_a().iter().map(|t| [t[0], t[2], t[1]]).collect();
        let shape = measure(&inward).expect("drawn");
        assert!(shape.closed && shape.enclosed_volume < 0.0);
        let faces = collider(&inward, &shape);
        assert_eq!(faces.len(), 12);
        let out = measure(&faces).expect("drawn");
        assert!(out.enclosed_volume > 0.0);
        let up = upward(&faces);
        assert_eq!(up.len(), 2, "the slab's top");
        assert!(up.iter().flatten().all(|c| {
            let rim = c.z > -30_000.0;
            c.y > if rim {
                34_758.0 + 400.0
            } else {
                55_951.0 + 400.0
            }
        }));
    }

    /// **An open mesh is never selected**, however little it fills: a lone
    /// sloped sheet has no inside to wind out of.
    #[test]
    fn an_open_mesh_is_not_selected() {
        let mut sheet = arm_a();
        sheet.truncate(10);
        let shape = measure(&sheet).expect("drawn");
        assert!(!shape.closed);
        assert!(!selects(&shape));
    }

    /// **The separating axis test**: a triangle through the box meets it,
    /// one beside it, one over a corner only by its plane's box, and one
    /// across a box's edge only by an edge's cross do not.
    #[test]
    fn a_triangle_meets_a_box() {
        let (lo, hi) = (p(0.0, 0.0, 0.0), p(100.0, 100.0, 100.0));
        let through = [
            p(-50.0, 50.0, -50.0),
            p(150.0, 50.0, -50.0),
            p(50.0, 50.0, 150.0),
        ];
        assert!(triangle_meets_box(&through, lo, hi));
        let beside = [
            p(110.0, 0.0, 0.0),
            p(200.0, 0.0, 0.0),
            p(150.0, 100.0, 50.0),
        ];
        assert!(!triangle_meets_box(&beside, lo, hi));
        // Its box overlaps the cube's, its plane x + y + z = 320 passes
        // clear of the corner (300).
        let off_corner = [p(320.0, 0.0, 0.0), p(0.0, 320.0, 0.0), p(0.0, 0.0, 320.0)];
        assert!(!triangle_meets_box(&off_corner, lo, hi));
        let at_corner = [p(280.0, 0.0, 0.0), p(0.0, 280.0, 0.0), p(0.0, 0.0, 280.0)];
        assert!(triangle_meets_box(&at_corner, lo, hi));
        let inside = [
            p(10.0, 10.0, 10.0),
            p(20.0, 10.0, 10.0),
            p(10.0, 20.0, 10.0),
        ];
        assert!(triangle_meets_box(&inside, lo, hi));
    }

    fn target(
        lo: Vector3,
        hi: Vector3,
        polygons: Option<(u32, u32)>,
    ) -> mercs_sim::projectiles::Target {
        mercs_sim::projectiles::Target {
            polygons: polygons
                .map(|(start, count)| mercs_sim::projectiles::PolygonRange { start, count }),
            ..mercs_sim::projectiles::Target::boxed(
                0,
                p(
                    (lo.x + hi.x) / 2.0,
                    (lo.y + hi.y) / 2.0,
                    (lo.z + hi.z) / 2.0,
                ),
                p(
                    (hi.x - lo.x) / 2.0,
                    (hi.y - lo.y) / 2.0,
                    (hi.z - lo.z) / 2.0,
                ),
            )
        }
    }

    /// **A mount on a slender arm, over the ground**: carried while it
    /// rests on nothing but the arm; not once the ground, or a box under
    /// it, reaches it, nor when the arm stops short of it; a box on its top
    /// does not hold it up.
    #[test]
    fn a_piece_the_arm_carries() {
        // The arm: a slab from the ground (y 0) up to the mount's floor
        // (y 10,000), the mount a box over it.
        let arm = cube(p(0.0, 0.0, 0.0), p(200.0, 10_000.0, 200.0));
        let ground = vec![[
            p(-50_000.0, 0.0, -50_000.0),
            p(50_000.0, 0.0, 50_000.0),
            p(50_000.0, 0.0, -50_000.0),
        ]];
        let mut polygons = arm.clone();
        polygons.extend(ground);
        let mount = target(p(-500.0, 10_000.0, -500.0), p(700.0, 11_000.0, 700.0), None);
        let arm_t = target(p(0.0, 0.0, 0.0), p(200.0, 10_000.0, 200.0), Some((0, 12)));
        let ground_t = target(
            p(-50_000.0, 0.0, -50_000.0),
            p(50_000.0, 0.0, 50_000.0),
            Some((12, 1)),
        );
        let on_top = target(p(0.0, 11_000.0, 0.0), p(100.0, 11_500.0, 100.0), None);
        let scenery = vec![mount, arm_t, ground_t, on_top];
        let r = rest(0, &scenery, &polygons, &[1]);
        assert_eq!(r.reach, Some(0.0));
        assert_eq!(
            r.under, None,
            "the ground is 100 m down; the box on top holds nothing up"
        );
        assert!(!r.grounded);
        assert!(carried(&r));
        // No slender piece: nothing carries it.
        let r = rest(0, &scenery, &polygons, &[]);
        assert_eq!(r.reach, None);
        assert_eq!(r.under, Some(1), "the arm is then a collider under it");
        assert!(!carried(&r));
        // A box under it, standing on the ground.
        let mut with_post = scenery.clone();
        with_post.push(target(
            p(400.0, 0.0, 400.0),
            p(600.0, 10_050.0, 600.0),
            None,
        ));
        let r = rest(0, &with_post, &polygons, &[1]);
        assert_eq!(r.under, Some(4));
        assert!(!carried(&r));
        // Low enough that the ground reaches it.
        let low = target(p(-500.0, 50.0, -500.0), p(700.0, 1_000.0, 700.0), None);
        let r = rest(0, &[low, arm_t, ground_t], &polygons, &[1]);
        assert_eq!(r.under, Some(2), "the terrain");
        assert!(r.grounded, "half a metre over the ground plane");
        assert!(!carried(&r));
        // The arm 2 m short of it.
        let high = target(p(-500.0, 10_200.0, -500.0), p(700.0, 11_000.0, 700.0), None);
        let r = rest(0, &[high, arm_t, ground_t], &polygons, &[1]);
        assert!((r.reach.expect("an arm") - 200.0).abs() < 1e-3);
        assert!(!carried(&r));
    }

    /// **The hull of a pyramid** is a third of its box; of points in a plane,
    /// nothing.
    #[test]
    fn the_hull_measures_volume() {
        let pyramid = [
            [0.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            [0.0, 0.0, 100.0],
            [100.0, 0.0, 100.0],
            [50.0, 100.0, 50.0],
            [50.0, 50.0, 50.0],
            [20.0, 10.0, 30.0],
        ];
        let v = hull_volume(&pyramid);
        assert!((v - 1_000_000.0 / 3.0).abs() < 1.0, "{v}");
        let flat = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
        ];
        assert!(hull_volume(&flat).abs() < 1e-9);
    }
}
