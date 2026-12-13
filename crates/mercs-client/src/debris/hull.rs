//! **A hit on a Mech's hull drawn on the hull** (ADR 0239's fourth part;
//! `MERCS_IMPACT_HULL`; Enhanced, presentation only).
//!
//! The simulation strikes a Mech by one box round its whole model, turned by
//! its heading and boxed again, so an impact's place is where the shot
//! entered that box: a metre or three in front of the drawn hull, and on 17
//! to 60 per cent of the lines through it no drawn face at all. The impact
//! carries no normal. Here the shot's line is cast against the struck
//! actor's **drawn, posed** triangles (a remade Mech's parts by their rows,
//! an archive body's faces as `push_actor` places them): the first face met
//! gives the effect its place and its normal ([`How::Ray`]). A line that
//! meets no drawn face is drawn at the nearest point of the hull to the line
//! where that lies within [`NEAR`] ([`How::Near`]), else where it was
//! ([`How::Far`]); both face back along the shot. A part's triangles are
//! held in a bounding-volume tree in the part's own frame ([`Tree`], built
//! once a chassis at load); the line is taken into that frame by the part's
//! pose. At most [`MAX_CASTS`] casts a step; the rest stay where the
//! simulation put them, facing back along the shot ([`How::Capped`]).

use std::sync::{Mutex, OnceLock};

/// The lever: `off` draws a hit on a hull as before (in front of it, about
/// the world's up).
pub const LEVER: &str = "MERCS_IMPACT_HULL";
/// `MERCS_IMPACT_HULL_TRACE=1`: each step with a hit on an actor, the
/// answers by kind and the time they took, and the totals so far.
pub const TRACE_LEVER: &str = "MERCS_IMPACT_HULL_TRACE";
/// How near the hull a line that meets no drawn face may pass for its
/// effect to be moved onto the hull (world units: a metre and a half).
pub const NEAR: f64 = 150.0;
/// The most casts a step.
pub const MAX_CASTS: usize = 32;
/// The most triangles a line that meets no drawn face tries for its first
/// graze ([`How::Near`]); past them, where the simulation put it
/// ([`How::Far`]).
pub const NEAR_TRIES: usize = 256;
/// The most triangles a tree's leaf holds.
const LEAF: usize = 6;

/// Whether hits on a hull are drawn on it: not [`LEVER`]`=off`. Said once.
#[must_use]
pub fn chosen() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = !std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"));
        if on {
            println!(
                "impacts: a hit on a Mech's hull drawn on the drawn hull, along its face ({LEVER}=off for the box's face, as before)"
            );
        } else {
            println!("impacts: a hit on a Mech's hull drawn where its box was entered, as before ({LEVER}=off)");
        }
        on
    })
}

/// `MERCS_IMPACT_HULL_LIFT=<cm>`: how far off the hull, along the hit's
/// normal, its effect is drawn ([`LIFT`] by default). A burn or a
/// fireball is a billboard facing the eye: centred on the plate itself, the
/// plate hides the half of it behind its face.
pub const LIFT_LEVER: &str = "MERCS_IMPACT_HULL_LIFT";
/// [`LIFT_LEVER`]'s default, world units (30 cm).
pub const LIFT: f64 = 30.0;

/// [`LIFT_LEVER`]'s value, world units. Said once.
#[must_use]
pub fn lift() -> f64 {
    static LIFT_NOW: OnceLock<f64> = OnceLock::new();
    *LIFT_NOW.get_or_init(|| {
        let lift = std::env::var(LIFT_LEVER)
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(LIFT);
        if chosen() {
            println!("impacts: a hit on a hull drawn {lift:.0} cm off its face ({LIFT_LEVER})");
        }
        lift
    })
}

/// Whether [`TRACE_LEVER`] is `1`.
#[must_use]
pub fn traced() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var(TRACE_LEVER).is_ok_and(|v| v.trim() == "1"))
}

/// How a hit's place on the hull was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// The shot's line met a drawn face: there, along its normal.
    Ray,
    /// It met none, but passed within [`NEAR`] of one: on the hull at the
    /// nearest point, facing back along the shot.
    Near,
    /// It passed farther: where the simulation put it, facing back along
    /// the shot.
    Far,
    /// Past the step's [`MAX_CASTS`]: as [`How::Far`], uncast.
    Capped,
    /// A thrown part (a sphere): where it was, its normal out of the
    /// sphere's middle through the point.
    Part,
}

/// **Where a hit on an actor is drawn and about what**: its place in the
/// world, the outward normal there (unit, facing back along the shot), how
/// it was found, and what a burst there throws (the struck actor's armour;
/// `None`, as the card's place says).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub at: [f64; 3],
    pub normal: [f64; 3],
    pub how: How,
    pub surface: Option<super::Surface>,
}

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V, k: f64) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: V) -> Option<V> {
    let l = dot(a, a).sqrt();
    (l.is_finite() && l > 1e-12).then(|| mul(a, 1.0 / l))
}
fn wide(p: [f32; 3]) -> V {
    p.map(f64::from)
}

/// One node of a [`Tree`]: its box, and its triangles (a leaf, `count`
/// over 0) or its children (the next node and `right`).
#[derive(Debug, Clone, Copy)]
struct Node {
    lo: [f32; 3],
    hi: [f32; 3],
    first: u32,
    count: u32,
    right: u32,
}

/// **A part's triangles in a bounding-volume tree**, in the part's own
/// frame: what a cast and a nearest point walk instead of every triangle.
#[derive(Debug, Clone, Default)]
pub struct Tree {
    nodes: Vec<Node>,
    tris: Vec<[[f32; 3]; 3]>,
}

fn bound(tris: &[[[f32; 3]; 3]]) -> ([f32; 3], [f32; 3]) {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for corner in tris.iter().flatten() {
        for k in 0..3 {
            lo[k] = lo[k].min(corner[k]);
            hi[k] = hi[k].max(corner[k]);
        }
    }
    (lo, hi)
}

fn middle(t: &[[f32; 3]; 3], k: usize) -> f32 {
    t[0][k] + t[1][k] + t[2][k]
}

impl Tree {
    /// A tree of these triangles.
    #[must_use]
    pub fn build(tris: Vec<[[f32; 3]; 3]>) -> Self {
        let mut tree = Self {
            nodes: Vec::with_capacity(2 * tris.len() / LEAF + 1),
            tris,
        };
        if !tree.tris.is_empty() {
            tree.split(0, tree.tris.len());
        }
        tree
    }

    /// A tree of a mesh's triangles (`indices` in threes into `positions`),
    /// each corner carried by `turn`; a triangle naming a corner the mesh
    /// lacks is left out.
    #[must_use]
    pub fn of_mesh(
        positions: &[[f32; 3]],
        indices: &[u32],
        turn: impl Fn([f32; 3]) -> [f32; 3],
    ) -> Self {
        let tris = indices
            .chunks_exact(3)
            .filter_map(|t| {
                let corner = |k: usize| positions.get(t[k] as usize).copied().map(&turn);
                Some([corner(0)?, corner(1)?, corner(2)?])
            })
            .collect();
        Self::build(tris)
    }

    /// Whether it holds none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    /// Its box, in its own frame.
    fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        self.nodes.first().map(|n| (n.lo, n.hi))
    }

    #[allow(clippy::cast_possible_truncation)]
    fn split(&mut self, first: usize, count: usize) -> usize {
        let at = self.nodes.len();
        let (lo, hi) = bound(&self.tris[first..first + count]);
        self.nodes.push(Node {
            lo,
            hi,
            first: first as u32,
            count: count as u32,
            right: 0,
        });
        if count <= LEAF {
            return at;
        }
        // Halved at the median of the triangles' middles along the box's
        // longest side.
        let (mut clo, mut chi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for t in &self.tris[first..first + count] {
            for k in 0..3 {
                clo[k] = clo[k].min(middle(t, k));
                chi[k] = chi[k].max(middle(t, k));
            }
        }
        let axis = (0..3)
            .max_by(|&a, &b| (chi[a] - clo[a]).total_cmp(&(chi[b] - clo[b])))
            .unwrap_or(0);
        if chi[axis] - clo[axis] <= 0.0 {
            return at;
        }
        let half = count / 2;
        self.tris[first..first + count]
            .select_nth_unstable_by(half, |a, b| middle(a, axis).total_cmp(&middle(b, axis)));
        self.nodes[at].count = 0;
        self.split(first, half);
        let right = self.split(first + half, count - half);
        self.nodes[at].right = right as u32;
        at
    }

    /// **The first triangle the line `o + t d` meets** for `t` in `t0..=t1`
    /// (either side of it): its `t` and its normal (unnormalised), in this
    /// frame.
    #[must_use]
    pub fn cast(&self, o: V, d: V, t0: f64, t1: f64) -> Option<(f64, V)> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = d.map(|c| 1.0 / c);
        let mut best: Option<(f64, V)> = None;
        // Nearest node first along the line, so the first face found
        // shortens the walk.
        let entry = |i: usize, far: f64| {
            let n = self.nodes[i];
            slab(n.lo, n.hi, 0.0, o, inv, t0, far)
        };
        let mut stack: Vec<(usize, f64)> = entry(0, t1).map(|e| (0, e)).into_iter().collect();
        while let Some((i, near)) = stack.pop() {
            let far = best.map_or(t1, |b| b.0);
            if near > far {
                continue;
            }
            let n = self.nodes[i];
            if n.count > 0 {
                let range = n.first as usize..(n.first + n.count) as usize;
                for tri in &self.tris[range] {
                    if let Some((t, normal)) = meet(tri.map(wide), o, d)
                        && t >= t0
                        && t <= best.map_or(t1, |b| b.0)
                    {
                        best = Some((t, normal));
                    }
                }
            } else {
                let right = n.right as usize;
                ordered(
                    &mut stack,
                    (i + 1, entry(i + 1, far)),
                    (right, entry(right, far)),
                );
            }
        }
        best
    }

    /// **Where the world segment `a`..`b` first passes within `reach` of
    /// this surface, carried by `placed`**: of the triangles it comes that
    /// near, the one whose nearest approach is earliest along it, and that
    /// approach's share of the segment (0 at `a`) and the triangle's point
    /// there, in the world. The first graze along the shot, not the closest
    /// anywhere on it (which may be the far side of the body).
    #[must_use]
    pub fn nearest(
        &self,
        placed: &Placed,
        a: V,
        b: V,
        reach: f64,
        tries: &mut usize,
    ) -> Option<(f64, V)> {
        if self.nodes.is_empty() {
            return None;
        }
        // The segment in this frame, and the reach as far as this frame
        // could stretch it.
        let (la, lb) = (placed.local_of(a), placed.local_of(b));
        let d = sub(lb, la);
        let inv = d.map(|c| 1.0 / c);
        let mut best: Option<(f64, V)> = None;
        #[allow(clippy::cast_possible_truncation)]
        let r = (reach * placed.stretch) as f32;
        // Nearest node first along the segment, so the first graze found
        // shortens the walk (a triangle within reach at a share lies in a
        // box grown by the reach the segment has entered by then).
        let entry = |i: usize, far: f64| {
            let n = self.nodes[i];
            slab(n.lo, n.hi, r, la, inv, 0.0, far)
        };
        let mut stack: Vec<(usize, f64)> = entry(0, 1.0).map(|e| (0, e)).into_iter().collect();
        while let Some((i, near)) = stack.pop() {
            let far = best.map_or(1.0, |b| b.0);
            if near > far {
                continue;
            }
            let n = self.nodes[i];
            if n.count > 0 {
                let range = n.first as usize..(n.first + n.count) as usize;
                for tri in &self.tris[range] {
                    // (The triangle's own box first, grown by the reach.)
                    let far = best.map_or(1.0, |b| b.0);
                    let (lo, hi) = bound(std::slice::from_ref(tri));
                    if slab(lo, hi, r, la, inv, 0.0, far).is_none() {
                        continue;
                    }
                    // (Past the budget, the best so far.)
                    if *tries == 0 {
                        return best;
                    }
                    *tries -= 1;
                    let corners = tri.map(|c| placed.world_of(wide(c)));
                    let (gap, q, share) = segment_triangle(a, b, corners);
                    if gap < reach && share < best.map_or(f64::MAX, |b| b.0) {
                        best = Some((share, q));
                    }
                }
            } else {
                let right = n.right as usize;
                ordered(
                    &mut stack,
                    (i + 1, entry(i + 1, far)),
                    (right, entry(right, far)),
                );
            }
        }
        best
    }
}

/// Push two children met at `a.1` and `b.1` (`None`: not met), the nearer
/// last, so it is walked first.
fn ordered(stack: &mut Vec<(usize, f64)>, a: (usize, Option<f64>), b: (usize, Option<f64>)) {
    match (a.1, b.1) {
        (Some(x), Some(y)) if x <= y => {
            stack.push((b.0, y));
            stack.push((a.0, x));
        }
        (Some(x), Some(y)) => {
            stack.push((a.0, x));
            stack.push((b.0, y));
        }
        (Some(x), None) => stack.push((a.0, x)),
        (None, Some(y)) => stack.push((b.0, y)),
        (None, None) => {}
    }
}

/// Where the line `o + t d` (`inv` the reciprocals of `d`) enters the box
/// `lo..hi`, grown by `grow`, within `t0..=t1`; `None` where it does not
/// cross it there. (A zero component of `d` gives infinite slabs, or NaN
/// exactly on a face, which counts as inside.)
#[allow(clippy::too_many_arguments)]
fn slab(lo: [f32; 3], hi: [f32; 3], grow: f32, o: V, inv: V, t0: f64, t1: f64) -> Option<f64> {
    let (mut a, mut b) = (t0, t1);
    for k in 0..3 {
        let p = (f64::from(lo[k] - grow) - o[k]) * inv[k];
        let q = (f64::from(hi[k] + grow) - o[k]) * inv[k];
        let (near, far) = if p <= q { (p, q) } else { (q, p) };
        if near > a {
            a = near;
        }
        if far < b {
            b = far;
        }
        if a > b {
            return None;
        }
    }
    Some(a)
}

/// Where the line `o + t d` meets triangle `tri` (either face): its `t`
/// and the triangle's normal (unnormalised, by its winding).
fn meet([a, b, c]: [V; 3], o: V, d: V) -> Option<(f64, V)> {
    let (e1, e2) = (sub(b, a), sub(c, a));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det == 0.0 || !det.is_finite() {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(o, a);
    let u = dot(s, p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    Some((dot(e2, q) * inv, cross(e1, e2)))
}

/// The point of triangle `t` nearest `p` (Ericson's, by regions).
fn point_triangle(p: V, [a, b, c]: [V; 3]) -> V {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return add(a, mul(ab, d1 / (d1 - d3)));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return add(a, mul(ac, d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return add(b, mul(sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let denom = 1.0 / (va + vb + vc);
    add(a, add(mul(ab, vb * denom), mul(ac, vc * denom)))
}

/// The nearest points of segments `p1..q1` and `p2..q2` (Ericson's).
fn segment_segment(p1: V, q1: V, p2: V, q2: V) -> (V, V) {
    let (d1, d2, r) = (sub(q1, p1), sub(q2, p2), sub(p1, p2));
    let (a, e, f) = (dot(d1, d1), dot(d2, d2), dot(d2, r));
    let tiny = 1e-12;
    let (s, t) = if a <= tiny && e <= tiny {
        (0.0, 0.0)
    } else if a <= tiny {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = dot(d1, r);
        if e <= tiny {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = dot(d1, d2);
            let denom = a * e - b * b;
            let mut s = if denom > tiny {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };
    (add(p1, mul(d1, s)), add(p2, mul(d2, t)))
}

/// **How near segment `a`..`b` comes to triangle `t`**, the triangle's
/// point nearest it, and where along the segment that is (its share, 0 at
/// `a`): 0 where it crosses the triangle; else the least of each end
/// against the triangle and the segment against each edge.
fn segment_triangle(a: V, b: V, t: [V; 3]) -> (f64, V, f64) {
    let d = sub(b, a);
    // (Crossing it: within the segment, `meet`'s `t` in 0..=1.)
    if let Some((s, _)) = meet(t, a, d)
        && (0.0..=1.0).contains(&s)
    {
        return (0.0, add(a, mul(d, s)), s);
    }
    let length = dot(d, d).max(1e-12);
    let mut best = (f64::MAX, t[0], 0.0);
    let mut keep = |p: V, q: V| {
        let g = sub(p, q);
        let gap = dot(g, g).sqrt();
        if gap < best.0 {
            best = (gap, q, dot(sub(p, a), d) / length);
        }
    };
    keep(a, point_triangle(a, t));
    keep(b, point_triangle(b, t));
    for (u, v) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
        let (p, q) = segment_segment(a, b, u, v);
        keep(p, q);
    }
    best
}

/// **How far `m` can stretch a length**: its largest singular value (the
/// square root of `mᵀm`'s largest eigenvalue, by forty power steps, a
/// little over), so a reach in the world is a reach in a part's frame.
fn largest_stretch(m: &[[f64; 3]; 3]) -> f64 {
    let mtm: [[f64; 3]; 3] =
        std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| m[k][r] * m[k][c]).sum()));
    let mut v = [0.577, 0.577, 0.577];
    let mut value = 0.0;
    for _ in 0..40 {
        let w: V = std::array::from_fn(|r| (0..3).map(|c| mtm[r][c] * v[c]).sum());
        value = dot(w, w).sqrt();
        match unit(w) {
            Some(u) => v = u,
            None => break,
        }
    }
    // (Power steps approach from below: a hundredth over.)
    value.sqrt() * 1.01
}

/// **A part's pose**: the rows that carry its frame into the world, their
/// inverse, and how far the inverse can stretch a length.
#[derive(Debug, Clone, Copy)]
pub struct Placed {
    rows: [[f64; 4]; 3],
    inverse: [[f64; 4]; 3],
    stretch: f64,
}

impl Placed {
    /// `None` for rows that do not turn back (a part scaled to nothing).
    #[must_use]
    pub fn new(rows: [[f64; 4]; 3]) -> Option<Self> {
        let m = |r: usize, c: usize| rows[r][c];
        let det = m(0, 0) * (m(1, 1) * m(2, 2) - m(1, 2) * m(2, 1))
            - m(0, 1) * (m(1, 0) * m(2, 2) - m(1, 2) * m(2, 0))
            + m(0, 2) * (m(1, 0) * m(2, 1) - m(1, 1) * m(2, 0));
        if det.abs() < 1e-12 || !det.is_finite() {
            return None;
        }
        let k = 1.0 / det;
        let inv3 = [
            [
                (m(1, 1) * m(2, 2) - m(1, 2) * m(2, 1)) * k,
                (m(0, 2) * m(2, 1) - m(0, 1) * m(2, 2)) * k,
                (m(0, 1) * m(1, 2) - m(0, 2) * m(1, 1)) * k,
            ],
            [
                (m(1, 2) * m(2, 0) - m(1, 0) * m(2, 2)) * k,
                (m(0, 0) * m(2, 2) - m(0, 2) * m(2, 0)) * k,
                (m(0, 2) * m(1, 0) - m(0, 0) * m(1, 2)) * k,
            ],
            [
                (m(1, 0) * m(2, 1) - m(1, 1) * m(2, 0)) * k,
                (m(0, 1) * m(2, 0) - m(0, 0) * m(2, 1)) * k,
                (m(0, 0) * m(1, 1) - m(0, 1) * m(1, 0)) * k,
            ],
        ];
        let t = [rows[0][3], rows[1][3], rows[2][3]];
        let inverse = std::array::from_fn(|r| {
            [
                inv3[r][0],
                inv3[r][1],
                inv3[r][2],
                -(inv3[r][0] * t[0] + inv3[r][1] * t[1] + inv3[r][2] * t[2]),
            ]
        });
        let stretch = largest_stretch(&inv3);
        Some(Self {
            rows,
            inverse,
            stretch,
        })
    }

    fn world_of(&self, p: V) -> V {
        std::array::from_fn(|r| {
            self.rows[r][0] * p[0]
                + self.rows[r][1] * p[1]
                + self.rows[r][2] * p[2]
                + self.rows[r][3]
        })
    }

    fn local_of(&self, p: V) -> V {
        std::array::from_fn(|r| {
            self.inverse[r][0] * p[0]
                + self.inverse[r][1] * p[1]
                + self.inverse[r][2] * p[2]
                + self.inverse[r][3]
        })
    }

    fn turn_local(&self, d: V) -> V {
        std::array::from_fn(|r| {
            self.inverse[r][0] * d[0] + self.inverse[r][1] * d[1] + self.inverse[r][2] * d[2]
        })
    }

    /// A normal of this frame in the world (the inverse's transpose).
    fn normal_to_world(&self, n: V) -> V {
        std::array::from_fn(|c| {
            self.inverse[0][c] * n[0] + self.inverse[1][c] * n[1] + self.inverse[2][c] * n[2]
        })
    }
}

/// **One drawn part of a struck actor**: its tree, and the rows that carry
/// the tree's frame into the world (the draw's place included).
#[derive(Debug, Clone, Copy)]
pub struct Part<'a> {
    pub tree: &'a Tree,
    pub rows: [[f64; 4]; 3],
}

impl Hit {
    /// **Where its effect is drawn**: `lift` off its place along its
    /// normal ([`LIFT_LEVER`]).
    #[must_use]
    pub fn drawn(&self, lift: f64) -> [f64; 3] {
        add(self.at, mul(self.normal, lift))
    }
}

/// **The casts a step may make** ([`MAX_CASTS`]): `take` says whether one
/// more may; past them, an answer is [`How::Capped`].
#[derive(Debug, Clone, Copy)]
pub struct Budget {
    left: usize,
}

impl Budget {
    #[must_use]
    pub fn new(casts: usize) -> Self {
        Self { left: casts }
    }

    /// One cast taken, if any is left.
    pub fn take(&mut self) -> bool {
        let left = self.left > 0;
        self.left = self.left.saturating_sub(1);
        left
    }
}

/// **A hit past the step's casts**: where the simulation put it, facing
/// back along the shot.
#[must_use]
pub fn capped(p: V, d: V) -> Hit {
    Hit {
        at: p,
        normal: mul(d, -1.0),
        how: How::Capped,
        surface: None,
    }
}

/// Rows that move a frame by `by` and turn it not at all.
#[must_use]
pub fn moved(by: V) -> [[f64; 4]; 3] {
    [
        [1.0, 0.0, 0.0, by[0]],
        [0.0, 1.0, 0.0, by[1]],
        [0.0, 0.0, 1.0, by[2]],
    ]
}

/// **A struck actor's drawn hull, made ready for its casts** (once a step
/// an actor): each part's pose turned back, and each part's box in the
/// world, and the whole body's.
pub struct Body<'a> {
    parts: Vec<(&'a Tree, Placed, [f32; 3], [f32; 3])>,
    lo: V,
    hi: V,
}

impl<'a> Body<'a> {
    /// The body drawn as `parts`.
    #[must_use]
    pub fn new(parts: &[Part<'a>]) -> Self {
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        let parts = parts
            .iter()
            .filter(|part| !part.tree.is_empty())
            .filter_map(|part| {
                let placed = Placed::new(part.rows)?;
                let (blo, bhi) = part.tree.bounds()?;
                // Its box's corners carried into the world.
                let (mut plo, mut phi) = ([f32::MAX; 3], [f32::MIN; 3]);
                for k in 0..8 {
                    let corner = [
                        if k & 1 == 0 { blo[0] } else { bhi[0] },
                        if k & 2 == 0 { blo[1] } else { bhi[1] },
                        if k & 4 == 0 { blo[2] } else { bhi[2] },
                    ];
                    let w = placed.world_of(wide(corner));
                    for i in 0..3 {
                        lo[i] = lo[i].min(w[i]);
                        hi[i] = hi[i].max(w[i]);
                        #[allow(clippy::cast_possible_truncation)]
                        let c = w[i] as f32;
                        plo[i] = plo[i].min(c);
                        phi[i] = phi[i].max(c);
                    }
                }
                Some((part.tree, placed, plo, phi))
            })
            .collect();
        Self { parts, lo, hi }
    }

    /// **A shot along `d` (unit) that the simulation says struck this body
    /// at `p`**: where on the drawn hull its effect is drawn and about what
    /// normal. The line is cast through the body's whole reach, from before
    /// it to past it, so a seeker's arrival inside the body is cast from
    /// outside too.
    #[must_use]
    pub fn answer(&self, p: V, d: V) -> Hit {
        let back = mul(d, -1.0);
        let far = Hit {
            at: p,
            normal: back,
            how: How::Far,
            surface: None,
        };
        if self.parts.is_empty() || self.lo[0] > self.hi[0] {
            return far;
        }
        let centre = mul(add(self.lo, self.hi), 0.5);
        let radius = dot(sub(self.hi, self.lo), sub(self.hi, self.lo)).sqrt() * 0.5;
        let along = dot(sub(centre, p), d);
        let (s0, s1) = (along - radius - 10.0, along + radius + 10.0);
        // (Each part's world box first, grown by `grow`; about `p`, so its
        // f32 keeps its precision.)
        let inv = d.map(|c| 1.0 / c);
        #[allow(clippy::cast_possible_truncation)]
        let met = |plo: [f32; 3], phi: [f32; 3], grow: f64, t1: f64| {
            let about =
                |c: [f32; 3]| std::array::from_fn::<f32, 3, _>(|i| (f64::from(c[i]) - p[i]) as f32);
            slab(about(plo), about(phi), grow as f32, [0.0; 3], inv, s0, t1)
        };
        // The first drawn face along the line: the parts the line enters,
        // nearest first, until one's entry lies past the face found.
        let mut entered: Vec<(f64, usize)> = self
            .parts
            .iter()
            .enumerate()
            .filter_map(|(k, (_, _, plo, phi))| met(*plo, *phi, 1.0, s1).map(|e| (e, k)))
            .collect();
        entered.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best: Option<(f64, V)> = None;
        for (entry, k) in entered {
            let limit = best.map_or(s1, |b| b.0);
            if entry > limit {
                break;
            }
            let (tree, placed, ..) = &self.parts[k];
            if let Some((t, n)) = tree.cast(placed.local_of(p), placed.turn_local(d), s0, limit) {
                best = Some((t, placed.normal_to_world(n)));
            }
        }
        if let Some((t, n)) = best {
            let n = unit(n).unwrap_or(back);
            return Hit {
                at: add(p, mul(d, t)),
                normal: if dot(n, d) > 0.0 { mul(n, -1.0) } else { n },
                how: How::Ray,
                surface: None,
            };
        }
        // None: the hull where the line first passes within reach of it,
        // within a budget of triangles tried.
        let (a, b) = (add(p, mul(d, s0)), add(p, mul(d, s1)));
        let mut near: Option<(f64, V)> = None;
        let mut tries = NEAR_TRIES;
        for (tree, placed, plo, phi) in &self.parts {
            if met(*plo, *phi, NEAR + 1.0, s1).is_none() {
                continue;
            }
            if let Some(found) = tree.nearest(placed, a, b, NEAR, &mut tries)
                && near.is_none_or(|n| found.0 < n.0)
            {
                near = Some(found);
            }
        }
        match near {
            // (Past the budget, the graze found may not be the first: as
            // the simulation put it.)
            Some((_, q)) if tries > 0 => Hit {
                at: q,
                normal: back,
                how: How::Near,
                surface: None,
            },
            _ => far,
        }
    }
}

/// **[`Body::answer`] for the body drawn as `parts`** (the tests').
#[cfg(test)]
#[must_use]
pub fn answer(parts: &[Part<'_>], p: V, d: V) -> Hit {
    Body::new(parts).answer(p, d)
}

/// **A hit on a thrown part** (a sphere about `centre`) at `p`: its
/// normal out of the middle through the point, else back along the shot.
#[must_use]
pub fn on_sphere(centre: V, p: V, d: V) -> Hit {
    Hit {
        at: p,
        normal: unit(sub(p, centre)).unwrap_or(mul(d, -1.0)),
        how: How::Part,
        surface: None,
    }
}

/// The trace's totals: each [`How`]'s count, the steps and the casts'
/// time (total and most in a step, microseconds).
#[derive(Debug, Default)]
struct Totals {
    counts: [u64; 5],
    steps: u64,
    micros: f64,
    most: f64,
    most_casts: usize,
}

/// **The trace** ([`TRACE_LEVER`]): this step's answers and the time
/// they took (`posed` of it posing the struck bodies); printed with the
/// totals so far.
pub fn note(tick: i32, answers: &[Option<Hit>], micros: f64, posed: f64) {
    static TOTALS: Mutex<Totals> = Mutex::new(Totals {
        counts: [0; 5],
        steps: 0,
        micros: 0.0,
        most: 0.0,
        most_casts: 0,
    });
    if !traced() {
        return;
    }
    let mut step = [0u64; 5];
    for hit in answers.iter().flatten() {
        step[hit.how as usize] += 1;
    }
    if step.iter().all(|&c| c == 0) {
        return;
    }
    let Ok(mut totals) = TOTALS.lock() else {
        return;
    };
    totals.steps += 1;
    totals.micros += micros;
    for (t, s) in totals.counts.iter_mut().zip(step) {
        *t += s;
    }
    #[allow(clippy::cast_possible_truncation)]
    let casts = (step[0] + step[1] + step[2]) as usize;
    if micros > totals.most {
        totals.most = micros;
        totals.most_casts = casts;
    }
    println!(
        "hull: tick {tick}: ray {} near {} far {} capped {} part {} in {micros:.1} us ({posed:.1} posing); totals ray {} near {} far {} capped {} part {} over {} steps, {:.1} us, most {:.1} us ({} casts)",
        step[0],
        step[1],
        step[2],
        step[3],
        step[4],
        totals.counts[0],
        totals.counts[1],
        totals.counts[2],
        totals.counts[3],
        totals.counts[4],
        totals.steps,
        totals.micros,
        totals.most,
        totals.most_casts,
    );
    for hit in answers.iter().flatten() {
        println!(
            "hull: tick {tick}: {:?} at ({:.0}, {:.0}, {:.0}) normal ({:.3}, {:.3}, {:.3})",
            hit.how, hit.at[0], hit.at[1], hit.at[2], hit.normal[0], hit.normal[1], hit.normal[2]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square of two triangles 200 across in the plane z = 0, facing +z.
    fn plate() -> Tree {
        Tree::build(vec![
            [
                [-100.0, -100.0, 0.0],
                [100.0, -100.0, 0.0],
                [100.0, 100.0, 0.0],
            ],
            [
                [-100.0, -100.0, 0.0],
                [100.0, 100.0, 0.0],
                [-100.0, 100.0, 0.0],
            ],
        ])
    }

    fn close(a: V, b: V, e: f64) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() <= e)
    }

    #[test]
    fn a_shot_meets_a_known_triangle_on_its_face() {
        let tree = plate();
        let parts = [Part {
            tree: &tree,
            rows: moved([1_000.0, 500.0, 2_000.0]),
        }];
        // Reported 300 in front of the plate, going -z.
        let hit = answer(&parts, [1_020.0, 530.0, 2_300.0], [0.0, 0.0, -1.0]);
        assert_eq!(hit.how, How::Ray);
        assert!(close(hit.at, [1_020.0, 530.0, 2_000.0], 1e-6), "{hit:?}");
        assert!(close(hit.normal, [0.0, 0.0, 1.0], 1e-9), "{hit:?}");
        // From behind, the normal faces back along that shot.
        let hit = answer(&parts, [1_020.0, 530.0, 1_700.0], [0.0, 0.0, 1.0]);
        assert_eq!(hit.how, How::Ray);
        assert!(close(hit.normal, [0.0, 0.0, -1.0], 1e-9), "{hit:?}");
    }

    #[test]
    fn a_seekers_arrival_inside_is_cast_from_outside() {
        let tree = plate();
        let parts = [Part {
            tree: &tree,
            rows: moved([0.0; 3]),
        }];
        // Reported 50 past the plate along the shot.
        let hit = answer(&parts, [0.0, 0.0, -50.0], [0.0, 0.0, -1.0]);
        assert_eq!(hit.how, How::Ray);
        assert!(close(hit.at, [0.0; 3], 1e-6), "{hit:?}");
    }

    #[test]
    fn a_miss_near_the_hull_is_moved_onto_it_and_a_far_one_stays() {
        let tree = plate();
        let parts = [Part {
            tree: &tree,
            rows: moved([0.0; 3]),
        }];
        // A line 100 to the side of the plate's edge (x = 100), across it.
        let hit = answer(&parts, [200.0, 0.0, 300.0], [0.0, 0.0, -1.0]);
        assert_eq!(hit.how, How::Near, "{hit:?}");
        assert!(close(hit.at, [100.0, 0.0, 0.0], 1e-6), "{hit:?}");
        assert!(close(hit.normal, [0.0, 0.0, 1.0], 1e-12), "{hit:?}");
        // 200 to the side: farther than a metre and a half.
        let hit = answer(&parts, [300.0, 0.0, 300.0], [0.0, 0.0, -1.0]);
        assert_eq!(hit.how, How::Far, "{hit:?}");
        assert_eq!(hit.at, [300.0, 0.0, 300.0]);
        // Past the edge along the plate's plane: the nearest is the edge.
        let hit = answer(&parts, [140.0, 0.0, 50.0], [0.0, 0.0, -1.0]);
        assert_eq!(hit.how, How::Near, "{hit:?}");
        assert!(close(hit.at, [100.0, 0.0, 0.0], 1e-6), "{hit:?}");
    }

    #[test]
    fn a_miss_is_moved_onto_the_first_hull_it_grazes_not_the_closest() {
        let tree = plate();
        // Two plates the line misses: the first 120 from it, the second,
        // farther along, 60.
        let parts = [
            Part {
                tree: &tree,
                rows: moved([220.0, 0.0, 0.0]),
            },
            Part {
                tree: &tree,
                rows: moved([160.0, 0.0, -500.0]),
            },
        ];
        let hit = answer(&parts, [0.0, 0.0, 300.0], [0.0, 0.0, -1.0]);
        assert_eq!(hit.how, How::Near, "{hit:?}");
        assert!(close(hit.at, [120.0, 0.0, 0.0], 1e-6), "{hit:?}");
    }

    #[test]
    fn a_part_turned_by_its_pose_is_met_where_it_is_drawn() {
        let tree = plate();
        // Turned 90 degrees about y: the plate in x = 0, its face +x; then
        // moved; and scaled by 2.
        let rows = [
            [0.0, 0.0, 2.0, 500.0],
            [0.0, 2.0, 0.0, 0.0],
            [-2.0, 0.0, 0.0, 0.0],
        ];
        let parts = [Part { tree: &tree, rows }];
        let hit = answer(&parts, [900.0, 150.0, 150.0], [-1.0, 0.0, 0.0]);
        assert_eq!(hit.how, How::Ray, "{hit:?}");
        assert!(close(hit.at, [500.0, 150.0, 150.0], 1e-6), "{hit:?}");
        assert!(close(hit.normal, [1.0, 0.0, 0.0], 1e-9), "{hit:?}");
        // Beyond the scaled plate (200 * 2 / 2 = 200 from its middle).
        let hit = answer(&parts, [900.0, 0.0, 250.0], [-1.0, 0.0, 0.0]);
        assert_eq!(hit.how, How::Near, "{hit:?}");
        assert!(close(hit.at, [500.0, 0.0, 200.0], 1e-6), "{hit:?}");
    }

    #[test]
    fn a_mirrored_part_is_met_and_faces_the_shot() {
        let tree = plate();
        // Mirrored in x (a left part drawn from a right one), then tilted
        // 45 degrees about x.
        let (s, c) = std::f64::consts::FRAC_PI_4.sin_cos();
        let rows = [[-1.0, 0.0, 0.0, 0.0], [0.0, c, -s, 0.0], [0.0, s, c, 0.0]];
        let parts = [Part { tree: &tree, rows }];
        let hit = answer(&parts, [30.0, 0.0, 400.0], [0.0, 0.0, -1.0]);
        assert_eq!(hit.how, How::Ray, "{hit:?}");
        assert!(close(hit.at, [30.0, 0.0, 0.0], 1e-6), "{hit:?}");
        // The tilted plate's face, towards the shooter.
        assert!(close(hit.normal, [0.0, -s, c], 1e-9), "{hit:?}");
    }

    #[test]
    fn the_first_face_of_many_parts_wins() {
        let tree = plate();
        let parts = [
            Part {
                tree: &tree,
                rows: moved([0.0, 0.0, 0.0]),
            },
            Part {
                tree: &tree,
                rows: moved([0.0, 0.0, 120.0]),
            },
        ];
        let hit = answer(&parts, [0.0, 0.0, 500.0], [0.0, 0.0, -1.0]);
        assert!(close(hit.at, [0.0, 0.0, 120.0], 1e-6), "{hit:?}");
    }

    #[test]
    fn a_big_tree_casts_as_every_triangle_does() {
        // A bumpy sheet of 2 x 40 x 40 triangles, cast at many points:
        // the tree's answer is the brute force's.
        let n = 40;
        let h = |i: usize, j: usize| {
            #[allow(clippy::cast_precision_loss)]
            let (x, y) = (i as f32, j as f32);
            ((x * 0.7).sin() + (y * 1.3).cos()) * 30.0
        };
        let mut tris = Vec::new();
        for i in 0..n {
            for j in 0..n {
                #[allow(clippy::cast_precision_loss)]
                let p = |a: usize, b: usize| [a as f32 * 50.0, b as f32 * 50.0, h(a, b)];
                tris.push([p(i, j), p(i + 1, j), p(i + 1, j + 1)]);
                tris.push([p(i, j), p(i + 1, j + 1), p(i, j + 1)]);
            }
        }
        let tree = Tree::build(tris.clone());
        for k in 0..200 {
            #[allow(clippy::cast_precision_loss)]
            let (x, y) = ((k * 37 % 1_990) as f64 + 3.3, (k * 91 % 1_990) as f64 + 1.7);
            let d = unit([0.1, -0.2, -1.0]).unwrap();
            let o = [x, y, 500.0];
            let brute = tris
                .iter()
                .filter_map(|t| meet(t.map(wide), o, d))
                .filter(|(t, _)| *t >= -1_000.0)
                .map(|(t, _)| t)
                .fold(f64::MAX, f64::min);
            let cast = tree.cast(o, d, -1_000.0, 10_000.0).map(|(t, _)| t);
            if brute == f64::MAX {
                assert_eq!(cast, None, "at {k}");
            } else {
                assert!((cast.unwrap() - brute).abs() < 1e-9, "at {k}");
            }
        }
    }

    #[test]
    fn past_the_casts_a_step_a_hit_stays_where_it_was() {
        let mut budget = Budget::new(MAX_CASTS);
        let taken = (0..MAX_CASTS + 8).filter(|_| budget.take()).count();
        assert_eq!(taken, MAX_CASTS);
        assert!(!budget.take());
        let hit = capped([1.0, 2.0, 3.0], [0.0, -1.0, 0.0]);
        assert_eq!(
            (hit.at, hit.normal, hit.how),
            ([1.0, 2.0, 3.0], [0.0, 1.0, 0.0], How::Capped)
        );
    }

    #[test]
    fn the_first_graze_walked_nearest_first_is_every_triangles() {
        // A bumpy sheet; lines skimming over it: the tree's first graze is
        // the brute force's (the earliest share of every triangle within
        // reach).
        let n = 30;
        #[allow(clippy::cast_precision_loss)]
        let h = |i: usize, j: usize| ((i as f32 * 0.9).sin() + (j as f32 * 1.1).cos()) * 40.0;
        let mut tris = Vec::new();
        for i in 0..n {
            for j in 0..n {
                #[allow(clippy::cast_precision_loss)]
                let p = |a: usize, b: usize| [a as f32 * 50.0, b as f32 * 50.0, h(a, b)];
                tris.push([p(i, j), p(i + 1, j), p(i + 1, j + 1)]);
                tris.push([p(i, j), p(i + 1, j + 1), p(i, j + 1)]);
            }
        }
        let tree = Tree::build(tris.clone());
        let placed = Placed::new(moved([0.0; 3])).unwrap();
        for k in 0..60 {
            #[allow(clippy::cast_precision_loss)]
            let (y, z) = (
                (k * 23 % 1_400) as f64 + 30.0,
                120.0 + (k % 5) as f64 * 25.0,
            );
            let (a, b) = ([-200.0, y, z], [1_700.0, y + 80.0, z - 30.0]);
            let brute = tris
                .iter()
                .map(|t| segment_triangle(a, b, t.map(wide)))
                .filter(|(gap, ..)| *gap < NEAR)
                .map(|(_, _, share)| share)
                .fold(f64::MAX, f64::min);
            let mut tries = usize::MAX;
            let walked = tree
                .nearest(&placed, a, b, NEAR, &mut tries)
                .map(|(share, _)| share);
            if brute == f64::MAX {
                assert_eq!(walked, None, "at {k}");
            } else {
                assert!((walked.unwrap() - brute).abs() < 1e-12, "at {k}");
            }
        }
    }

    #[test]
    fn a_frame_stretches_a_length_by_its_largest_scale() {
        // Turned and scaled 2, 3 and 0.5 along its axes: the inverse
        // stretches by 2 at most.
        let (s, c) = 0.7f64.sin_cos();
        let m = [
            [c * 0.5, -s * 2.0, 0.0],
            [s * 0.5, c * 2.0, 0.0],
            [0.0, 0.0, 1.0 / 3.0],
        ];
        let k = largest_stretch(&m);
        assert!((2.0..2.03).contains(&k), "{k}");
    }

    #[test]
    fn a_thrown_part_faces_out_of_its_middle() {
        let hit = on_sphere([0.0; 3], [0.0, 30.0, 40.0], [0.0, 0.0, -1.0]);
        assert_eq!(hit.how, How::Part);
        assert!(close(hit.normal, [0.0, 0.6, 0.8], 1e-12));
    }
}
