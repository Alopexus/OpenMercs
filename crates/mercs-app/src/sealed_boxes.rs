//! **A boxed piece whose drawn shells are sealed collides as it is drawn**
//! (`RULE` 120, ADR 0242; the owner, of the 460 pieces whose boxes hold
//! floor a Mech is stopped on with nothing drawn: "Alright, we'll set that up
//! as a task for later", and "Yes" to this session on checklist 3).
//!
//! **Both original builds box a node of kind 0 or 1 by its vertices' world
//! box**: the slab test stops a shot and a Mech's swept movement anywhere
//! inside it, and the support holds a Mech up on its top. `RULE` 113
//! ([`crate::slender_boxes`]) gave a slender piece whose drawn mesh is closed
//! its own triangles, wound out, as its collider: closed, they "stop a shot
//! and a Mech from every side and hold one up from above alone", because
//! every polygon is tested from its front alone (`mercs_sim::projectiles`
//! culls a face whose normal does not oppose the segment, for a shot, a
//! Mech's sweep and an AI's probe alike; the support takes an upward face
//! only).
//!
//! **An open mesh keeps that guarantee when nothing can reach an opening.**
//! A shell (the triangles joined by shared corners) is [sealed](Shell::sealed)
//! when it is consistently wound, encloses a volume, and every boundary loop
//! of it lies either at the piece's floor ([`FLOOR_REACH`]: nothing passes
//! under it) or wholly inside another sealed shell of the same piece, or
//! within [`BURIED_REACH`] of it (a leg's top under the dome it carries).
//! Its winding is out when its volume, every loop capped flat from its
//! centroid, is positive. A piece is sealed when every shell is. **No cap is
//! added to the collider**: a floor loop is on the floor and a buried loop
//! is inside a solid.
//!
//! **[`SealedBoxes::Drawn`] gives a sealed piece whose box holds a wide
//! floor with nothing drawn over it its drawn triangles as its collider**
//! ([`selects`]): each shell wound out, under its world box as the root, its
//! upward triangles holding a Mech up; everything else about it as it was.
//! The floor is [`Seal::free_floor`], a measure of the piece alone; the
//! threshold [`SEALED_FLOOR`] is the largest round value that still selects
//! all eight `V_BDROPC` DropShips (the census, ADR 0242).

use std::collections::HashMap;

use mercs_sim::movement::Vector3;

use crate::slender_boxes::{quantise, weld};

/// **How a standing boxed piece whose drawn shells are sealed is measured.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SealedBoxes {
    /// Both original builds': the world box of its vertices, for shots, a
    /// Mech's movement and the support alike. Every recording made before
    /// `RULE` 120, and the soak and the harnesses.
    #[default]
    Boxed,
    /// The departure, both columns': a piece [`selects`] collides as its
    /// drawn triangles, each shell wound out, and is stood on by its upward
    /// ones.
    Drawn,
}

/// **How wide a floor a sealed piece's box must hold to collide as it is
/// drawn** (`RULE` 122, ADR 0244; the owner, of the next step: "Go on."):
/// `RULE` 120's [`SEALED_FLOOR`] or the lowered one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SealedFloor {
    /// `RULE` 120's: [`SEALED_FLOOR`]. Every recording made before `RULE`
    /// 122, and the soak and the harnesses.
    #[default]
    Wide,
    /// The departure, both columns': the lowered threshold.
    Lowered,
}

/// **How near the box's floor a boundary loop must lie to be at the floor**,
/// in world units: half a metre, every corner of the loop.
pub const FLOOR_REACH: f64 = 50.0;

/// **How near another sealed shell a boundary loop must lie to be buried in
/// it**, in world units: half a metre, every corner of the loop and the
/// middle of every edge either inside that shell or no farther than this
/// from its drawn faces.
pub const BURIED_REACH: f64 = 50.0;

/// **How far into its shell a buried loop's corner is seated in the
/// collider**, in world units: ten centimetres. A loop buried by
/// [`BURIED_REACH`] but outside the shell (a DropShip's leg tops, 13 cm under
/// its dome) leaves a slit a Mech's sweep, a level segment at one height, can
/// pass through; each such corner is moved to the nearest point of the shell
/// and this far on, so the leg's walls reach into the dome. Nothing is added.
pub const SEAT: f64 = 10.0;

/// **The height over the box's floor a Mech's movement is tested in**, in
/// world units: the Catapult's `MGEO` field 0, 6.54 m (the census's body;
/// the sweep is a segment at that height over the feet).
pub const SWEEP: f64 = 654.0;

/// The cells along each side of the raster [`Seal::free_floor`] is taken
/// on.
pub const FLOOR_CELLS: usize = 48;

/// The heights the floor is sliced at, as shares of the band from the box's
/// floor up to [`SWEEP`] (or the box's top, if lower).
const SLICES: [f64; 5] = [0.125, 0.375, 0.625, 0.875, 0.999];

/// The least volume, in cubic world units (a litre), a shell must enclose:
/// a sheet drawn both ways encloses none.
const LEAST_VOLUME: f64 = 1_000.0;

/// **The floor, in square metres, a sealed piece's box must hold with
/// nothing drawn over it to collide as it is drawn**: the largest round value
/// (a whole thousand) that still selects all eight standing `V_BDROPC`
/// DropShips, whose free floor is 5,273 m2 each. The census of the 108 scenes
/// and the 13 MercNet maps (ADR 0242) puts beside them the two `S_BWOLBA`
/// mounds (5,283 m2) and the two standing `S_1CRIER` DropShips (6,403 m2);
/// the next eligible piece below is `out1scn1`'s `S_BCNTR` at 4,941 m2.
pub const SEALED_FLOOR: f64 = 5_000.0;

/// **The lowered floor** (`RULE` 122, ADR 0244; [`SealedFloor::Lowered`]),
/// in square metres: the lowest round value at which every piece selected
/// is one a Mech plainly passes under or beside, by the census of the 108
/// scenes and the 13 MercNet maps. It adds to `RULE` 120's twelve
/// `out1scn1`'s `S_BCNTR` (4,941 m2, a block whose overhang stands 10.3 m
/// over the floor), `iva1scn1`'s `S_BWNDPR` (4,802 m2, a slab with low arms)
/// and `gra1scn1`'s `S_1BOATB` (3,676 m2, a boat with a boom over its
/// deck). The next below, `gra1scn1`'s `S_1BOATA` (955 m2), has 33 m2 of
/// free floor under faces 6.3 to 10 m up that a Mech walking under them is
/// lifted onto ([`Overhead::lift_floor`]).
pub const LOWERED_FLOOR: f64 = 1_000.0;

impl SealedFloor {
    /// The least free floor, in square metres, a sealed piece's box must
    /// hold to collide as it is drawn.
    #[must_use]
    pub const fn least(self) -> f64 {
        match self {
            Self::Wide => SEALED_FLOOR,
            Self::Lowered => LOWERED_FLOOR,
        }
    }
}

/// **The height over the box's floor of a roof a Mech stands under**, in
/// world units: the least sweep of any chassis, the Cicada's 6.30 m (`MGEO`
/// field 0). A Mech's movement meets the world as one level segment at its
/// sweep over its feet, so a face over that height is passed under, and one
/// under it, reached from the side, is met by the support as a box's top is:
/// climbed.
pub const ROOF: f64 = 630.0;

/// **The height over the feet within which a face that holds a Mech up
/// lifts it**, in world units: the support's band
/// (`mercs_sim::support::SUPPORT_BAND`, 10 m). The support takes the highest
/// face within 10 m of the feet, over them or under them.
pub const LIFT: f64 = mercs_sim::support::SUPPORT_BAND as f64;

/// **How far over a roof's lowest face the lowest face that holds a Mech up
/// must stand for a jump under it not to stand a Mech on it**, in world
/// units: [`LIFT`] less [`ROOF`]. A Mech rising under a roof whose top is
/// nearer its underside than this is within the band of the top before its
/// sweep meets the underside.
pub const THIN: f64 = LIFT - ROOF;

/// **How high over its floor a Mech's jump carries its feet**, in world
/// units, for [`Overhead::jump_floor`]'s reach: 20 m, the 14.7 m a jump
/// peaks at (ADR 0124) and a margin. A labelled stand-in, not a recovered
/// value: a face that holds a Mech up higher than [`LIFT`] and this over
/// the box's floor is out of any jump's reach.
pub const JUMP: f64 = 2_000.0;

/// **What lies over a piece's free floor** ([`overhead`]), measured with the
/// faces its collider gives it and the faces it holds a Mech up by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Overhead {
    /// [`Seal::free_floor`], in square metres.
    pub free_floor: f64,
    /// **The free floor under a roof**, in square metres: the cells whose
    /// lowest face of the collider stands over [`ROOF`].
    pub under_floor: f64,
    /// **The free floor under a roof a Mech walking under it is lifted onto**,
    /// in square metres: of [`Self::under_floor`], the cells whose lowest
    /// face that holds a Mech up stands within [`LIFT`] of the box's floor.
    pub lift_floor: f64,
    /// **The free floor under a roof a Mech jumping under it is stood on**,
    /// in square metres: of [`Self::under_floor`], the cells whose lowest
    /// face that holds a Mech up stands less than [`THIN`] over the lowest
    /// face of the collider there and within [`LIFT`] and [`JUMP`] of the
    /// box's floor.
    pub jump_floor: f64,
    /// The least height over the box's floor of any face of the collider
    /// over the free floor, in metres; infinite where none is over it.
    pub least_clear: f64,
    /// The least height over the box's floor of a face that holds a Mech up
    /// over the free floor, in metres; infinite where none is.
    pub least_support: f64,
}

/// **One shell of a piece's drawn mesh**: the triangles joined by shared
/// corners (welded at a centimetre).
#[derive(Debug, Clone, PartialEq)]
pub struct Shell {
    /// Its triangles, by their index in the piece's list.
    pub triangles: Vec<usize>,
    /// Every edge met at most once each way (no edge three times, no face
    /// drawn twice the same way).
    pub consistent: bool,
    /// Its boundary loops at the box's floor.
    pub floor_loops: usize,
    /// Its boundary loops buried in another sealed shell.
    pub buried_loops: usize,
    /// Its boundary loops neither: open to the air.
    pub exposed_loops: usize,
    /// Of its exposed loops, those with a corner at the box's floor
    /// ([`FLOOR_REACH`]): a doorway, or a foot on a slope (`RULE` 123 takes
    /// a piece whose openings are all in the air).
    pub exposed_at_floor: usize,
    /// The volume it encloses with every loop capped flat from its
    /// centroid, in cubic world units, positive when it winds out.
    pub volume: f64,
    /// Consistently wound, enclosing a volume, every loop at the floor or
    /// buried.
    pub sealed: bool,
}

/// **A piece's drawn shells and its floor.**
#[derive(Debug, Clone, PartialEq)]
pub struct Seal {
    /// The box of its vertices (the collider both builds test).
    pub min: Vector3,
    pub max: Vector3,
    pub shells: Vec<Shell>,
    /// Every shell sealed.
    pub sealed: bool,
    /// **The plan area of the box's footprint, in square metres, in which no
    /// drawn solid lies within a Mech's sweep over the box's floor**: the
    /// cells of a [`FLOOR_CELLS`]-square raster on the footprint whose
    /// centre is outside every shell (each capped) at each of five heights
    /// from the floor up to [`SWEEP`]. Taken for a sealed piece; zero
    /// otherwise.
    pub free_floor: f64,
    /// **The corners the collider seats** ([`SEAT`]): each buried loop's
    /// corner that lies outside the shell burying it, and where it is moved
    /// to. Empty for a piece whose buried loops lie inside their shells.
    pub seats: Vec<(Vector3, Vector3)>,
}

/// **Whether a piece collides as it is drawn** under [`SealedBoxes::Drawn`]:
/// every shell sealed and its box's free floor at least [`SEALED_FLOOR`].
#[must_use]
pub fn selects(seal: &Seal) -> bool {
    seal.sealed && seal.free_floor >= SEALED_FLOOR
}

/// **Whether a piece collides as it is drawn** under [`SealedBoxes::Drawn`]
/// at `floor` (`RULE` 122): [`selects`] with [`SealedFloor::least`] in
/// place of [`SEALED_FLOOR`].
#[must_use]
pub fn selects_at(seal: &Seal, floor: SealedFloor) -> bool {
    seal.sealed && seal.free_floor >= floor.least()
}

/// A shell's surface, its loops capped: triangles in `f64`, and the probe
/// points of each loop that is not at the floor.
struct Solid {
    capped: Vec<[[f64; 3]; 3]>,
    drawn: Vec<[[f64; 3]; 3]>,
    open: Vec<OpenLoop>,
}

/// A loop not at the floor: its corners (welded) and the points that must
/// lie in a shell for it to be buried (its corners and its edges' middles).
struct OpenLoop {
    corners: Vec<usize>,
    probes: Vec<[f64; 3]>,
}

/// **A piece's drawn triangles sealed**, or `None` for a piece with no
/// triangles. The floor is measured only for a sealed piece.
#[must_use]
pub fn seal(triangles: &[[Vector3; 3]]) -> Option<Seal> {
    seal_with(triangles, true)
}

/// [`seal`], its floor measured whether or not the piece is sealed (the
/// census).
#[must_use]
pub fn seal_measured(triangles: &[[Vector3; 3]]) -> Option<Seal> {
    seal_with(triangles, false)
}

/// A piece's drawn triangles in shells: its box, its welded corners, and each
/// shell measured with its solid.
struct Parts {
    min: Vector3,
    max: Vector3,
    points: Vec<[f64; 3]>,
    shells: Vec<Shell>,
    solids: Vec<Solid>,
}

fn seal_with(triangles: &[[Vector3; 3]], only_sealed: bool) -> Option<Seal> {
    let Parts {
        min,
        max,
        points,
        mut shells,
        solids,
    } = parts(triangles)?;
    seal_parts(min, max, &points, &mut shells, &solids, only_sealed)
}

fn parts(triangles: &[[Vector3; 3]]) -> Option<Parts> {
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
    let live: Vec<usize> = (0..welded.len())
        .filter(|&t| {
            let [a, b, c] = welded[t];
            a != b && b != c && a != c
        })
        .collect();
    // The shells: corners joined by a triangle, in the order their first
    // triangle comes.
    let mut parent: Vec<usize> = (0..points.len()).collect();
    for &t in &live {
        let [a, b, c] = welded[t];
        union(&mut parent, a, b);
        union(&mut parent, b, c);
    }
    let mut shell_of: HashMap<usize, usize> = HashMap::new();
    let mut members: Vec<Vec<usize>> = Vec::new();
    for &t in &live {
        let root = find(&mut parent, welded[t][0]);
        let index = *shell_of.entry(root).or_insert_with(|| {
            members.push(Vec::new());
            members.len() - 1
        });
        members[index].push(t);
    }
    let floor = f64::from(min.y);
    let origin = [f64::from(min.x), floor, f64::from(min.z)];
    let mut shells = Vec::with_capacity(members.len());
    let mut solids = Vec::with_capacity(members.len());
    for triangles in members {
        let (shell, solid) = shell(&points, &welded, triangles, floor, origin);
        shells.push(shell);
        solids.push(solid);
    }
    Some(Parts {
        min,
        max,
        points,
        shells,
        solids,
    })
}

fn seal_parts(
    min: Vector3,
    max: Vector3,
    points: &[[f64; 3]],
    shells: &mut [Shell],
    solids: &[Solid],
    only_sealed: bool,
) -> Option<Seal> {
    // Sealed from the floor up: a shell whose every loop is at the floor,
    // then each whose open loops lie in a shell sealed already.
    let candidate = |s: &Shell| s.consistent && s.volume.abs() >= LEAST_VOLUME;
    let mut sealed: Vec<bool> = shells
        .iter()
        .zip(solids)
        .map(|(s, solid)| candidate(s) && solid.open.is_empty())
        .collect();
    loop {
        let mut changed = false;
        for s in 0..shells.len() {
            if sealed[s] || !candidate(&shells[s]) {
                continue;
            }
            let buried = solids[s].open.iter().all(|open| {
                (0..shells.len()).any(|o| {
                    o != s && sealed[o] && open.probes.iter().all(|p| near(&solids[o], *p))
                })
            });
            if buried {
                sealed[s] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for (s, shell) in shells.iter_mut().enumerate() {
        shell.sealed = sealed[s];
        let open = solids[s].open.len();
        if shell.sealed {
            shell.buried_loops = open;
        } else {
            // Of an unsealed shell, a loop is buried if it lies in any
            // sealed shell: the census's count.
            let buried = |open: &OpenLoop| {
                (0..solids.len()).any(|o| {
                    o != s && sealed[o] && open.probes.iter().all(|p| near(&solids[o], *p))
                })
            };
            shell.buried_loops = solids[s].open.iter().filter(|open| buried(open)).count();
            let floor = f64::from(min.y);
            shell.exposed_at_floor = solids[s]
                .open
                .iter()
                .filter(|open| {
                    !buried(open)
                        && open
                            .corners
                            .iter()
                            .any(|&c| points[c][1] <= floor + FLOOR_REACH)
                })
                .count();
        }
        shell.exposed_loops = open - shell.buried_loops;
    }
    let all_sealed = !shells.is_empty() && shells.iter().all(|s| s.sealed);
    // Each sealed shell's buried loops' corners outside the sealed shell that
    // buries it (the first, by order, that does), seated into it. In a
    // sealed piece every shell; in one that is not (`RULE` 123), its sealed
    // shells alone.
    let mut seats = Vec::new();
    for s in 0..solids.len() {
        if !sealed[s] {
            continue;
        }
        for open in &solids[s].open {
            let Some(o) = (0..solids.len())
                .find(|&o| o != s && sealed[o] && open.probes.iter().all(|p| near(&solids[o], *p)))
            else {
                continue;
            };
            {
                for &c in &open.corners {
                    let p = points[c];
                    if inside(&solids[o], p) {
                        continue;
                    }
                    let Some(q) =
                        solids[o]
                            .drawn
                            .iter()
                            .map(|t| closest_point(p, t))
                            .min_by(|a, b| {
                                let (da, db) = (sub(*a, p), sub(*b, p));
                                dot(da, da).total_cmp(&dot(db, db))
                            })
                    else {
                        continue;
                    };
                    let d = sub(q, p);
                    let length = dot(d, d).sqrt();
                    if length <= 0.0 {
                        continue;
                    }
                    let to = add(q, scale(d, SEAT / length));
                    let v = |a: [f64; 3]| Vector3 {
                        x: a[0] as f32,
                        y: a[1] as f32,
                        z: a[2] as f32,
                    };
                    seats.push((v(p), v(to)));
                }
            }
        }
    }
    let free_floor = if all_sealed || !only_sealed {
        free_floor(solids, min, max)
    } else {
        0.0
    };
    Some(Seal {
        min,
        max,
        shells: shells.to_vec(),
        sealed: all_sealed,
        free_floor,
        seats,
    })
}

/// **The collider of a piece [`selects`]**: its shells' triangles, each
/// shell wound out (turned over when its capped volume is negative), so the
/// cull meets each from outside, each buried loop's corner outside its shell
/// seated into it ([`Seal::seats`]). Degenerate triangles are left out.
#[must_use]
pub fn collider(triangles: &[[Vector3; 3]], seal: &Seal) -> Vec<[Vector3; 3]> {
    let seats: HashMap<(i64, i64, i64), Vector3> = seal
        .seats
        .iter()
        .map(|(from, to)| (quantise(*from), *to))
        .collect();
    let seat = |p: Vector3| seats.get(&quantise(p)).copied().unwrap_or(p);
    let mut out = Vec::new();
    for shell in &seal.shells {
        let inward = shell.volume < 0.0;
        for &t in &shell.triangles {
            let tri = triangles[t].map(seat);
            out.push(if inward {
                [tri[0], tri[2], tri[1]]
            } else {
                tri
            });
        }
    }
    out
}

fn find(parent: &mut [usize], mut a: usize) -> usize {
    while parent[a] != a {
        parent[a] = parent[parent[a]];
        a = parent[a];
    }
    a
}

fn union(parent: &mut [usize], a: usize, b: usize) {
    let (ra, rb) = (find(parent, a), find(parent, b));
    if ra != rb {
        parent[ra.max(rb)] = ra.min(rb);
    }
}

/// One shell measured: its edges, loops, capped volume, and its solid for
/// the inside tests.
fn shell(
    points: &[[f64; 3]],
    welded: &[[usize; 3]],
    triangles: Vec<usize>,
    floor: f64,
    origin: [f64; 3],
) -> (Shell, Solid) {
    let mut directed: HashMap<(usize, usize), u32> = HashMap::new();
    for &t in &triangles {
        let [a, b, c] = welded[t];
        for edge in [(a, b), (b, c), (c, a)] {
            *directed.entry(edge).or_insert(0) += 1;
        }
    }
    let consistent = directed.values().all(|&n| n == 1);
    let mut boundary: Vec<(usize, usize)> = directed
        .keys()
        .copied()
        .filter(|&(a, b)| !directed.contains_key(&(b, a)))
        .collect();
    boundary.sort_unstable();
    // The loops: boundary edges joined by shared corners.
    let mut parent: HashMap<usize, usize> = HashMap::new();
    for &(a, b) in &boundary {
        parent.entry(a).or_insert(a);
        parent.entry(b).or_insert(b);
    }
    let root = |parent: &mut HashMap<usize, usize>, mut a: usize| {
        while parent[&a] != a {
            let up = parent[&parent[&a]];
            parent.insert(a, up);
            a = up;
        }
        a
    };
    for &(a, b) in &boundary {
        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
        if ra != rb {
            parent.insert(ra.max(rb), ra.min(rb));
        }
    }
    let mut loops: Vec<(usize, Vec<(usize, usize)>)> = Vec::new();
    for &(a, b) in &boundary {
        let r = root(&mut parent, a);
        match loops.iter_mut().find(|(lr, _)| *lr == r) {
            Some((_, edges)) => edges.push((a, b)),
            None => loops.push((r, vec![(a, b)])),
        }
    }
    let p = |i: usize| points[i];
    let mut drawn: Vec<[[f64; 3]; 3]> = triangles
        .iter()
        .map(|&t| {
            let [a, b, c] = welded[t];
            [p(a), p(b), p(c)]
        })
        .collect();
    let mut six = 0.0;
    for tri in &drawn {
        six += det(
            sub(tri[0], origin),
            sub(tri[1], origin),
            sub(tri[2], origin),
        );
    }
    let mut capped = drawn.clone();
    let (mut floor_loops, mut open) = (0, Vec::new());
    for (_, edges) in &loops {
        let mut corners: Vec<usize> = edges.iter().flat_map(|&(a, b)| [a, b]).collect();
        corners.sort_unstable();
        corners.dedup();
        let mut centre = [0.0; 3];
        for &c in &corners {
            for (k, axis) in centre.iter_mut().enumerate() {
                *axis += p(c)[k] / corners.len() as f64;
            }
        }
        for &(a, b) in edges {
            let cap = [p(b), p(a), centre];
            six += det(
                sub(cap[0], origin),
                sub(cap[1], origin),
                sub(cap[2], origin),
            );
            capped.push(cap);
        }
        if corners.iter().all(|&c| p(c)[1] <= floor + FLOOR_REACH) {
            floor_loops += 1;
        } else {
            let mut probes: Vec<[f64; 3]> = corners.iter().map(|&c| p(c)).collect();
            probes.extend(edges.iter().map(|&(a, b)| {
                let (pa, pb) = (p(a), p(b));
                [
                    (pa[0] + pb[0]) / 2.0,
                    (pa[1] + pb[1]) / 2.0,
                    (pa[2] + pb[2]) / 2.0,
                ]
            }));
            open.push(OpenLoop { corners, probes });
        }
    }
    drawn.shrink_to_fit();
    (
        Shell {
            triangles,
            consistent,
            floor_loops,
            buried_loops: 0,
            exposed_loops: 0,
            exposed_at_floor: 0,
            volume: six / 6.0,
            sealed: false,
        },
        Solid {
            capped,
            drawn,
            open,
        },
    )
}

/// Whether `p` lies inside `solid` (capped).
fn inside(solid: &Solid, p: [f64; 3]) -> bool {
    let mut segments = Vec::new();
    slice(&solid.capped, p[1], &mut segments);
    odd(&segments, p[0], p[2])
}

/// Whether `p` lies inside `solid` (capped) or within [`BURIED_REACH`] of
/// its drawn faces.
fn near(solid: &Solid, p: [f64; 3]) -> bool {
    inside(solid, p)
        || solid.drawn.iter().any(|t| {
            let d = sub(closest_point(p, t), p);
            dot(d, d) <= BURIED_REACH * BURIED_REACH
        })
}

/// **The free floor** ([`Seal::free_floor`]), in square metres.
fn free_floor(solids: &[Solid], min: Vector3, max: Vector3) -> f64 {
    let (cells, area) = free_cells(solids, min, max);
    cells.len() as f64 * area / 1e4
}

/// **The free cells' centres** `(x, z)` in world units, and a cell's area in
/// square world units.
fn free_cells(solids: &[Solid], min: Vector3, max: Vector3) -> (Vec<[f64; 2]>, f64) {
    let n = FLOOR_CELLS;
    let (x0, z0) = (f64::from(min.x), f64::from(min.z));
    let (du, dv) = (
        (f64::from(max.x) - x0) / n as f64,
        (f64::from(max.z) - z0) / n as f64,
    );
    let band = SWEEP.min(f64::from(max.y) - f64::from(min.y));
    if band <= 0.0 {
        return (Vec::new(), du * dv);
    }
    let mut blocked = vec![false; n * n];
    let mut segments = Vec::new();
    for share in SLICES {
        let y = f64::from(min.y) + band * share;
        for solid in solids {
            segments.clear();
            slice(&solid.capped, y, &mut segments);
            if segments.is_empty() {
                continue;
            }
            for i in 0..n {
                for j in 0..n {
                    let k = i * n + j;
                    if blocked[k] {
                        continue;
                    }
                    let (x, z) = (x0 + (i as f64 + 0.5) * du, z0 + (j as f64 + 0.5) * dv);
                    if odd(&segments, x, z) {
                        blocked[k] = true;
                    }
                }
            }
        }
    }
    let mut free = Vec::new();
    for i in 0..n {
        for j in 0..n {
            if !blocked[i * n + j] {
                free.push([x0 + (i as f64 + 0.5) * du, z0 + (j as f64 + 0.5) * dv]);
            }
        }
    }
    (free, du * dv)
}

/// **What lies over a piece's free floor** ([`Overhead`]): `triangles` the
/// piece's drawn triangles (its shells and free floor, every shell capped,
/// sealed or not), `faces` the collider it would be given and `support` the
/// faces it would hold a Mech up by. `None` for a piece with no triangles.
#[must_use]
pub fn overhead(
    triangles: &[[Vector3; 3]],
    faces: &[[Vector3; 3]],
    support: &[[Vector3; 3]],
) -> Option<Overhead> {
    overhead_from(triangles, faces, support, None)
}

/// [`overhead`] with its heights (the roof, the lift, the jump, the least
/// clear and support) measured over `ground` in world units where it is
/// given, in place of the box's floor; the free floor is the box's floor's
/// as before (`RULE` 131: a piece standing on a slope, whose ground under
/// its roof stands higher than its box's floor).
#[must_use]
pub fn overhead_from(
    triangles: &[[Vector3; 3]],
    faces: &[[Vector3; 3]],
    support: &[[Vector3; 3]],
    ground: Option<f64>,
) -> Option<Overhead> {
    let parts = parts(triangles)?;
    let (cells, area) = free_cells(&parts.solids, parts.min, parts.max);
    let floor = ground.unwrap_or(f64::from(parts.min.y));
    let mut out = Overhead {
        free_floor: cells.len() as f64 * area / 1e4,
        under_floor: 0.0,
        lift_floor: 0.0,
        jump_floor: 0.0,
        least_clear: f64::INFINITY,
        least_support: f64::INFINITY,
    };
    let lowest = |list: &[[Vector3; 3]], x: f64, z: f64| -> Option<f64> {
        list.iter()
            .filter_map(|t| height_over(t, x, z))
            .min_by(f64::total_cmp)
    };
    for [x, z] in cells {
        let clear = lowest(faces, x, z);
        let held = lowest(support, x, z);
        if let Some(clear) = clear {
            out.least_clear = out.least_clear.min((clear - floor) / 100.0);
        }
        if let Some(held) = held {
            out.least_support = out.least_support.min((held - floor) / 100.0);
        }
        if let Some(clear) = clear
            && clear - floor > ROOF
        {
            out.under_floor += area / 1e4;
            if held.is_some_and(|held| held - floor <= LIFT) {
                out.lift_floor += area / 1e4;
            }
            if held.is_some_and(|held| held - clear < THIN && held - floor <= LIFT + JUMP) {
                out.jump_floor += area / 1e4;
            }
        }
    }
    Some(out)
}

/// The height of the triangle `t`'s plane over `(x, z)`, where `(x, z)`
/// lies in its plan; `None` for a triangle seen edge on from above.
fn height_over(t: &[Vector3; 3], x: f64, z: f64) -> Option<f64> {
    let p = |v: Vector3| [f64::from(v.x), f64::from(v.y), f64::from(v.z)];
    let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
    let area = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
    if area.abs() < 1e-6 {
        return None;
    }
    let u = ((b[0] - x) * (c[2] - z) - (c[0] - x) * (b[2] - z)) / area;
    let v = ((c[0] - x) * (a[2] - z) - (a[0] - x) * (c[2] - z)) / area;
    let w = 1.0 - u - v;
    (u >= 0.0 && v >= 0.0 && w >= 0.0).then(|| u * a[1] + v * b[1] + w * c[1])
}

/// **A piece's form with its open shells met from both sides** (`RULE` 123,
/// [`open_form`]).
#[derive(Debug, Clone, PartialEq)]
pub struct OpenForm {
    /// The collider: each sealed shell's triangles as [`collider`] gives
    /// them; each triangle of a shell that is not sealed twice, once each
    /// way, so the cull meets it from either side.
    pub faces: Vec<[Vector3; 3]>,
    /// The faces it holds a Mech up by: the upward ones of each shell wound
    /// out (an open shell by its capped volume's sign, as a sealed one), not
    /// an open shell's underside turned over.
    pub support: Vec<[Vector3; 3]>,
}

/// **A piece's open form** ([`OpenForm`]): every shell wound out by its
/// capped volume, its sealed shells' buried loops seated
/// ([`Seal::seats`]); a shell that is not sealed drawn both ways in the
/// collider and wound out alone in the support. Degenerate triangles are
/// left out.
#[must_use]
pub fn open_form(triangles: &[[Vector3; 3]], seal: &Seal) -> OpenForm {
    let seats: HashMap<(i64, i64, i64), Vector3> = seal
        .seats
        .iter()
        .map(|(from, to)| (quantise(*from), *to))
        .collect();
    let seat = |p: Vector3| seats.get(&quantise(p)).copied().unwrap_or(p);
    let (mut faces, mut out) = (Vec::new(), Vec::new());
    for shell in &seal.shells {
        let inward = shell.volume < 0.0;
        for &t in &shell.triangles {
            let tri = triangles[t].map(seat);
            let turned = [tri[0], tri[2], tri[1]];
            let wound = if inward { turned } else { tri };
            out.push(wound);
            faces.push(wound);
            if !shell.sealed {
                faces.push(if inward { tri } else { turned });
            }
        }
    }
    OpenForm {
        faces,
        support: crate::slender_boxes::upward(&out),
    }
}

/// **A closed surface cut by the plane at height `y`**: the segment, in
/// `(x, z)`, each triangle crossing it leaves there. A corner exactly at `y`
/// counts as below, so a shared edge is cut the same way from both sides.
fn slice(triangles: &[[[f64; 3]; 3]], y: f64, out: &mut Vec<[f64; 4]>) {
    for t in triangles {
        let above = t.map(|p| p[1] > y);
        let count = above.iter().filter(|a| **a).count();
        if count == 0 || count == 3 {
            continue;
        }
        let mut ends = [[0.0f64; 2]; 2];
        let mut found = 0;
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            if above[a] != above[b] && found < 2 {
                let (pa, pb) = (t[a], t[b]);
                let s = (y - pa[1]) / (pb[1] - pa[1]);
                ends[found] = [pa[0] + s * (pb[0] - pa[0]), pa[2] + s * (pb[2] - pa[2])];
                found += 1;
            }
        }
        if found == 2 {
            out.push([ends[0][0], ends[0][1], ends[1][0], ends[1][1]]);
        }
    }
}

/// Whether `(x, z)` is inside the closed outlines `segments` draw: an odd
/// count of them crossing the ray towards `+x`.
fn odd(segments: &[[f64; 4]], x: f64, z: f64) -> bool {
    let mut inside = false;
    for s in segments {
        if (s[1] > z) != (s[3] > z) {
            let at = s[0] + (z - s[1]) / (s[3] - s[1]) * (s[2] - s[0]);
            if at > x {
                inside = !inside;
            }
        }
    }
    inside
}

/// The point of the triangle `t` nearest `p` (Ericson's, by regions).
fn closest_point(p: [f64; 3], t: &[[f64; 3]; 3]) -> [f64; 3] {
    let [a, b, c] = *t;
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        a
    } else {
        let bp = sub(p, b);
        let (d3, d4) = (dot(ab, bp), dot(ac, bp));
        if d3 >= 0.0 && d4 <= d3 {
            b
        } else {
            let vc = d1 * d4 - d3 * d2;
            if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
                let v = d1 / (d1 - d3);
                add(a, scale(ab, v))
            } else {
                let cp = sub(p, c);
                let (d5, d6) = (dot(ab, cp), dot(ac, cp));
                if d6 >= 0.0 && d5 <= d6 {
                    c
                } else {
                    let vb = d5 * d2 - d1 * d6;
                    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
                        let w = d2 / (d2 - d6);
                        add(a, scale(ac, w))
                    } else {
                        let va = d3 * d6 - d5 * d4;
                        if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
                            let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
                            add(b, scale(sub(c, b), w))
                        } else {
                            let denom = 1.0 / (va + vb + vc);
                            let (v, w) = (vb * denom, vc * denom);
                            add(a, add(scale(ab, v), scale(ac, w)))
                        }
                    }
                }
            }
        }
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn det(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let cross = [
        b[1] * c[2] - b[2] * c[1],
        b[2] * c[0] - b[0] * c[2],
        b[0] * c[1] - b[1] * c[0],
    ];
    dot(a, cross)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// A quad's two triangles, wound so their normal points along `out`.
    fn quad(c: [Vector3; 4], out: [f32; 3]) -> [[Vector3; 3]; 2] {
        let n = {
            let (u, v) = (
                [c[1].x - c[0].x, c[1].y - c[0].y, c[1].z - c[0].z],
                [c[2].x - c[0].x, c[2].y - c[0].y, c[2].z - c[0].z],
            );
            [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ]
        };
        let pair = [[c[0], c[1], c[2]], [c[0], c[2], c[3]]];
        if n[0] * out[0] + n[1] * out[1] + n[2] * out[2] < 0.0 {
            pair.map(|t| [t[0], t[2], t[1]])
        } else {
            pair
        }
    }

    /// An axis box's faces wound out, those `skip` names (`-y`, `+y`, ...)
    /// left out.
    fn axis_box(lo: Vector3, hi: Vector3, skip: &[&str]) -> Vec<[Vector3; 3]> {
        let mut out = Vec::new();
        let faces: [(&str, [Vector3; 4], [f32; 3]); 6] = [
            (
                "-x",
                [
                    p(lo.x, lo.y, lo.z),
                    p(lo.x, hi.y, lo.z),
                    p(lo.x, hi.y, hi.z),
                    p(lo.x, lo.y, hi.z),
                ],
                [-1.0, 0.0, 0.0],
            ),
            (
                "+x",
                [
                    p(hi.x, lo.y, lo.z),
                    p(hi.x, hi.y, lo.z),
                    p(hi.x, hi.y, hi.z),
                    p(hi.x, lo.y, hi.z),
                ],
                [1.0, 0.0, 0.0],
            ),
            (
                "-y",
                [
                    p(lo.x, lo.y, lo.z),
                    p(hi.x, lo.y, lo.z),
                    p(hi.x, lo.y, hi.z),
                    p(lo.x, lo.y, hi.z),
                ],
                [0.0, -1.0, 0.0],
            ),
            (
                "+y",
                [
                    p(lo.x, hi.y, lo.z),
                    p(hi.x, hi.y, lo.z),
                    p(hi.x, hi.y, hi.z),
                    p(lo.x, hi.y, hi.z),
                ],
                [0.0, 1.0, 0.0],
            ),
            (
                "-z",
                [
                    p(lo.x, lo.y, lo.z),
                    p(hi.x, lo.y, lo.z),
                    p(hi.x, hi.y, lo.z),
                    p(lo.x, hi.y, lo.z),
                ],
                [0.0, 0.0, -1.0],
            ),
            (
                "+z",
                [
                    p(lo.x, lo.y, hi.z),
                    p(hi.x, lo.y, hi.z),
                    p(hi.x, hi.y, hi.z),
                    p(lo.x, hi.y, hi.z),
                ],
                [0.0, 0.0, 1.0],
            ),
        ];
        for (name, corners, normal) in faces {
            if !skip.contains(&name) {
                out.extend(quad(corners, normal));
            }
        }
        out
    }

    /// **A dome on legs**: an 80 m box from 7 m up to 20 m, carried by four
    /// 10 m legs open at the floor and at the top, their tops 20 cm into
    /// the dome (`top` the legs' top, world units).
    fn dome_on_legs(top: f32) -> Vec<[Vector3; 3]> {
        let mut out = axis_box(p(0.0, 700.0, 0.0), p(8_000.0, 2_000.0, 8_000.0), &[]);
        for (x, z) in [
            (500.0, 500.0),
            (6_500.0, 500.0),
            (500.0, 6_500.0),
            (6_500.0, 6_500.0),
        ] {
            out.extend(axis_box(
                p(x, 0.0, z),
                p(x + 1_000.0, top, z + 1_000.0),
                &["-y", "+y"],
            ));
        }
        out
    }

    #[test]
    fn a_closed_box_is_sealed() {
        let s = seal(&axis_box(
            p(0.0, 0.0, 0.0),
            p(1_000.0, 2_000.0, 3_000.0),
            &[],
        ))
        .expect("drawn");
        assert_eq!(s.shells.len(), 1);
        assert!(s.sealed);
        assert!(s.shells[0].volume > 0.0, "wound out");
        assert_eq!(s.shells[0].floor_loops + s.shells[0].exposed_loops, 0);
        assert!(
            s.free_floor < 1.0,
            "a solid holds no free floor: {}",
            s.free_floor
        );
        assert!(!selects(&s));
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_seal_fixture_holds() {
        // a_box_open_at_the_floor_is_sealed
        {
            let s = seal(&axis_box(
                p(0.0, 0.0, 0.0),
                p(1_000.0, 2_000.0, 3_000.0),
                &["-y"],
            ))
            .expect("drawn");
            assert!(s.sealed, "a_box_open_at_the_floor_is_sealed");
            assert_eq!(
                s.shells[0].floor_loops, 1,
                "a_box_open_at_the_floor_is_sealed"
            );
            assert!(
                s.shells[0].volume > 0.0,
                "a_box_open_at_the_floor_is_sealed: wound out, its floor capped"
            );
        }
        // a_box_open_at_its_top_is_not_sealed
        {
            let s = seal(&axis_box(
                p(0.0, 0.0, 0.0),
                p(1_000.0, 2_000.0, 3_000.0),
                &["+y"],
            ))
            .expect("drawn");
            assert!(!s.sealed, "a_box_open_at_its_top_is_not_sealed");
            assert_eq!(
                s.shells[0].exposed_loops, 1,
                "a_box_open_at_its_top_is_not_sealed"
            );
        }
        // a_leg_whose_top_is_in_the_dome_is_sealed
        // **A leg whose top loop is inside the dome it carries is sealed**, and
        // so is one whose top stops 20 cm under the dome; one a metre under it
        // is not.
        {
            for (top, sealed) in [(720.0, true), (680.0, true), (600.0, false)] {
                let s = seal(&dome_on_legs(top)).expect("drawn");
                assert_eq!(
                    s.shells.len(),
                    5,
                    "a_leg_whose_top_is_in_the_dome_is_sealed"
                );
                assert_eq!(
                    s.sealed, sealed,
                    "a_leg_whose_top_is_in_the_dome_is_sealed: legs' top {top}"
                );
                for leg in &s.shells[1..] {
                    assert_eq!(
                        leg.floor_loops, 1,
                        "a_leg_whose_top_is_in_the_dome_is_sealed"
                    );
                    assert_eq!(
                        leg.buried_loops,
                        usize::from(sealed),
                        "a_leg_whose_top_is_in_the_dome_is_sealed: legs' top {top}"
                    );
                    assert!(leg.volume > 0.0, "a_leg_whose_top_is_in_the_dome_is_sealed");
                }
            }
        }
    }

    /// **A leg's top 20 cm under the dome is seated into it**: a level
    /// segment through the slit (a Mech's sweep, 10 cm over the leg's top)
    /// passes the leg as drawn and is stopped by it seated; a leg whose top
    /// is inside the dome is not moved.
    #[test]
    fn a_leg_under_the_dome_is_seated_into_it() {
        assert!(seal(&dome_on_legs(720.0)).expect("drawn").seats.is_empty());
        let triangles = dome_on_legs(680.0);
        let s = seal(&triangles).expect("drawn");
        assert_eq!(s.seats.len(), 16, "four corners of four legs");
        for (from, to) in &s.seats {
            assert_eq!(from.y, 680.0);
            assert!((to.y - 710.0).abs() < 0.01, "{to:?}");
            assert_eq!((from.x, from.z), (to.x, to.z));
        }
        let faces = collider(&triangles, &s);
        let target = |faces: &[[Vector3; 3]]| mercs_sim::projectiles::Target {
            polygons: Some(mercs_sim::projectiles::PolygonRange {
                start: 0,
                count: faces.len() as u32,
            }),
            ..mercs_sim::projectiles::Target::boxed(
                0,
                p(4_000.0, 1_000.0, 4_000.0),
                p(4_000.0, 1_000.0, 4_000.0),
            )
        };
        let (from, to) = (p(-1_000.0, 690.0, 1_000.0), p(1_400.0, 690.0, 1_000.0));
        assert!(
            mercs_sim::projectiles::segment_hit(from, to, &target(&triangles), &triangles)
                .is_none(),
            "through the slit as drawn"
        );
        let hit = mercs_sim::projectiles::segment_hit(from, to, &target(&faces), &faces)
            .expect("stopped by the seated leg");
        assert!((hit.distance - 1_500.0).abs() < 1.0, "{}", hit.distance);
    }

    /// **The dome's free floor**: its 6,400 m2 footprint less the four legs'
    /// 400 m2 (to a raster cell), the dome over it higher than the sweep.
    #[test]
    fn the_dome_holds_a_wide_free_floor() {
        let s = seal(&dome_on_legs(720.0)).expect("drawn");
        assert!(
            (s.free_floor - 6_000.0).abs() < 150.0,
            "free floor {}",
            s.free_floor
        );
        assert!(selects(&s));
        // Its dome let down to 5 m: the sweep meets it everywhere.
        let mut low = axis_box(p(0.0, 500.0, 0.0), p(8_000.0, 2_000.0, 8_000.0), &[]);
        low.extend(axis_box(
            p(500.0, 0.0, 500.0),
            p(1_500.0, 520.0, 1_500.0),
            &["-y", "+y"],
        ));
        let s = seal(&low).expect("drawn");
        assert!(s.sealed);
        assert!(s.free_floor < 1.0, "free floor {}", s.free_floor);
    }

    /// **A hall with a doorway is not sealed**: the door's loop runs from
    /// the floor up its jambs to the lintel.
    #[test]
    fn a_hall_with_a_doorway_is_not_sealed() {
        let (x, y, z, a, b, d) = (2_000.0, 600.0, 3_000.0, 800.0, 1_200.0, 400.0);
        let mut hall = Vec::new();
        // The front wall (z 0) in cells round the door, the back wall
        // whole, cut on the same grid; the side walls cut at the lintel;
        // the roof in three strips; no floor.
        let xs = [0.0, a, b, x];
        let ys = [0.0, d, y];
        for i in 0..3 {
            for j in 0..2 {
                let door = i == 1 && j == 0;
                let (x0, x1, y0, y1) = (xs[i], xs[i + 1], ys[j], ys[j + 1]);
                if !door {
                    hall.extend(quad(
                        [
                            p(x0, y0, 0.0),
                            p(x1, y0, 0.0),
                            p(x1, y1, 0.0),
                            p(x0, y1, 0.0),
                        ],
                        [0.0, 0.0, -1.0],
                    ));
                }
                hall.extend(quad(
                    [p(x0, y0, z), p(x1, y0, z), p(x1, y1, z), p(x0, y1, z)],
                    [0.0, 0.0, 1.0],
                ));
            }
            hall.extend(quad(
                [
                    p(xs[i], y, 0.0),
                    p(xs[i + 1], y, 0.0),
                    p(xs[i + 1], y, z),
                    p(xs[i], y, z),
                ],
                [0.0, 1.0, 0.0],
            ));
        }
        for (wx, out) in [(0.0, -1.0), (x, 1.0)] {
            for j in 0..2 {
                hall.extend(quad(
                    [
                        p(wx, ys[j], 0.0),
                        p(wx, ys[j], z),
                        p(wx, ys[j + 1], z),
                        p(wx, ys[j + 1], 0.0),
                    ],
                    [out, 0.0, 0.0],
                ));
            }
        }
        let s = seal(&hall).expect("drawn");
        assert_eq!(s.shells.len(), 1);
        assert!(s.shells[0].consistent);
        assert_eq!(
            s.shells[0].exposed_loops, 1,
            "the floor's loop runs round the door"
        );
        assert!(!s.sealed);
        // Its door walled up, it is sealed (open at the floor alone).
        hall.extend(quad(
            [p(a, 0.0, 0.0), p(b, 0.0, 0.0), p(b, d, 0.0), p(a, d, 0.0)],
            [0.0, 0.0, -1.0],
        ));
        let s = seal(&hall).expect("drawn");
        assert!(s.sealed, "{:?}", s.shells);
    }

    /// **A sheet with no thickness is not sealed**: drawn one way it is open,
    /// drawn both ways it encloses nothing.
    #[test]
    fn a_sheet_with_no_thickness_is_not_sealed() {
        let sheet = quad(
            [
                p(0.0, 0.0, 0.0),
                p(1_000.0, 0.0, 0.0),
                p(1_000.0, 800.0, 0.0),
                p(0.0, 800.0, 0.0),
            ],
            [0.0, 0.0, 1.0],
        )
        .to_vec();
        let s = seal(&sheet).expect("drawn");
        assert!(!s.sealed);
        let mut both = sheet.clone();
        both.extend(sheet.iter().map(|t| [t[0], t[2], t[1]]));
        // Its diagonal is met by four triangles, so it is not consistent
        // either; and it encloses nothing.
        let s = seal(&both).expect("drawn");
        assert!(!s.shells[0].consistent);
        assert!(s.shells[0].volume.abs() < LEAST_VOLUME);
        assert!(!s.sealed);
    }

    /// **A sheet roof on four open posts** (`RULE` 123's form and measure):
    /// a 60 m square sheet, drawn facing up, on four 1 m posts open at both
    /// ends. Its posts' tops are in the air, so it is not sealed. At 8 m a
    /// Mech walking under it is lifted onto it; at 25 m one jumping under it
    /// is stood on it (a sheet has no thickness); at 35 m neither, and it is
    /// selected: every triangle met from both sides, the sheet's top alone
    /// held up.
    fn sheet_on_posts(h: f32) -> Vec<[Vector3; 3]> {
        let mut out = quad(
            [
                p(0.0, h, 0.0),
                p(6_000.0, h, 0.0),
                p(6_000.0, h, 6_000.0),
                p(0.0, h, 6_000.0),
            ],
            [0.0, 1.0, 0.0],
        )
        .to_vec();
        for (x, z) in [
            (0.0, 0.0),
            (5_900.0, 0.0),
            (0.0, 5_900.0),
            (5_900.0, 5_900.0),
        ] {
            out.extend(axis_box(
                p(x, 0.0, z),
                p(x + 100.0, h - 1.0, z + 100.0),
                &["-y", "+y"],
            ));
        }
        out
    }

    #[test]
    fn a_sheet_roof_on_posts_is_met_from_both_sides() {
        for (h, lift, jump, selected) in [
            (800.0, true, true, false),
            (2_500.0, false, true, false),
            (3_500.0, false, false, true),
        ] {
            let triangles = sheet_on_posts(h);
            let s = seal_measured(&triangles).expect("drawn");
            assert!(!s.sealed, "posts open in the air");
            assert!(s.shells.iter().all(|shell| shell.exposed_at_floor == 0));
            let form = open_form(&triangles, &s);
            assert_eq!(form.faces.len(), 2 * triangles.len(), "both ways");
            assert_eq!(form.support.len(), 2, "the sheet's top alone");
            let over = overhead(&triangles, &form.faces, &form.support).expect("drawn");
            assert!(over.free_floor > 3_400.0, "{over:?}");
            assert_eq!(over.lift_floor > 0.0, lift, "{h}: {over:?}");
            assert_eq!(over.jump_floor > 0.0, jump, "{h}: {over:?}");
            assert_eq!(
                crate::open_boxes::select(&triangles).is_some(),
                selected,
                "{h}"
            );
        }
        // Met from under the sheet as drawn both ways; one-sided, it is not.
        let triangles = sheet_on_posts(3_500.0);
        let form = open_form(&triangles, &seal_measured(&triangles).expect("drawn"));
        let target = |faces: &[[Vector3; 3]]| mercs_sim::projectiles::Target {
            polygons: Some(mercs_sim::projectiles::PolygonRange {
                start: 0,
                count: faces.len() as u32,
            }),
            ..mercs_sim::projectiles::Target::boxed(
                0,
                p(3_000.0, 1_750.0, 3_000.0),
                p(3_000.0, 1_750.0, 3_000.0),
            )
        };
        let (from, to) = (p(3_000.0, 300.0, 3_000.0), p(3_000.0, 5_000.0, 3_000.0));
        let hit = mercs_sim::projectiles::segment_hit(from, to, &target(&form.faces), &form.faces)
            .expect("met from under");
        assert!((hit.distance - 3_200.0).abs() < 1.0, "{}", hit.distance);
        assert!(
            mercs_sim::projectiles::segment_hit(from, to, &target(&triangles), &triangles)
                .is_none()
        );
    }

    /// **Two shells wound opposite ways are each wound out**, and a face
    /// drawn twice the same way is not consistent.
    #[test]
    fn two_shells_wound_opposite_ways_are_each_wound_out() {
        let out_box = axis_box(p(0.0, 0.0, 0.0), p(1_000.0, 1_000.0, 1_000.0), &[]);
        let in_box: Vec<_> = axis_box(p(3_000.0, 0.0, 0.0), p(4_000.0, 1_000.0, 1_000.0), &["-y"])
            .iter()
            .map(|t| [t[0], t[2], t[1]])
            .collect();
        let mut both = out_box.clone();
        both.extend(in_box.iter().copied());
        let s = seal(&both).expect("drawn");
        assert!(s.sealed);
        assert!(s.shells[0].volume > 0.0 && s.shells[1].volume < 0.0);
        let faces = collider(&both, &s);
        assert_eq!(faces.len(), both.len());
        let again = seal(&faces).expect("drawn");
        assert!(again.shells.iter().all(|shell| shell.volume > 0.0));
        let up = crate::slender_boxes::upward(&faces);
        assert_eq!(up.len(), 4, "the two tops");
        assert!(up.iter().flatten().all(|c| c.y == 1_000.0));
        let mut twice = out_box.clone();
        twice.push(out_box[0]);
        let s = seal(&twice).expect("drawn");
        assert!(!s.shells[0].consistent);
        assert!(!s.sealed);
    }
}
