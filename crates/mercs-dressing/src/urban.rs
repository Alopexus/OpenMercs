//! **The city's street props**: where they stand (the city maps' uplift,
//! `docs/PLAN_CITY_UPLIFT.md`).
//!
//! Not a scatter. A city map's slab ([`mercs_terrain::streets`]) is a grid of
//! sidewalk blocks, each street between two blocks two `STREET00` strips
//! laid mirror-image (their yellow edge lines meet as the centre line), and
//! each junction a cluster of `STREET01` tiles. So the props follow rules:
//!
//! - **the kerbs**: on every `STREET00` face, the line where its image's `v`
//!   is the kerb's centre ([`KERB_V`]; the recipe's kerb runs `0.725..0.759`
//!   down the image, the sidewalk from `0.778`), the sidewalk lying toward
//!   rising `v`;
//! - **lamps** every [`LAMP_SPACING`] along each kerb, just behind it, and
//!   between them hydrants, bins, benches and planters a little further back;
//!   **bollards** where a kerb meets a junction;
//! - **parked vehicles** in the gutter lane in front of each kerb, about half
//!   the bays taken, facing with the sidewalk on their right; and, the
//!   owner's evacuated city (2026-10-28), **a few abandoned** askew in the
//!   lane;
//! - a **sign** on alternate corners of each junction; no traffic lights
//!   (the owner recalls none in BattleTech's cities).
//!
//! Nothing stands within [`BUILDING_CLEARANCE`] of a structure's box, nor in
//! a junction but its own lights. World units are centimetres. Deterministic
//! from the scene's name and [`URBAN_VERSION`]. Pure, as [`crate::scatter`]
//! is: the client stands what this returns on the ground.

use mercs_terrain::mask::Footprint;
use mercs_terrain::streets::{StreetFace, StreetKind};

use crate::rng::{Rng, seed};

/// Bumped when a rule here moves any prop.
pub const URBAN_VERSION: u64 = 1;

/// The kerb's centre down `STREET00`'s image: the recipe's kerb rectangle
/// spans `0.725..0.759` (`mercs-texgen/recipes/paved/STREET00.json`).
pub const KERB_V: f64 = 0.742;

/// A lamp every 26 m along a kerb, 0.8 m behind its centre.
pub const LAMP_SPACING: f64 = 2_600.0;
const LAMP_BACK: f64 = 80.0;
/// The furniture's line, 1.6 m behind the kerb.
const FURNITURE_BACK: f64 = 160.0;
/// A parked vehicle's centre, 1.1 m in front of the kerb; a bay is 6.5 m.
const PARKED_OUT: f64 = 110.0;
const BAY: f64 = 650.0;
/// The owner, 2026-10-28: 30%, an evacuated city's.
const PARKED_SHARE: f32 = 0.30;
const VAN_SHARE: f32 = 0.2;
/// An abandoned vehicle's chance per kerb, and how far into the lane.
const ABANDONED_CHANCE: f32 = 0.12;
const ABANDONED_OUT: [f32; 2] = [280.0, 520.0];
/// Nothing along a kerb within 4 m of a junction but bollards; no vehicle
/// within 9 m.
const JUNCTION_CLEAR: f64 = 400.0;
const VEHICLE_JUNCTION_CLEAR: f64 = 900.0;
/// Bollards at a kerb's ends: three, 1.2 m apart, 0.5 m behind the kerb.
const BOLLARDS: usize = 3;
const BOLLARD_STEP: f64 = 120.0;
const BOLLARD_BACK: f64 = 50.0;
/// A junction's sign 1.5 m out from its corner on each axis, then 3 m
/// further along the kerb.
const CORNER_OUT: f64 = 150.0;
const SIGN_ALONG: f64 = 300.0;
/// Nothing within 1.5 m of a structure's box.
pub const BUILDING_CLEARANCE: f64 = 150.0;

/// What a street prop is. A prop's `facing` is its front; for the linear
/// ones (a fence panel, a jersey barrier, a sandbag wall) it is the way the
/// run goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum UrbanKind {
    Lamp,
    Sign,
    Car,
    Van,
    Bin,
    Hydrant,
    Bench,
    Planter,
    Bollard,
    /// A tree in a planter or a pit.
    Tree,
    /// A parking bay's concrete wheel stop.
    WheelStop,
    /// A 3 m panel of a compound's fence.
    Fence,
    /// A shipping container, 6.1 m by 2.4 m.
    Container,
    /// A storage tank, up to 5 m across.
    Tank,
    PipeRack,
    Crate,
    /// A compound's site cabin.
    Cabin,
    /// A 4 m concrete jersey barrier.
    Barrier,
    /// A run of sandbags.
    Sandbags,
    /// A military truck.
    Truck,
    Tent,
    Fountain,
}

impl UrbanKind {
    pub const ALL: [UrbanKind; 22] = [
        UrbanKind::Lamp,
        UrbanKind::Sign,
        UrbanKind::Car,
        UrbanKind::Van,
        UrbanKind::Bin,
        UrbanKind::Hydrant,
        UrbanKind::Bench,
        UrbanKind::Planter,
        UrbanKind::Bollard,
        UrbanKind::Tree,
        UrbanKind::WheelStop,
        UrbanKind::Fence,
        UrbanKind::Container,
        UrbanKind::Tank,
        UrbanKind::PipeRack,
        UrbanKind::Crate,
        UrbanKind::Cabin,
        UrbanKind::Barrier,
        UrbanKind::Sandbags,
        UrbanKind::Truck,
        UrbanKind::Tent,
        UrbanKind::Fountain,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            UrbanKind::Lamp => "lamp",
            UrbanKind::Sign => "sign",
            UrbanKind::Car => "car",
            UrbanKind::Van => "van",
            UrbanKind::Bin => "bin",
            UrbanKind::Hydrant => "hydrant",
            UrbanKind::Bench => "bench",
            UrbanKind::Planter => "planter",
            UrbanKind::Bollard => "bollard",
            UrbanKind::Tree => "tree",
            UrbanKind::WheelStop => "wheel-stop",
            UrbanKind::Fence => "fence",
            UrbanKind::Container => "container",
            UrbanKind::Tank => "tank",
            UrbanKind::PipeRack => "pipe-rack",
            UrbanKind::Crate => "crate",
            UrbanKind::Cabin => "cabin",
            UrbanKind::Barrier => "barrier",
            UrbanKind::Sandbags => "sandbags",
            UrbanKind::Truck => "truck",
            UrbanKind::Tent => "tent",
            UrbanKind::Fountain => "fountain",
        }
    }
}

/// One street prop: where it stands (`[x, z]`), which way its front faces
/// (a unit `[x, z]`), what it is, and a draw for its variant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UrbanPlacement {
    pub at: [f64; 2],
    pub facing: [f64; 2],
    pub kind: UrbanKind,
    pub variant: u32,
    /// Abandoned in the lane rather than parked (vehicles only).
    pub abandoned: bool,
}

/// A kerb: its centre line from `a` to `b`, and `out`, the unit direction
/// across it toward the sidewalk.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kerb {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub out: [f64; 2],
}

impl Kerb {
    #[must_use]
    pub fn length(&self) -> f64 {
        (self.b[0] - self.a[0]).hypot(self.b[1] - self.a[1])
    }

    /// The unit direction from `a` to `b`.
    #[must_use]
    pub fn along(&self) -> [f64; 2] {
        let l = self.length().max(f64::EPSILON);
        [(self.b[0] - self.a[0]) / l, (self.b[1] - self.a[1]) / l]
    }

    /// The point `s` along from `a` and `back` behind the kerb (negative:
    /// in front of it, in the road).
    #[must_use]
    pub fn at(&self, s: f64, back: f64) -> [f64; 2] {
        let d = self.along();
        [
            self.a[0] + d[0] * s + self.out[0] * back,
            self.a[1] + d[1] * s + self.out[1] * back,
        ]
    }
}

/// The world gradients of a face's `u` and `v` from its first three
/// corners, `[[du/dx, du/dz], [dv/dx, dv/dz]]`; `None` for a degenerate
/// face.
#[must_use]
pub fn uv_gradient(face: &StreetFace) -> Option<[[f64; 2]; 2]> {
    let (p, t) = (&face.corners, &face.uv);
    if p.len() < 3 || t.len() < 3 {
        return None;
    }
    let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
    let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1]];
    let det = e1[0] * e2[1] - e1[1] * e2[0];
    if det.abs() < 1e-9 {
        return None;
    }
    let grad = |axis: usize| {
        let (d1, d2) = (t[1][axis] - t[0][axis], t[2][axis] - t[0][axis]);
        [
            (d1 * e2[1] - d2 * e1[1]) / det,
            (d2 * e1[0] - d1 * e2[0]) / det,
        ]
    };
    Some([grad(0), grad(1)])
}

/// **The kerbs**: on each `STREET00` face, every line of `v = n + KERB_V`
/// that crosses it, clipped to the face.
#[must_use]
pub fn kerbs(faces: &[StreetFace]) -> Vec<Kerb> {
    let mut out = Vec::new();
    for face in faces.iter().filter(|f| f.kind == StreetKind::Edge) {
        let Some([_, dv]) = uv_gradient(face) else {
            continue;
        };
        let g = dv[0].hypot(dv[1]);
        if g <= 0.0 {
            continue;
        }
        let toward = [dv[0] / g, dv[1] / g];
        let low = face.uv.iter().map(|t| t[1]).fold(f64::INFINITY, f64::min);
        let high = face
            .uv
            .iter()
            .map(|t| t[1])
            .fold(f64::NEG_INFINITY, f64::max);
        let mut n = (low - KERB_V).ceil();
        while n + KERB_V <= high {
            let target = n + KERB_V;
            let mut ends: Vec<[f64; 2]> = Vec::new();
            let count = face.corners.len();
            for i in 0..count {
                let j = (i + 1) % count;
                let (vi, vj) = (face.uv[i][1], face.uv[j][1]);
                if (vi - target) * (vj - target) <= 0.0 && vi != vj {
                    let f = (target - vi) / (vj - vi);
                    let (p, q) = (face.corners[i], face.corners[j]);
                    let point = [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f];
                    if ends
                        .iter()
                        .all(|e| (e[0] - point[0]).hypot(e[1] - point[1]) > 1.0)
                    {
                        ends.push(point);
                    }
                }
            }
            if let [a, b, ..] = ends[..] {
                out.push(Kerb { a, b, out: toward });
            }
            n += 1.0;
        }
    }
    out
}

/// **The junctions**: the `STREET01` tiles gathered into touching clusters,
/// each by its box.
#[must_use]
pub fn junctions(faces: &[StreetFace]) -> Vec<Footprint> {
    let mut boxes: Vec<Footprint> = faces
        .iter()
        .filter(|f| f.kind == StreetKind::Road)
        .map(|f| bounds(&f.corners))
        .collect();
    // Merge any two that touch, until none do.
    const TOUCH: f64 = 50.0;
    let mut merged = true;
    while merged {
        merged = false;
        'outer: for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                let (a, b) = (boxes[i], boxes[j]);
                if a.min[0] <= b.max[0] + TOUCH
                    && b.min[0] <= a.max[0] + TOUCH
                    && a.min[1] <= b.max[1] + TOUCH
                    && b.min[1] <= a.max[1] + TOUCH
                {
                    boxes[i] = Footprint {
                        min: [a.min[0].min(b.min[0]), a.min[1].min(b.min[1])],
                        max: [a.max[0].max(b.max[0]), a.max[1].max(b.max[1])],
                    };
                    boxes.swap_remove(j);
                    merged = true;
                    break 'outer;
                }
            }
        }
    }
    boxes.sort_by(|a, b| {
        a.min[0]
            .total_cmp(&b.min[0])
            .then(a.min[1].total_cmp(&b.min[1]))
    });
    boxes
}

fn bounds(points: &[[f64; 2]]) -> Footprint {
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for p in points {
        for axis in 0..2 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    Footprint { min, max }
}

fn near_box(p: [f64; 2], b: &Footprint, clearance: f64) -> bool {
    p[0] >= b.min[0] - clearance
        && p[0] <= b.max[0] + clearance
        && p[1] >= b.min[1] - clearance
        && p[1] <= b.max[1] + clearance
}

fn unit(v: [f64; 2]) -> [f64; 2] {
    let l = v[0].hypot(v[1]).max(f64::EPSILON);
    [v[0] / l, v[1] / l]
}

fn turned(v: [f64; 2], radians: f64) -> [f64; 2] {
    let (s, c) = radians.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

/// **The street props of one scene**: `faces` its slab, `structures` its
/// buildings' boxes.
#[must_use]
pub fn place(scene: &str, faces: &[StreetFace], structures: &[Footprint]) -> Vec<UrbanPlacement> {
    let kerbs = kerbs(faces);
    let junctions = junctions(faces);
    let mut rng = Rng::new(seed(
        &["urban", &scene.to_ascii_lowercase()],
        &[URBAN_VERSION],
    ));
    let mut out: Vec<UrbanPlacement> = Vec::new();
    let in_junction = |p: [f64; 2], clear: f64| junctions.iter().any(|j| near_box(p, j, clear));
    let push = |out: &mut Vec<UrbanPlacement>, rng: &mut Rng, kind, at, facing, abandoned| {
        out.push(UrbanPlacement {
            at,
            facing,
            kind,
            variant: rng.below(1 << 16),
            abandoned,
        });
    };

    for (index, kerb) in kerbs.iter().enumerate() {
        let mut rng = rng.fork(index as u64);
        let length = kerb.length();
        let along = kerb.along();
        let to_road = [-kerb.out[0], -kerb.out[1]];
        // Lamps, and the furniture between each two.
        let first = (length % LAMP_SPACING) * 0.5 + LAMP_SPACING * 0.25;
        let mut s = first;
        while s < length {
            let lamp = kerb.at(s, LAMP_BACK);
            if !in_junction(lamp, JUNCTION_CLEAR) {
                push(&mut out, &mut rng, UrbanKind::Lamp, lamp, to_road, false);
            }
            let between = s + LAMP_SPACING * 0.5;
            if between < length {
                let roll = rng.unit();
                let kind = match roll {
                    r if r < 0.30 => Some(UrbanKind::Tree),
                    r if r < 0.42 => Some(UrbanKind::Hydrant),
                    r if r < 0.60 => Some(UrbanKind::Bin),
                    r if r < 0.74 => Some(UrbanKind::Bench),
                    r if r < 0.82 => Some(UrbanKind::Planter),
                    _ => None,
                };
                let at = kerb.at(between + f64::from(rng.signed()) * 200.0, FURNITURE_BACK);
                if let Some(kind) = kind
                    && !in_junction(at, JUNCTION_CLEAR)
                {
                    push(&mut out, &mut rng, kind, at, to_road, false);
                }
            }
            s += LAMP_SPACING;
        }
        // Bollards where each end meets a junction.
        for (end, inward) in [(0.0, 1.0), (length, -1.0)] {
            let corner = kerb.at(end, 0.0);
            if in_junction(corner, JUNCTION_CLEAR) {
                for k in 0..BOLLARDS {
                    let at = kerb.at(
                        end + inward * (JUNCTION_CLEAR + BOLLARD_STEP * k as f64),
                        BOLLARD_BACK,
                    );
                    push(&mut out, &mut rng, UrbanKind::Bollard, at, to_road, false);
                }
            }
        }
        // Parked vehicles, the sidewalk on their right: facing `along` if
        // `out` is `along` turned clockwise, else against it.
        let right = [along[1], -along[0]];
        let heading = if right[0] * kerb.out[0] + right[1] * kerb.out[1] > 0.0 {
            along
        } else {
            [-along[0], -along[1]]
        };
        let mut s = BAY * 0.5;
        while s < length {
            let at = kerb.at(s, -PARKED_OUT);
            if rng.unit() < PARKED_SHARE && !in_junction(at, VEHICLE_JUNCTION_CLEAR) {
                let kind = if rng.unit() < VAN_SHARE {
                    UrbanKind::Van
                } else {
                    UrbanKind::Car
                };
                let wobble = f64::from(rng.signed()) * 0.05;
                let shift = f64::from(rng.signed()) * 15.0;
                let at = [at[0] + to_road[0] * shift, at[1] + to_road[1] * shift];
                push(&mut out, &mut rng, kind, at, turned(heading, wobble), false);
            }
            s += BAY;
        }
        // Now and then one abandoned askew in the lane.
        if rng.unit() < ABANDONED_CHANCE && length > 2.0 * VEHICLE_JUNCTION_CLEAR {
            let s = rng.range(
                VEHICLE_JUNCTION_CLEAR as f32,
                (length - VEHICLE_JUNCTION_CLEAR) as f32,
            );
            let out_by = rng.range(ABANDONED_OUT[0], ABANDONED_OUT[1]);
            let at = kerb.at(f64::from(s), -f64::from(out_by));
            let kind = if rng.unit() < VAN_SHARE {
                UrbanKind::Van
            } else {
                UrbanKind::Car
            };
            let facing = turned(heading, f64::from(rng.signed()) * 0.6);
            push(&mut out, &mut rng, kind, at, facing, true);
        }
    }

    // A sign on alternate corners of each junction. No traffic lights: the
    // owner (2026-10-28) recalls none in BattleTech's cities, in any medium.
    for (index, j) in junctions.iter().enumerate() {
        let mut rng = rng.fork(1 << 32 | index as u64);
        let centre = [(j.min[0] + j.max[0]) * 0.5, (j.min[1] + j.max[1]) * 0.5];
        let corners = [
            [j.min[0], j.min[1]],
            [j.max[0], j.min[1]],
            [j.max[0], j.max[1]],
            [j.min[0], j.max[1]],
        ];
        for (k, corner) in corners.iter().enumerate() {
            let outward = unit([corner[0] - centre[0], corner[1] - centre[1]]);
            let sign_x = outward[0].signum();
            let sign_z = outward[1].signum();
            let at = [
                corner[0] + sign_x * CORNER_OUT,
                corner[1] + sign_z * CORNER_OUT,
            ];
            let facing = [-outward[0], -outward[1]];
            if k % 2 == 0 {
                // Further out along the kerb that runs in `z`.
                let sign_at = [at[0], at[1] + sign_z * SIGN_ALONG];
                push(&mut out, &mut rng, UrbanKind::Sign, sign_at, facing, false);
            }
        }
    }

    // The blocks' interiors, lot by lot.
    for (index, lot) in lots(scene, faces, structures).iter().enumerate() {
        let mut rng = rng.fork(2 << 32 | index as u64);
        fill_lot(lot, &mut rng, &mut out);
    }

    // Nothing in a building, and nothing outside the slab's junctions'
    // reach is filtered here: the kerbs carry the slab's own extent.
    out.retain(|p| {
        !structures
            .iter()
            .any(|b| near_box(p.at, b, BUILDING_CLEARANCE))
    });
    out
}

/// The blocks' free space is found on a 2 m grid.
const CELL: f64 = 200.0;
/// A walkway kept clear round each block's edge, and between two lots.
const BLOCK_MARGIN: f64 = 300.0;
const LOT_GAP: f64 = 200.0;
/// A lot's least side, its longest (a larger space is cut), and the least
/// side of a lot big enough for a parking lot, a plaza or a compound.
const LOT_LEAST: f64 = 800.0;
const LOT_MOST: f64 = 4_800.0;
const BIG_LOT: f64 = 1_600.0;
/// At most this many checkpoints in a city.
const CHECKPOINTS: usize = 2;
/// A block's openness, its share clear of buildings, from the least to the
/// most counted (bet1-bet3's blocks run 0.46 to 0.81); from the closest to
/// the most open, its uses and the chance a space past them is a garden.
const OPEN_RANGE: [f64; 2] = [0.45, 0.80];
const USES: [usize; 2] = [1, 4];
const GARDEN_SHARE: [f32; 2] = [0.25, 0.70];
/// The chance each use past a block's first is taken.
const EXTRA_USE: f32 = 0.9;

/// What a lot inside a block is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LotKind {
    /// Rows of bays with wheel stops, some taken, lamps at the aisles' ends.
    Parking,
    /// Trees in planters on a grid, benches and bins, a fountain in a big one.
    Plaza,
    /// A fenced yard of containers, tanks, pipe racks and crates, a cabin by
    /// its gate.
    Compound,
    /// The evacuated city's: staggered jersey barriers, sandbag walls,
    /// military trucks and tents.
    Checkpoint,
    /// A small lot: a few trees in planters and a bench.
    Garden,
}

/// A lot: its box and its use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lot {
    pub min: [f64; 2],
    pub max: [f64; 2],
    pub kind: LotKind,
}

/// **The blocks' lots**: each `SIDEWAL0` face is a block; its free space
/// (clear of every structure by [`BUILDING_CLEARANCE`], a walkway in from
/// its edge) is cut into the largest rectangles it holds, none longer than
/// [`LOT_MOST`], down to [`LOT_LEAST`], each given a use.
#[must_use]
pub fn lots(scene: &str, faces: &[StreetFace], structures: &[Footprint]) -> Vec<Lot> {
    let mut rng = Rng::new(seed(
        &["urban-lots", &scene.to_ascii_lowercase()],
        &[URBAN_VERSION],
    ));
    let blocks = blocks_of(faces);
    let mut checkpoints = 0;
    let mut out = Vec::new();
    // A block has a use or a few, as a city's do (the owner's MechWarrior 5
    // references, 2026-10-28): its largest space its main use, and the more
    // of it is open (its share clear of buildings, [`OPEN_RANGE`]) the more
    // of its next spaces take uses ([`USES`]) and gardens; the rest is open
    // sidewalk. Filling every space read as an industrial sprawl; one or two
    // uses a block, the owner found a little sparse.
    for block in &blocks {
        let mut used: Vec<LotKind> = Vec::new();
        let (spaces, share) = free_rectangles(block, structures);
        let open = ((share - OPEN_RANGE[0]) / (OPEN_RANGE[1] - OPEN_RANGE[0])).clamp(0.0, 1.0);
        let uses = USES[0] + (open * (USES[1] - USES[0]) as f64).round() as usize;
        let garden = GARDEN_SHARE[0] + (GARDEN_SHARE[1] - GARDEN_SHARE[0]) * open as f32;
        for (rank, (min, max)) in spaces.into_iter().enumerate() {
            let least = (max[0] - min[0]).min(max[1] - min[1]);
            let kind = if rank < uses && least >= BIG_LOT && (rank == 0 || rng.unit() < EXTRA_USE) {
                let mut kind = None;
                // A use the block has not had yet, while there is one.
                let fresh = |k: &LotKind| !used.contains(k) || used.len() >= 3;
                for _ in 0..8 {
                    let pick = match rng.unit() {
                        r if r < 0.05 && checkpoints < CHECKPOINTS => LotKind::Checkpoint,
                        r if r < 0.40 => LotKind::Parking,
                        r if r < 0.72 => LotKind::Plaza,
                        _ => LotKind::Compound,
                    };
                    if fresh(&pick) {
                        kind = Some(pick);
                        break;
                    }
                }
                kind
            } else if rng.unit() < garden {
                Some(LotKind::Garden)
            } else {
                None
            };
            if let Some(kind) = kind {
                if kind == LotKind::Checkpoint {
                    checkpoints += 1;
                }
                used.push(kind);
                out.push(Lot { min, max, kind });
            }
        }
    }
    out
}

/// **How open each block is**: the share of its grid (inside the walkway)
/// clear of every structure, in [`lots`]' order of blocks.
#[must_use]
pub fn openness(faces: &[StreetFace], structures: &[Footprint]) -> Vec<f64> {
    blocks_of(faces)
        .iter()
        .map(|block| free_rectangles(block, structures).1)
        .collect()
}

/// The slab's blocks, its `SIDEWAL0` faces' boxes, in a fixed order.
fn blocks_of(faces: &[StreetFace]) -> Vec<Footprint> {
    let mut blocks: Vec<Footprint> = faces
        .iter()
        .filter(|f| f.kind == StreetKind::Sidewalk)
        .map(|f| bounds(&f.corners))
        .collect();
    blocks.sort_by(|a, b| {
        a.min[0]
            .total_cmp(&b.min[0])
            .then(a.min[1].total_cmp(&b.min[1]))
    });
    blocks
}

/// A free rectangle of a block, its world `(min, max)`.
type Space = ([f64; 2], [f64; 2]);

/// The largest free rectangles of `block`, in world `(min, max)`, and the
/// share of its grid that was free before any was taken.
fn free_rectangles(block: &Footprint, structures: &[Footprint]) -> (Vec<Space>, f64) {
    let origin = [block.min[0] + BLOCK_MARGIN, block.min[1] + BLOCK_MARGIN];
    let nx = ((block.max[0] - block.min[0] - 2.0 * BLOCK_MARGIN) / CELL).floor();
    let nz = ((block.max[1] - block.min[1] - 2.0 * BLOCK_MARGIN) / CELL).floor();
    if nx < 1.0 || nz < 1.0 {
        return (Vec::new(), 0.0);
    }
    let (nx, nz) = (nx as usize, nz as usize);
    let centre = |i: usize, j: usize| {
        [
            origin[0] + (i as f64 + 0.5) * CELL,
            origin[1] + (j as f64 + 0.5) * CELL,
        ]
    };
    let mut free = vec![true; nx * nz];
    for j in 0..nz {
        for i in 0..nx {
            let c = centre(i, j);
            if structures
                .iter()
                .any(|s| near_box(c, s, BUILDING_CLEARANCE + CELL * 0.5))
            {
                free[j * nx + i] = false;
            }
        }
    }
    let share = free.iter().filter(|&&f| f).count() as f64 / free.len() as f64;
    let least = (LOT_LEAST / CELL).ceil() as usize;
    let most = (LOT_MOST / CELL).floor() as usize;
    let gap = (LOT_GAP / CELL).ceil() as usize;
    let mut out = Vec::new();
    while let Some((i0, j0, w, h)) = largest_free(&free, nx, nz, least) {
        let (w, h) = (w.min(most), h.min(most));
        out.push((
            [origin[0] + i0 as f64 * CELL, origin[1] + j0 as f64 * CELL],
            [
                origin[0] + (i0 + w) as f64 * CELL,
                origin[1] + (j0 + h) as f64 * CELL,
            ],
        ));
        for j in j0.saturating_sub(gap)..(j0 + h + gap).min(nz) {
            for i in i0.saturating_sub(gap)..(i0 + w + gap).min(nx) {
                free[j * nx + i] = false;
            }
        }
    }
    (out, share)
}

/// The free rectangle of most area whose sides are both at least `least`
/// cells: `(column, row, width, height)`, the maximal rectangles of each
/// row's histogram considered.
fn largest_free(
    free: &[bool],
    nx: usize,
    nz: usize,
    least: usize,
) -> Option<(usize, usize, usize, usize)> {
    let mut heights = vec![0usize; nx];
    let mut best: Option<(usize, (usize, usize, usize, usize))> = None;
    for j in 0..nz {
        for i in 0..nx {
            heights[i] = if free[j * nx + i] { heights[i] + 1 } else { 0 };
        }
        // Every maximal rectangle standing on row `j`, by a stack.
        let mut stack: Vec<usize> = Vec::new();
        for i in 0..=nx {
            let h = if i < nx { heights[i] } else { 0 };
            while let Some(&top) = stack.last() {
                if heights[top] < h {
                    break;
                }
                stack.pop();
                let height = heights[top];
                let left = stack.last().map_or(0, |&s| s + 1);
                let width = i - left;
                if height >= least && width >= least {
                    let area = height * width;
                    if best.is_none_or(|(a, _)| area > a) {
                        best = Some((area, (left, j + 1 - height, width, height)));
                    }
                }
            }
            stack.push(i);
        }
    }
    best.map(|(_, r)| r)
}

/// Bays 2.6 m wide and 5.5 m deep either side of a 6.5 m aisle.
const BAY_WIDTH: f64 = 260.0;
const BAY_DEPTH: f64 = 550.0;
const AISLE: f64 = 650.0;
/// A plaza's trees every 12 m, a fountain in one of more than 900 m².
const PLAZA_STEP: f64 = 1_200.0;
const FOUNTAIN_AREA: f64 = 9_000_000.0;
/// A fence panel's length, and a compound's gate.
const FENCE_PANEL: f64 = 300.0;
const GATE: f64 = 700.0;
/// A compound's yard is laid in 8 m cells.
const YARD_CELL: f64 = 800.0;

/// **Fill one lot** by its use.
fn fill_lot(lot: &Lot, rng: &mut Rng, out: &mut Vec<UrbanPlacement>) {
    let size = [lot.max[0] - lot.min[0], lot.max[1] - lot.min[1]];
    // The lot's long axis is `along`, its short `across`.
    let (along, across, length, depth) = if size[0] >= size[1] {
        ([1.0, 0.0], [0.0, 1.0], size[0], size[1])
    } else {
        ([0.0, 1.0], [1.0, 0.0], size[1], size[0])
    };
    let at = |s: f64, t: f64| {
        [
            lot.min[0] + along[0] * s + across[0] * t,
            lot.min[1] + along[1] * s + across[1] * t,
        ]
    };
    let mut put = |kind, at, facing: [f64; 2], rng: &mut Rng| {
        out.push(UrbanPlacement {
            at,
            facing,
            kind,
            variant: rng.below(1 << 16),
            abandoned: false,
        });
    };
    let back = |v: [f64; 2]| [-v[0], -v[1]];
    match lot.kind {
        LotKind::Parking => {
            let module = 2.0 * BAY_DEPTH + AISLE;
            let rows = (depth / module).floor().max(1.0) as usize;
            let bays = ((length - 2.0 * 100.0) / BAY_WIDTH).floor() as usize;
            let spare = (depth - rows as f64 * module).max(0.0) * 0.5;
            for m in 0..rows {
                let base = spare + m as f64 * module;
                // Two rows of bays, noses away from the aisle between them.
                for (centre, nose) in [
                    (base + BAY_DEPTH * 0.5, back(across)),
                    (base + BAY_DEPTH + AISLE + BAY_DEPTH * 0.5, across),
                ] {
                    if centre + BAY_DEPTH * 0.5 > depth {
                        continue;
                    }
                    for b in 0..bays {
                        let s = 100.0 + (b as f64 + 0.5) * BAY_WIDTH;
                        let bay = at(s, centre);
                        let stop = [
                            bay[0] + nose[0] * (BAY_DEPTH * 0.5 - 60.0),
                            bay[1] + nose[1] * (BAY_DEPTH * 0.5 - 60.0),
                        ];
                        put(UrbanKind::WheelStop, stop, nose, rng);
                        if rng.unit() < PARKED_SHARE {
                            let kind = if rng.unit() < VAN_SHARE {
                                UrbanKind::Van
                            } else {
                                UrbanKind::Car
                            };
                            let facing = turned(nose, f64::from(rng.signed()) * 0.06);
                            put(kind, bay, facing, rng);
                        }
                    }
                }
                // A lamp at each end of the aisle.
                let aisle = base + BAY_DEPTH + AISLE * 0.5;
                if aisle < depth {
                    for s in [60.0, length - 60.0] {
                        put(UrbanKind::Lamp, at(s, aisle), across, rng);
                    }
                }
            }
        }
        LotKind::Plaza => {
            let centre = at(length * 0.5, depth * 0.5);
            let fountain = length * depth >= FOUNTAIN_AREA;
            if fountain {
                put(UrbanKind::Fountain, centre, along, rng);
            }
            let columns = ((length - PLAZA_STEP) / PLAZA_STEP).floor().max(0.0) as usize + 1;
            let rows = ((depth - PLAZA_STEP) / PLAZA_STEP).floor().max(0.0) as usize + 1;
            let start = [
                (length - (columns - 1) as f64 * PLAZA_STEP) * 0.5,
                (depth - (rows - 1) as f64 * PLAZA_STEP) * 0.5,
            ];
            for r in 0..rows {
                for c in 0..columns {
                    let p = at(
                        start[0] + c as f64 * PLAZA_STEP,
                        start[1] + r as f64 * PLAZA_STEP,
                    );
                    if fountain && (p[0] - centre[0]).hypot(p[1] - centre[1]) < 700.0 {
                        continue;
                    }
                    put(UrbanKind::Tree, p, along, rng);
                    if (r + c) % 2 == 0 {
                        let to_centre = unit([centre[0] - p[0], centre[1] - p[1]]);
                        let bench = [p[0] + to_centre[0] * 180.0, p[1] + to_centre[1] * 180.0];
                        put(UrbanKind::Bench, bench, to_centre, rng);
                    }
                }
            }
            for (s, t) in [(80.0, 80.0), (length - 80.0, depth - 80.0)] {
                put(UrbanKind::Bin, at(s, t), across, rng);
            }
        }
        LotKind::Compound => {
            // The fence round it, a gate in one side.
            let gate_side = rng.below(4) as usize;
            let corners = [
                at(0.0, 0.0),
                at(length, 0.0),
                at(length, depth),
                at(0.0, depth),
            ];
            for side in 0..4 {
                let (a, b) = (corners[side], corners[(side + 1) % 4]);
                let run = (b[0] - a[0]).hypot(b[1] - a[1]);
                let dir = unit([b[0] - a[0], b[1] - a[1]]);
                let panels = (run / FENCE_PANEL).floor() as usize;
                for k in 0..panels {
                    let s = (k as f64 + 0.5) * FENCE_PANEL;
                    if side == gate_side && (s - run * 0.5).abs() < GATE * 0.5 {
                        continue;
                    }
                    put(
                        UrbanKind::Fence,
                        [a[0] + dir[0] * s, a[1] + dir[1] * s],
                        dir,
                        rng,
                    );
                }
                if side == gate_side {
                    // Into the yard, whichever way round the corners go.
                    let middle = at(length * 0.5, depth * 0.5);
                    let mut inward = turned(dir, std::f64::consts::FRAC_PI_2);
                    if inward[0] * (middle[0] - a[0]) + inward[1] * (middle[1] - a[1]) < 0.0 {
                        inward = back(inward);
                    }
                    let mid = [
                        a[0] + dir[0] * (run * 0.5 + GATE),
                        a[1] + dir[1] * (run * 0.5 + GATE),
                    ];
                    let cabin = [mid[0] + inward[0] * 300.0, mid[1] + inward[1] * 300.0];
                    put(UrbanKind::Cabin, cabin, back(inward), rng);
                }
            }
            // The yard, cell by cell, clear of the fence.
            let cells = [
                ((length - 600.0) / YARD_CELL).floor().max(0.0) as usize,
                ((depth - 600.0) / YARD_CELL).floor().max(0.0) as usize,
            ];
            for c in 0..cells[0] {
                for r in 0..cells[1] {
                    let p = at(
                        300.0 + (c as f64 + 0.5) * YARD_CELL,
                        300.0 + (r as f64 + 0.5) * YARD_CELL,
                    );
                    let kind = match rng.unit() {
                        x if x < 0.38 => Some(UrbanKind::Container),
                        x if x < 0.56 => Some(UrbanKind::Tank),
                        x if x < 0.70 => Some(UrbanKind::PipeRack),
                        x if x < 0.84 => Some(UrbanKind::Crate),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        put(kind, p, along, rng);
                    }
                }
            }
        }
        LotKind::Checkpoint => {
            // Two or three staggered lines of barriers across the lot.
            let lines = 2 + rng.below(2) as usize;
            for l in 0..lines {
                let s = length * (l as f64 + 1.0) / (lines as f64 + 1.0);
                let offset = if l % 2 == 0 { 0.0 } else { 300.0 };
                let mut t = 200.0 + offset;
                while t < depth - 200.0 {
                    put(UrbanKind::Barrier, at(s, t), across, rng);
                    t += 600.0;
                }
            }
            // Sandbag walls at two corners, a truck or two, a tent.
            for (s, t) in [(250.0, 250.0), (length - 250.0, depth - 250.0)] {
                put(UrbanKind::Sandbags, at(s, t), along, rng);
                put(UrbanKind::Sandbags, at(s, t + 150.0), across, rng);
            }
            let trucks = 1 + rng.below(2) as usize;
            for k in 0..trucks {
                put(
                    UrbanKind::Truck,
                    at(length * 0.25 + k as f64 * 450.0, depth * 0.5),
                    turned(along, f64::from(rng.signed()) * 0.2),
                    rng,
                );
            }
            put(UrbanKind::Tent, at(length * 0.75, depth * 0.5), across, rng);
        }
        LotKind::Garden => {
            let trees = ((length / PLAZA_STEP).floor() as usize).clamp(1, 4);
            for k in 0..trees {
                let s = length * (k as f64 + 0.5) / trees as f64;
                put(UrbanKind::Tree, at(s, depth * 0.5), along, rng);
            }
            if rng.unit() < 0.5 {
                put(UrbanKind::Bench, at(length * 0.5, depth * 0.2), across, rng);
            }
        }
    }
}

/// **The city's edge** (the plan's fifth layer: "trees and hedges along the
/// slab's edge into the grass"): what stands just outside the slab, where
/// paving met lawn in a hard straight line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgePlacement {
    pub at: [f64; 2],
    /// Along the edge, a unit `[x, z]`.
    pub along: [f64; 2],
    /// A tree; otherwise one shrub of a hedge.
    pub tree: bool,
    pub variant: u32,
}

/// A hedge's shrubs apart, and how far out from the slab's edge.
const HEDGE_STEP: f64 = 130.0;
const HEDGE_OUT: f64 = 160.0;
/// A hedge's runs and the gaps between them, from the least to the most.
const HEDGE_RUN: [f64; 2] = [800.0, 2_200.0];
const HEDGE_GAP: [f64; 2] = [300.0, 900.0];
/// The trees apart along the edge, how far out, and the share of their
/// places taken.
const EDGE_TREE_STEP: [f64; 2] = [900.0, 1_500.0];
const EDGE_TREE_OUT: [f64; 2] = [450.0, 800.0];
const EDGE_TREE_SHARE: f32 = 0.75;

/// **The slab's outline**: each face's side no other face shares (to the
/// unit), and the unit direction out of the slab across it.
#[must_use]
pub fn outline(faces: &[StreetFace]) -> Vec<([f64; 2], [f64; 2], [f64; 2])> {
    let key = |p: [f64; 2]| (p[0].round() as i64, p[1].round() as i64);
    let mut uses: std::collections::HashMap<Side, u32> = std::collections::HashMap::new();
    let sides = |face: &StreetFace| {
        let n = face.corners.len();
        (0..n)
            .map(|k| (face.corners[k], face.corners[(k + 1) % n]))
            .collect::<Vec<_>>()
    };
    for face in faces {
        for (a, b) in sides(face) {
            let (ka, kb) = (key(a), key(b));
            *uses
                .entry(if ka < kb { (ka, kb) } else { (kb, ka) })
                .or_default() += 1;
        }
    }
    let mut out = Vec::new();
    for face in faces {
        let n = face.corners.len() as f64;
        let centre = [
            face.corners.iter().map(|c| c[0]).sum::<f64>() / n,
            face.corners.iter().map(|c| c[1]).sum::<f64>() / n,
        ];
        for (a, b) in sides(face) {
            let (ka, kb) = (key(a), key(b));
            if uses[&if ka < kb { (ka, kb) } else { (kb, ka) }] != 1 {
                continue;
            }
            let along = unit([b[0] - a[0], b[1] - a[1]]);
            let mut normal = [along[1], -along[0]];
            let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
            if (mid[0] - centre[0]) * normal[0] + (mid[1] - centre[1]) * normal[1] < 0.0 {
                normal = [-normal[0], -normal[1]];
            }
            out.push((a, b, normal));
        }
    }
    out
}

/// A face's side by its two corners, rounded to the unit, the lesser first.
type Side = ((i64, i64), (i64, i64));

/// Whether `p` lies on the slab (inside any face).
fn on_slab(p: [f64; 2], faces: &[StreetFace]) -> bool {
    faces.iter().any(|face| {
        let c = &face.corners;
        let mut inside = false;
        let mut j = c.len() - 1;
        for i in 0..c.len() {
            if (c[i][1] > p[1]) != (c[j][1] > p[1])
                && p[0] < (c[j][0] - c[i][0]) * (p[1] - c[i][1]) / (c[j][1] - c[i][1]) + c[i][0]
            {
                inside = !inside;
            }
            j = i;
        }
        inside
    })
}

/// **The city's edge**: along the slab's outline ([`outline`]), a hedge in
/// runs with gaps [`HEDGE_OUT`] out, and trees further out among them,
/// none on the slab nor within [`BUILDING_CLEARANCE`] of a structure.
#[must_use]
pub fn edge(scene: &str, faces: &[StreetFace], structures: &[Footprint]) -> Vec<EdgePlacement> {
    let mut rng = Rng::new(seed(
        &["urban-edge", &scene.to_ascii_lowercase()],
        &[URBAN_VERSION],
    ));
    let mut out = Vec::new();
    for (index, (a, b, normal)) in outline(faces).into_iter().enumerate() {
        let mut rng = rng.fork(index as u64);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let along = unit([b[0] - a[0], b[1] - a[1]]);
        let at = |s: f64, out: f64| {
            [
                a[0] + along[0] * s + normal[0] * out,
                a[1] + along[1] * s + normal[1] * out,
            ]
        };
        // The hedge: runs and gaps from a random start.
        let mut s = rng.range(0.0, HEDGE_GAP[1] as f32) as f64;
        while s < length {
            let run = rng.range(HEDGE_RUN[0] as f32, HEDGE_RUN[1] as f32) as f64;
            let end = (s + run).min(length);
            while s < end {
                out.push(EdgePlacement {
                    at: at(s, HEDGE_OUT + f64::from(rng.signed()) * 20.0),
                    along,
                    tree: false,
                    variant: rng.below(1 << 16),
                });
                s += HEDGE_STEP;
            }
            s = end + rng.range(HEDGE_GAP[0] as f32, HEDGE_GAP[1] as f32) as f64;
        }
        // The trees behind it.
        let mut s = rng.range(0.0, EDGE_TREE_STEP[0] as f32) as f64;
        while s < length {
            if rng.unit() < EDGE_TREE_SHARE {
                let out_by = rng.range(EDGE_TREE_OUT[0] as f32, EDGE_TREE_OUT[1] as f32) as f64;
                out.push(EdgePlacement {
                    at: at(s, out_by),
                    along,
                    tree: true,
                    variant: rng.below(1 << 16),
                });
            }
            s += rng.range(EDGE_TREE_STEP[0] as f32, EDGE_TREE_STEP[1] as f32) as f64;
        }
    }
    out.retain(|p| {
        !on_slab(p.at, faces)
            && !structures
                .iter()
                .any(|b| near_box(p.at, b, BUILDING_CLEARANCE))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `STREET00` strip along `x` from 0 to `length`, 13 m wide in `z`
    /// from `z0`, `v` rising with `z` (the sidewalk at `+z`) when `rising`.
    fn strip(z0: f64, length: f64, rising: bool) -> StreetFace {
        let (v0, v1) = if rising { (15.0, 16.0) } else { (16.0, 15.0) };
        StreetFace {
            kind: StreetKind::Edge,
            corners: vec![
                [0.0, z0],
                [length, z0],
                [length, z0 + 1_300.0],
                [0.0, z0 + 1_300.0],
            ],
            uv: vec![[0.0, v0], [8.0, v0], [8.0, v1], [0.0, v1]],
        }
    }

    fn tile(x: f64, z: f64) -> StreetFace {
        StreetFace {
            kind: StreetKind::Road,
            corners: vec![
                [x, z],
                [x + 1_300.0, z],
                [x + 1_300.0, z + 1_300.0],
                [x, z + 1_300.0],
            ],
            uv: vec![[15.0, 15.0], [16.0, 15.0], [16.0, 16.0], [15.0, 16.0]],
        }
    }

    #[test]
    fn the_kerb_is_where_the_image_puts_it() {
        let kerbs = kerbs(&[strip(0.0, 10_000.0, true)]);
        assert_eq!(kerbs.len(), 1);
        let k = kerbs[0];
        for p in [k.a, k.b] {
            assert!((p[1] - KERB_V * 1_300.0).abs() < 1e-6, "{p:?}");
        }
        assert!(
            (k.out[1] - 1.0).abs() < 1e-9,
            "toward rising v: {:?}",
            k.out
        );
        assert!((k.length() - 10_000.0).abs() < 1e-6);
    }

    #[test]
    fn a_mirrored_strip_has_its_sidewalk_the_other_way() {
        let kerbs = kerbs(&[strip(0.0, 10_000.0, false)]);
        assert_eq!(kerbs.len(), 1);
        assert!((kerbs[0].out[1] + 1.0).abs() < 1e-9);
        assert!((kerbs[0].a[1] - (1.0 - KERB_V) * 1_300.0).abs() < 1e-6);
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_four_tile_junction_holds() {
        // four_tiles_make_one_junction
        {
            let faces = [
                tile(0.0, 0.0),
                tile(1_300.0, 0.0),
                tile(0.0, 1_300.0),
                tile(1_300.0, 1_300.0),
                tile(9_000.0, 0.0),
            ];
            let j = junctions(&faces);
            assert_eq!(j.len(), 2, "four_tiles_make_one_junction");
            assert_eq!(j[0].min, [0.0, 0.0], "four_tiles_make_one_junction");
            assert_eq!(j[0].max, [2_600.0, 2_600.0], "four_tiles_make_one_junction");
        }
        // a_junction_has_two_signs
        {
            let faces = [
                tile(0.0, 0.0),
                tile(1_300.0, 0.0),
                tile(0.0, 1_300.0),
                tile(1_300.0, 1_300.0),
            ];
            let placed = place("test", &faces, &[]);
            assert_eq!(placed.len(), 2, "a_junction_has_two_signs");
            assert!(
                placed.iter().all(|p| p.kind == UrbanKind::Sign),
                "a_junction_has_two_signs"
            );
        }
    }

    #[test]
    fn lamps_stand_behind_the_kerb_at_their_spacing() {
        let placed = place("test", &[strip(0.0, 20_000.0, true)], &[]);
        let mut lamps: Vec<_> = placed
            .iter()
            .filter(|p| p.kind == UrbanKind::Lamp)
            .collect();
        lamps.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
        assert!(lamps.len() >= 7, "{}", lamps.len());
        for pair in lamps.windows(2) {
            assert!((pair[1].at[0] - pair[0].at[0] - LAMP_SPACING).abs() < 1e-6);
        }
        let kerb_z = KERB_V * 1_300.0;
        for lamp in &lamps {
            assert!((lamp.at[1] - (kerb_z + LAMP_BACK)).abs() < 1e-6);
            assert!(lamp.facing[1] < -0.99, "facing the road");
        }
        // Parked vehicles in front of the kerb, in the road.
        for v in placed
            .iter()
            .filter(|p| matches!(p.kind, UrbanKind::Car | UrbanKind::Van))
        {
            assert!(v.at[1] < kerb_z, "{v:?}");
        }
    }

    #[test]
    fn nothing_stands_in_a_building() {
        let building = Footprint {
            min: [5_000.0, 0.0],
            max: [9_000.0, 3_000.0],
        };
        let placed = place("test", &[strip(0.0, 20_000.0, true)], &[building]);
        assert!(!placed.is_empty());
        assert!(
            placed
                .iter()
                .all(|p| !near_box(p.at, &building, BUILDING_CLEARANCE))
        );
    }

    fn block(size: f64) -> StreetFace {
        StreetFace {
            kind: StreetKind::Sidewalk,
            corners: vec![[0.0, 0.0], [size, 0.0], [size, size], [0.0, size]],
            uv: vec![[0.0, 0.0], [16.0, 0.0], [16.0, 16.0], [0.0, 16.0]],
        }
    }

    #[test]
    fn the_largest_free_rectangle_is_found() {
        // 6 by 4, a wall down column 2: the right part, 3 wide, is largest.
        let mut free = vec![true; 24];
        for j in 0..4 {
            free[j * 6 + 2] = false;
        }
        assert_eq!(largest_free(&free, 6, 4, 1), Some((3, 0, 3, 4)));
        assert_eq!(largest_free(&free, 6, 4, 5), None);
    }

    #[test]
    fn lots_keep_clear_of_buildings_and_of_each_other() {
        let building = Footprint {
            min: [4_000.0, 4_000.0],
            max: [9_000.0, 7_000.0],
        };
        let lots = lots("test", &[block(20_000.0)], &[building]);
        assert!(lots.len() >= 4, "{}", lots.len());
        for (i, a) in lots.iter().enumerate() {
            assert!(a.max[0] - a.min[0] >= LOT_LEAST - 1e-6);
            assert!(a.max[1] - a.min[1] >= LOT_LEAST - 1e-6);
            assert!(a.max[0] - a.min[0] <= LOT_MOST + 1e-6);
            let overlaps = |b: &Footprint, by: f64| {
                a.min[0] < b.max[0] + by
                    && b.min[0] - by < a.max[0]
                    && a.min[1] < b.max[1] + by
                    && b.min[1] - by < a.max[1]
            };
            assert!(!overlaps(&building, BUILDING_CLEARANCE), "{a:?}");
            for b in &lots[i + 1..] {
                assert!(
                    !overlaps(
                        &Footprint {
                            min: b.min,
                            max: b.max
                        },
                        0.0
                    ),
                    "{a:?} {b:?}"
                );
            }
        }
    }

    #[test]
    fn every_lot_is_filled_inside_itself() {
        let lots = lots("test", &[block(20_000.0)], &[]);
        for lot in &lots {
            let mut out = Vec::new();
            fill_lot(lot, &mut Rng::new(7), &mut out);
            for p in &out {
                assert!(
                    p.at[0] >= lot.min[0] - 1.0
                        && p.at[0] <= lot.max[0] + 1.0
                        && p.at[1] >= lot.min[1] - 1.0
                        && p.at[1] <= lot.max[1] + 1.0,
                    "{:?} {p:?} outside {lot:?}",
                    lot.kind
                );
            }
        }
    }

    #[test]
    fn the_same_scene_places_the_same() {
        let faces = [strip(0.0, 20_000.0, true), strip(-1_300.0, 20_000.0, false)];
        assert_eq!(
            place("bet1scn1", &faces, &[]),
            place("bet1scn1", &faces, &[])
        );
        assert_ne!(
            place("bet1scn1", &faces, &[]),
            place("bet2scn1", &faces, &[])
        );
    }

    /// **The city's edge**: a square slab of four faces has an outline of
    /// its four outer sides only, each facing out; its hedge and trees
    /// stand outside it, in runs with gaps, the trees further out; and the
    /// same scene places the same edge.
    #[test]
    fn the_edge_rings_the_slab_outside_it() {
        let quad = |x0: f64, z0: f64, x1: f64, z1: f64| StreetFace {
            kind: StreetKind::Sidewalk,
            corners: vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1]],
            uv: vec![[0.0, 0.0]; 4],
        };
        let faces = vec![
            quad(0.0, 0.0, 5_000.0, 5_000.0),
            quad(5_000.0, 0.0, 10_000.0, 5_000.0),
            quad(0.0, 5_000.0, 5_000.0, 10_000.0),
            quad(5_000.0, 5_000.0, 10_000.0, 10_000.0),
        ];
        let sides = outline(&faces);
        assert_eq!(sides.len(), 8, "two outer sides per face");
        for (a, b, normal) in &sides {
            let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
            let out = [mid[0] + normal[0] * 10.0, mid[1] + normal[1] * 10.0];
            assert!(!(0.0..=10_000.0).contains(&out[0]) || !(0.0..=10_000.0).contains(&out[1]));
        }
        let edge = edge("bet1scn1", &faces, &[]);
        assert_eq!(edge, super::edge("bet1scn1", &faces, &[]));
        let (trees, hedge): (Vec<_>, Vec<_>) = edge.iter().partition(|p| p.tree);
        // About 40 m of the outline's 40 m a side, less the gaps.
        assert!(
            hedge.len() > 120 && hedge.len() < 300,
            "{} shrubs",
            hedge.len()
        );
        assert!(
            trees.len() > 10 && trees.len() < 45,
            "{} trees",
            trees.len()
        );
        let outside = |p: &EdgePlacement, least: f64| {
            let dx = (-p.at[0]).max(p.at[0] - 10_000.0);
            let dz = (-p.at[1]).max(p.at[1] - 10_000.0);
            dx.max(dz) >= least
        };
        assert!(hedge.iter().all(|p| outside(p, HEDGE_OUT - 25.0)));
        assert!(trees.iter().all(|p| outside(p, EDGE_TREE_OUT[0] - 1.0)));
        // A gap somewhere along the south side: the hedge is not one wall.
        let mut south: Vec<f64> = hedge
            .iter()
            .filter(|p| p.at[1] < 0.0)
            .map(|p| p.at[0])
            .collect();
        south.sort_by(f64::total_cmp);
        assert!(south.windows(2).any(|w| w[1] - w[0] > HEDGE_GAP[0] * 0.9));
        // Nothing near a structure.
        let blocked = edge_of_box();
        let kept = super::edge("bet1scn1", &faces, &[blocked]);
        assert!(kept.len() < edge.len());
        assert!(
            kept.iter()
                .all(|p| !near_box(p.at, &blocked, BUILDING_CLEARANCE))
        );
    }

    fn edge_of_box() -> Footprint {
        bounds(&[[-2_000.0, -2_000.0], [10_000.0, -50.0]])
    }
}
