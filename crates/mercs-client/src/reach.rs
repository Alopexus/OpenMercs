//! How far the frame draws: the original's spatial-grid gather, its node cull,
//! its far distance and its fog, applied to the mission's placed world before
//! the faces are submitted.
//!
//! **Every rule here is a reading of the original's frame**, at
//! `0x1001BEA2`, and the reading is written out in
//! `docs/reverse-engineering/frame-draw-reach.md`. In one paragraph: the sky
//! and the one far-scenery object (collision category `0x90`) are drawn
//! through a tree pass with the far distance lifted to `FLT_MAX`; everything
//! else is drawn through a grid pass over the buckets `0x10048150` gathers,
//! with each node culled against the near and far distances and the
//! frustum's sides by its bounding sphere (`0x1006AD7B`), and each face
//! rejected when all its corners lie beyond the far distance. The far
//! distance is the mission's `VIEW` record; the fog is the mission's
//! `density` and `fog` keys.
//!
//! **The gather is one bucket: the whole world.** The spatial grid — twelve
//! by twelve cells of 25,000 units, and a wedge of thirteen or fourteen
//! cells ahead of the camera — is fully coded and **switched off in the
//! shipped module**: its flag at `0x100AF928` is zero-initialised, its one
//! setter `0x10047EF0` has no caller and no reference, and the gather's
//! first branch hands the frame the whole list at `0x100AF930`. The wedge
//! is transcribed and pinned below as the reading it is; the frame walks
//! every placed body through the cull, as the original's does.
//!
//! **What this client had drawn until now** was every face of the mission's
//! world every frame to a far plane of four million units, unfogged. That is
//! kept as `MERCS_DRAW_DISTANCE=far`, because it is what the owner has flown
//! and the world's end in fog is the owner's decision; the original's reach
//! is the default because it is the reading. `MERCS_FOG=off` keeps the reach
//! and drops the fog; `MERCS_FOG=all` fogs the backdrop too, which is what
//! the device would do with the byte the sky's vertices carry — and which
//! draws a skydome 1.4 million units out entirely in the fog colour, so it
//! is the owner's to switch on rather than this session's to default. See
//! [`DrawReach::backdrop_reach`].

use std::collections::HashMap;
use std::ops::Range;

use mercs_app::world::MissionWorld;
use mercs_formats::bwd::ViewRecord;
use mercs_formats::skygnd::MissionParameters;
use mercs_render::math::Vec3;
use mercs_render::raster::{Fog, FogCurve, FogLayer, Reach};

/// The grid is 12 cells on each horizontal axis (`0x10048AFB`, `0x10048B07`
/// bound the indices at 12).
pub const GRID_CELLS: i32 = 12;
/// A cell is 25,000 units on a side: the divisor at `0x10088154`.
pub const GRID_CELL_SIZE: f32 = 25_000.0;
/// The grid's origin is 150,000 units below zero on both axes: the offset at
/// `0x10088150`. So the grid spans `−150,000..150,000`.
pub const GRID_ORIGIN_OFFSET: f32 = 150_000.0;

/// The cell a coordinate falls in on one axis, as `0x10048AA0` computes it:
/// `_ftol((v + 150000) / 25000)`, then `_ftol(cell + 0.5)`.
///
/// **The second step is not a no-op.** `_ftol` truncates towards zero, so a
/// coordinate in the cell just below the grid — `−1` after the first step —
/// comes back as `0` and lands in the grid's first cell; only from `−2` down
/// is a coordinate off the grid. Reproduced as read.
#[must_use]
pub fn cell_of(value: f32) -> i32 {
    let cell = ((value + GRID_ORIGIN_OFFSET) / GRID_CELL_SIZE).trunc();
    (cell + 0.5).trunc() as i32
}

/// Whether a cell pair is on the grid.
#[must_use]
pub fn on_grid(cell: (i32, i32)) -> bool {
    (0..GRID_CELLS).contains(&cell.0) && (0..GRID_CELLS).contains(&cell.1)
}

/// The heading's sector, `0..=7`: `_ftol(fmod(heading + 22, 360) / 45)`
/// (`0x100481A8`–`0x100481D4`), the heading first brought non-negative by
/// adding 360 until it is. Sector 0 faces `+Z` and sector 2 faces `+X`, which
/// is the client's own heading convention.
#[must_use]
#[allow(dead_code)] // the wedge is dead in the shipped module; see the module note
pub fn sector_of(heading_degrees: f32) -> usize {
    let mut heading = heading_degrees;
    while heading < 0.0 {
        heading += 360.0;
    }
    (((heading + 22.0) % 360.0) / 45.0).trunc() as usize % 8
}

/// The four rings of cell offsets `0x10048150` walks, `(dx, dz)`, at
/// `0x1009D948`, `0x1009D968`, `0x1009D9A8` and `0x1009D9E8`, with the
/// moduli 4, 8, 8 and 4 at `0x1009DA08`.
#[allow(dead_code)]
const RING_0: [(i32, i32); 4] = [(-2, 2), (2, 2), (2, -2), (-2, -2)];
#[allow(dead_code)]
const RING_1: [(i32, i32); 8] = [
    (-2, 1),
    (-1, 2),
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
];
#[allow(dead_code)]
const RING_2: [(i32, i32); 8] = [
    (-2, 0),
    (-1, 1),
    (0, 2),
    (1, 1),
    (2, 0),
    (1, -1),
    (0, -2),
    (-1, -1),
];
#[allow(dead_code)]
const RING_3: [(i32, i32); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];

/// Where each ring's walk starts, by sector: the switch at `0x10048242`
/// (`0x1009D690`–`0x1009D69C`, in ring order).
#[allow(dead_code)]
const RING_STARTS: [[usize; 4]; 8] = [
    [0, 0, 1, 0],
    [1, 1, 1, 1],
    [1, 2, 3, 1],
    [2, 3, 3, 2],
    [2, 4, 5, 2],
    [3, 5, 5, 3],
    [3, 6, 7, 3],
    [0, 7, 7, 0],
];

/// How many cells each ring contributes: `0x100481EA` for an even sector
/// (a heading along an axis) and `0x10048214` for an odd one (a diagonal).
#[allow(dead_code)]
const RING_COUNTS_EVEN: [usize; 4] = [2, 4, 3, 3];
#[allow(dead_code)]
const RING_COUNTS_ODD: [usize; 4] = [2, 4, 5, 2];

/// The cells the frame gathers for a camera at `(x, z)` facing
/// `heading_degrees`, in the order `0x10048150` lists them: the wedge ahead
/// of the camera ring by ring, then the camera's own cell. Cells off the
/// grid are left out, as the gather leaves them out. Thirteen cells for a
/// heading along an axis — the camera's row three wide and the two rows
/// ahead five wide — and fourteen for a diagonal.
///
/// **Dead in the shipped module**, where the grid flag is never set and the
/// gather takes its whole-list branch; transcribed so the reading is pinned.
#[must_use]
#[allow(dead_code)] // the wedge is dead in the shipped module; see the module note
pub fn gathered_cells(x: f32, z: f32, heading_degrees: f32) -> Vec<(i32, i32)> {
    let centre = (cell_of(x), cell_of(z));
    let sector = sector_of(heading_degrees);
    let starts = RING_STARTS[sector];
    let counts = if sector % 2 == 0 {
        RING_COUNTS_EVEN
    } else {
        RING_COUNTS_ODD
    };
    let rings: [&[(i32, i32)]; 4] = [&RING_0, &RING_1, &RING_2, &RING_3];
    let mut cells = Vec::with_capacity(15);
    for ring in 0..4 {
        for i in 0..counts[ring] {
            let (dx, dz) = rings[ring][(starts[ring] + i) % rings[ring].len()];
            let cell = (centre.0 + dx, centre.1 + dz);
            if on_grid(cell) {
                cells.push(cell);
            }
        }
    }
    if on_grid(centre) {
        cells.push(centre);
    }
    cells
}

/// Which world the client draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawDistance {
    /// The original's: the gather, the node cull, the `VIEW` far distance and
    /// the fog.
    Original,
    /// Every face of the world every frame, to the projection's far plane,
    /// unfogged: what this client drew before the reading. **A host choice
    /// kept for the owner**; see the module note.
    Far,
}

impl DrawDistance {
    /// `MERCS_DRAW_DISTANCE=far` selects the forty-kilometre world; anything
    /// else, or nothing, the original's.
    #[must_use]
    pub fn from_env() -> Self {
        if std::env::var("MERCS_DRAW_DISTANCE").is_ok_and(|v| v.eq_ignore_ascii_case("far")) {
            Self::Far
        } else {
            Self::Original
        }
    }
}

/// One placed object, as the grid pass sees it: its faces, its bounding
/// sphere — the midpoint of its vertex box and the greatest vertex distance
/// from it, which is the original's own arithmetic at `0x10003EFA` — the
/// cell its origin registered it in, and whether it is the far scenery.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedBody {
    pub faces: Range<usize>,
    pub centre: Vec3,
    pub radius: f32,
    /// `None` for an origin off the grid, which the frame gather never
    /// reaches: the original registers such a node in an overflow list
    /// (`0x100AF92C`) the grid pass does not walk.
    pub cell: Option<(i32, i32)>,
    /// Collision category `0x90`: drawn through the tree pass with the far
    /// distance lifted, every frame.
    pub far_scenery: bool,
    /// L10: a terrain sheet (node kind 5, a scenery target its polygons
    /// refine), which [`DrawReach::whole_sheets`] draws to its whole extent.
    pub sheet: bool,
}

/// What one frame's gather and cull did, for the profile.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GatherStats {
    pub cells: usize,
    pub considered: usize,
    pub beyond_far: usize,
    pub behind_near: usize,
    pub beside: usize,
    pub drawn: usize,
    pub faces: usize,
    /// L10: terrain sheets drawn whole, past the far distance's cull.
    pub whole_sheets: usize,
}

/// The frustum the node cull tests against, in the original's own terms:
/// `K` is the view block's `+0x18`, one over the tangent of the half-angle,
/// and the plane distance is `(K × |side| − depth) / sqrt(1 + K²)`
/// (`0x1006AEC7`–`0x1006AEDF`), which is the signed distance from the
/// frustum's side plane. The original's `K` is 1.0 (`0x100233F3`), a
/// 90-degree horizontal field; this client's is its projection's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frustum {
    pub eye: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// One over the tangent of the horizontal half-angle.
    pub k_side: f32,
    /// One over the tangent of the vertical half-angle.
    pub k_up: f32,
    /// **The radar's cull in place of the frustum's.** The plan's cull
    /// (`0x1004C734`) tests a node's sphere against two slabs — half-widths
    /// on the view's right and up axes, `range / 2` and the pane's height
    /// in units over two (`0x101FD3A0`–`0x101FD3AC`) — rather than against
    /// side planes, because its projection is orthographic. `None` is the
    /// main frame's frustum.
    pub slab: Option<[f32; 2]>,
}

impl Frustum {
    /// From a camera's eye, the **direction it looks**, and the projection's
    /// vertical field and aspect.
    ///
    /// **There is deliberately no constructor from a target point.** A target
    /// one unit from an eye at 164,677 gives a forward vector quantised to
    /// two per cent of its length, and a cull axis that snaps is a cull that
    /// admits and rejects different bodies from frame to frame while the
    /// camera turns steadily. See `mercs_render::camera::Placement`.
    #[must_use]
    pub fn looking(eye: Vec3, forward: Vec3, fov_y_radians: f32, aspect: f32) -> Self {
        let forward = forward.normalised();
        let mut right = forward.cross(Vec3::new(0.0, 1.0, 0.0));
        if right.dot(right) < 1e-6 {
            right = Vec3::new(1.0, 0.0, 0.0);
        }
        let right = right.normalised();
        let up = right.cross(forward).normalised();
        let tan_v = (fov_y_radians / 2.0).tan();
        Self {
            eye,
            forward,
            right,
            up,
            k_side: 1.0 / (tan_v * aspect),
            k_up: 1.0 / tan_v,
            slab: None,
        }
    }

    /// The radar's plan: a camera at `eye` looking along `forward` (straight
    /// down, for the radar) with `up_hint` fixing which way the pane's top
    /// points, and slabs of `half_side` and `half_up` about the view axis.
    #[must_use]
    pub fn plan(eye: Vec3, forward: Vec3, up_hint: Vec3, half_side: f32, half_up: f32) -> Self {
        let forward = forward.normalised();
        let right = forward.cross(up_hint).normalised();
        let up = right.cross(forward).normalised();
        Self {
            eye,
            forward,
            right,
            up,
            k_side: 1.0,
            k_up: 1.0,
            slab: Some([half_side, half_up]),
        }
    }
}

impl Frustum {
    /// **Whether a world box can be seen** (L13, a remade sheet's cells,
    /// `crate::resident_world::sheet_parts`): false only when the box lies
    /// wholly behind the eye or wholly past one of the four side planes.
    /// Conservative, worked in `f64` from the eye with a unit of margin; a
    /// plan's slabs (the radar) keep every box.
    #[must_use]
    pub fn sees_box(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        if self.slab.is_some() {
            return true;
        }
        let d = |v: Vec3| [f64::from(v.x), f64::from(v.y), f64::from(v.z)];
        let (eye, forward, right, up) = (d(self.eye), d(self.forward), d(self.right), d(self.up));
        let centre: [f64; 3] =
            std::array::from_fn(|i| 0.5 * (f64::from(low[i]) + f64::from(high[i])) - eye[i]);
        let half: [f64; 3] =
            std::array::from_fn(|i| 0.5 * (f64::from(high[i]) - f64::from(low[i])).abs() + 1.0);
        // A plane through the eye with outward normal `n`: the box is past it
        // where its centre's offset exceeds its reach along `n`.
        let past = |n: [f64; 3]| {
            let at: f64 = (0..3).map(|i| n[i] * centre[i]).sum();
            let reach: f64 = (0..3).map(|i| n[i].abs() * half[i]).sum();
            at > reach
        };
        let (ks, ku) = (f64::from(self.k_side), f64::from(self.k_up));
        let side = |sign: f64, axis: [f64; 3], k: f64| -> [f64; 3] {
            std::array::from_fn(|i| sign * k * axis[i] - forward[i])
        };
        !(past(std::array::from_fn(|i| -forward[i]))
            || past(side(1.0, right, ks))
            || past(side(-1.0, right, ks))
            || past(side(1.0, up, ku))
            || past(side(-1.0, up, ku)))
    }

    /// **Whether the box lies wholly inside the planes [`Self::sees_box`]
    /// tests** (lane sheet-batch): every box within it is then one
    /// `sees_box` keeps, so a gather that holds a remade sheet's whole box
    /// need not ask about its cells. The same five planes, the box without
    /// `sees_box`'s unit of margin: a box within this one has its middle on
    /// the inner side of each plane, and `sees_box` turns it away only past
    /// its own reach, which is a unit or more, so rounding cannot part the
    /// two. A plan's slabs hold every box, as they keep every box.
    #[must_use]
    pub fn holds_box(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        if self.slab.is_some() {
            return true;
        }
        let d = |v: Vec3| [f64::from(v.x), f64::from(v.y), f64::from(v.z)];
        let (eye, forward, right, up) = (d(self.eye), d(self.forward), d(self.right), d(self.up));
        let centre: [f64; 3] =
            std::array::from_fn(|i| 0.5 * (f64::from(low[i]) + f64::from(high[i])) - eye[i]);
        let half: [f64; 3] =
            std::array::from_fn(|i| 0.5 * (f64::from(high[i]) - f64::from(low[i])).abs());
        // Inside a plane through the eye with outward normal `n`: the
        // box's farthest corner along `n` is not past it.
        let inside = |n: [f64; 3]| {
            let at: f64 = (0..3).map(|i| n[i] * centre[i]).sum();
            let reach: f64 = (0..3).map(|i| n[i].abs() * half[i]).sum();
            at + reach <= 0.0
        };
        let (ks, ku) = (f64::from(self.k_side), f64::from(self.k_up));
        let side = |sign: f64, axis: [f64; 3], k: f64| -> [f64; 3] {
            std::array::from_fn(|i| sign * k * axis[i] - forward[i])
        };
        inside(std::array::from_fn(|i| -forward[i]))
            && inside(side(1.0, right, ks))
            && inside(side(-1.0, right, ks))
            && inside(side(1.0, up, ku))
            && inside(side(-1.0, up, ku))
    }
}

/// Why the node cull rejected a body, numbered as `0x1006AD7B` returns them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cull {
    BehindNear,
    BeyondFar,
    Beside,
    Above,
}

/// The node cull, as `0x1006AD7B` runs it on a node's bounding sphere:
/// beyond the far distance by straight-line distance (`0x10015760`) or by
/// depth, behind the near distance, or outside either pair of side planes.
#[must_use]
pub fn cull(frustum: &Frustum, near: f32, far: f32, centre: Vec3, radius: f32) -> Option<Cull> {
    let rel = centre.minus(frustum.eye);
    // The straight-line far test is the main cull's alone; the plan's
    // (`0x1004C734`) tests the near, the far by depth, and the slabs.
    if frustum.slab.is_none() && far.is_finite() && rel.dot(rel) > (far + radius) * (far + radius) {
        return Some(Cull::BeyondFar);
    }
    let depth = rel.dot(frustum.forward);
    if depth + radius < near {
        return Some(Cull::BehindNear);
    }
    if far.is_finite() && depth - radius > far {
        return Some(Cull::BeyondFar);
    }
    let side = rel.dot(frustum.right).abs();
    let up = rel.dot(frustum.up).abs();
    if let Some([half_side, half_up]) = frustum.slab {
        // `0x1004C806`–`0x1004C8B7`: the distance past the slab on either
        // side, against the radius.
        if side - half_side > radius {
            return Some(Cull::Beside);
        }
        if up - half_up > radius {
            return Some(Cull::Above);
        }
        return None;
    }
    if (frustum.k_side * side - depth) / (1.0 + frustum.k_side * frustum.k_side).sqrt() > radius {
        return Some(Cull::Beside);
    }
    if (frustum.k_up * up - depth) / (1.0 + frustum.k_up * frustum.k_up).sqrt() > radius {
        return Some(Cull::Above);
    }
    None
}

/// What `MERCS_FOG` selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FogMode {
    /// No fog anywhere.
    Off,
    /// The world and the far scenery fogged; the backdrop not. The default.
    World,
    /// The backdrop fogged too, by its vertices' depth, as the device would.
    All,
}

impl FogMode {
    /// `off`, `all`, or anything else (or nothing) for the world alone.
    #[must_use]
    pub fn from_env() -> Self {
        match std::env::var("MERCS_FOG") {
            Ok(v) if v.eq_ignore_ascii_case("off") => Self::Off,
            Ok(v) if v.eq_ignore_ascii_case("all") => Self::All,
            _ => Self::World,
        }
    }
}

/// The whole of the frame's reach for one mission.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawReach {
    pub mode: DrawDistance,
    pub fog_mode: FogMode,
    /// The `VIEW` record's distances, or the view block's static values.
    pub near: f32,
    pub far: f32,
    /// The fog, before the camera height sets its scale: the distance and
    /// the colour; `None` with `MERCS_FOG=off` or for a mission that authors
    /// no `density`.
    pub fog: Option<(f32, [u8; 3])>,
    /// The record the scale is read from each frame.
    density: Option<[f32; 3]>,
    /// How the fog ramps to its distance: the original's line, or under
    /// Enhanced the curve [`DrawReach::tune_fog`] chose (N11).
    pub curve: FogCurve,
    /// Whether the fog's **altitude** term runs: the owner's rule, and off.
    /// See [`DrawReach::fog_at`].
    pub altitude_fog: bool,
    /// **The mist's layer of fog** (ADR 0207, option C): Enhanced's, on the
    /// records that author the layer; see [`DrawReach::layer_fog`].
    pub layer: Option<FogLayer>,
    /// The mist's own colour before the scene lights it (sRGB `0..=1`), or
    /// `None` for the fog's colour unlit (`MERCS_FOG_LAYER_COLOUR=fog`, the
    /// first build's look); see [`DrawReach::layer_frame`].
    pub layer_albedo: Option<[f32; 3]>,
    /// Whether the emitter's back-face test runs: the reading, unless
    /// `MERCS_BACKFACE=off` draws both sides of every face as this client
    /// did until 2026-09-08. See `mercs_render::raster::Reach::eye`.
    pub backface: bool,
    pub bodies: Vec<PlacedBody>,
    /// The bodies registered in each cell: the grid's own bookkeeping, which
    /// the shipped frame never consults.
    pub cells: HashMap<(i32, i32), Vec<usize>>,
    /// Faces no placement claims, drawn every frame as before: a labelled
    /// fallback for geometry the placement map did not cover.
    pub unplaced: Vec<Range<usize>>,
    /// **L10: the terrain sheets drawn to their whole extent** (the owner's
    /// note 5 of stage 6: the terrain "sometimes gets culled while it
    /// should still be visible on screen at long distance"). Under Enhanced
    /// a body that is a terrain sheet ([`PlacedBody::sheet`]) is culled by
    /// the frustum's sides alone, never by the far distance, and drawn in
    /// the far scenery's pass, with no far distance at its faces and the
    /// fog as read; see [`DrawReach::reach_sheets`]. False (the reading) under
    /// Classic and with `MERCS_SHEET_REACH=view`.
    pub whole_sheets: bool,
    /// **L13: everything else the world pass draws, as far as the sheets**
    /// (the owner's note on bet4's buildings, "they don't actually render
    /// on-screen until the player is about 500 m from them", and stage 7's
    /// Q14, gra4's DropShip at "about 850 m"). Under Enhanced a placed body
    /// is culled by the frustum's sides alone, a path task's or a turbine's
    /// node the same, and the world pass's faces (the actors', the
    /// effects', the remade structures', the dressing's reach) take no far
    /// distance: the fog as read. See [`DrawReach::reach_world`]. False (the
    /// reading) under Classic and with `MERCS_WORLD_REACH=view`; the image
    /// enhancement view, the radar's plan and the shadow cascades keep the
    /// reading whatever it says.
    pub whole_world: bool,
    /// The `SKYGND.PAR` record's mission key (`sol1`), lower-cased: what
    /// sol1's own fog range is chosen by ([`DrawReach::tune_fog`], E6).
    pub mission: Option<String>,
}

/// L13's lever for [`DrawReach::whole_world`]: `view` keeps the reading (the
/// `VIEW` record's far distance, raised to the fog's, culls every body but a
/// terrain sheet and every face of the world pass); anything else, or
/// nothing, draws the world as far as the sheets under Enhanced.
pub const WORLD_REACH_LEVER: &str = "MERCS_WORLD_REACH";

/// Whether L13's lever asks for the world drawn as far as the sheets.
#[must_use]
pub fn world_reach_whole(value: Option<&str>) -> bool {
    !value.is_some_and(|v| v.trim().eq_ignore_ascii_case("view"))
}

/// L10's lever for [`DrawReach::whole_sheets`]: `view` keeps the reading
/// (the `VIEW` record's far distance culls a terrain sheet as any body);
/// anything else, or nothing, draws the sheets whole under Enhanced.
pub const SHEET_REACH_LEVER: &str = "MERCS_SHEET_REACH";

/// Whether L10's lever asks for the sheets drawn whole.
#[must_use]
pub fn sheet_reach_whole(value: Option<&str>) -> bool {
    !value.is_some_and(|v| v.trim().eq_ignore_ascii_case("view"))
}

impl DrawReach {
    /// **L10: under Enhanced, the terrain sheets to their whole extent.**
    ///
    /// The cause, measured (`docs/world-assets/geometric-rollout.md`, *L10*):
    /// a body is culled once its sphere lies past the `VIEW` record's far
    /// distance, and a face once each of its corners does. gra4scn1 authors a
    /// far of 80,000 units (800 m) and no fog, so its crags vanish whole past
    /// about 1.2 km, archive and remade alike, with nothing to hide the edge;
    /// iva3scn1's far reaches its fog at 1.25 km, and its highlands' crests
    /// against the sky past it go too. A remade sheet's small triangles leave
    /// less behind than the archive's large faces, whose one near corner kept
    /// a whole face. Under Enhanced the sheets are what the owner looks across,
    /// so they are drawn whole, fogged as the world is; everything else keeps
    /// the reading. Classic keeps the reading.
    pub fn reach_sheets(&mut self, enhanced: bool) {
        let lever = std::env::var(SHEET_REACH_LEVER).ok();
        self.whole_sheets = enhanced && sheet_reach_whole(lever.as_deref());
        let sheets = self.bodies.iter().filter(|b| b.sheet).count();
        println!(
            "sheet reach: {} ({sheets} terrain sheet bodies); {SHEET_REACH_LEVER}=view keeps the far distance's cull{}",
            if self.whole_sheets {
                "the terrain sheets drawn to their whole extent, past the far distance, fogged as read"
            } else {
                "the reading: the far distance culls a terrain sheet as any body"
            },
            if enhanced { "" } else { " (Classic keeps it)" }
        );
    }

    /// **L13: under Enhanced, the world drawn as far as the sheets.**
    ///
    /// The cause, measured (`docs/reverse-engineering/frame-draw-reach.md`,
    /// *L13*): with the sheets drawn whole (L10), everything else still
    /// stops at the far distance, the `VIEW` record's raised to the fog's.
    /// A map with no fog keeps the record's alone: bet4scn1 authors 500 m,
    /// so the node cull drops each of its city's buildings once its sphere
    /// lies past 500 m; gra4scn1 authors 800 m, so the same cull drops the
    /// DropShip (`GRA4ARE2` #1 and #2, placements of 46 and 62 m radius)
    /// past about 850 m. The actors, the effects and the dressing stop at the
    /// same distance by the face test and the dressing's limit. Under
    /// Enhanced every body the frustum's sides keep is drawn, and the world
    /// pass's faces take no far distance, fogged as read, as the sheets are.
    /// Classic keeps the reading.
    pub fn reach_world(&mut self, enhanced: bool) {
        let lever = std::env::var(WORLD_REACH_LEVER).ok();
        self.whole_world = enhanced && world_reach_whole(lever.as_deref());
        println!(
            "world reach: {}; {WORLD_REACH_LEVER}=view keeps the far distance{}",
            if self.whole_world {
                "every body, actor, moving node, effect and the dressing drawn as far as the terrain sheets, past the far distance, fogged as read".to_owned()
            } else {
                format!(
                    "the reading: the far distance ({:.0}) culls every body but a terrain sheet, and the world pass's faces",
                    self.far
                )
            },
            if enhanced { "" } else { " (Classic keeps it)" }
        );
    }

    /// **The far distance a body's cull takes** in a view through `frustum`
    /// whose caller asked for `far`: none under [`Self::whole_world`] in the
    /// main frame (`main_view`, false for the image enhancement view) and a
    /// frustum with sides (not a plan's slabs: the radar, a shadow cascade);
    /// `far` otherwise.
    #[must_use]
    pub fn body_far(&self, frustum: &Frustum, far: f32, main_view: bool) -> f32 {
        if self.whole_world && main_view && frustum.slab.is_none() {
            f32::INFINITY
        } else {
            far
        }
    }

    /// **The far distance of the image enhancement view's world pass**: the
    /// reading's, whatever [`Self::whole_world`] says (L13 leaves the view as
    /// it was, as L10 left its sheets), and none in the far mode.
    #[must_use]
    pub fn enhancement_far(&self) -> f32 {
        match self.mode {
            DrawDistance::Original => self.far,
            DrawDistance::Far => f32::INFINITY,
        }
    }

    /// Build the reach from the assembled world, the closure's `VIEW` record
    /// and the mission's `SKYGND.PAR` record.
    #[must_use]
    pub fn from_world(
        world: &MissionWorld,
        view: Option<ViewRecord>,
        record: Option<&MissionParameters>,
        mode: DrawDistance,
        fog_mode: FogMode,
    ) -> Self {
        let view = view.unwrap_or(ViewRecord::STATIC);
        let strict_view =
            std::env::var("MERCS_DRAW_DISTANCE").is_ok_and(|v| v.eq_ignore_ascii_case("view"));
        let mut bodies = Vec::with_capacity(world.placement_faces.len());
        // L10: the placements that are terrain sheets: node kind 5, whose
        // scenery target its own polygons refine. Not a slender box drawn as
        // it is (`RULE` 113) nor a sealed one (`RULE` 120): a structure's
        // collider, drawn as it was.
        let sheets: std::collections::HashSet<&(String, i16)> = world
            .scenery_keys
            .iter()
            .zip(&world.scenery)
            .enumerate()
            .filter(|(index, (_, target))| {
                target.polygons.is_some()
                    && !world.slender_boxes.contains(index)
                    && !world.sealed_boxes.contains(index)
                    && !world.open_boxes.contains(index)
            })
            .map(|(_, (key, _))| key)
            .collect();
        let mut claimed = vec![false; world.faces.len()];
        let mut keys: Vec<_> = world.placement_faces.iter().collect();
        keys.sort_by_key(|(_, range)| range.start);
        for (pair, range) in keys {
            let faces = &world.faces[range.clone()];
            if faces.is_empty() {
                continue;
            }
            let mut min = [f32::MAX; 3];
            let mut max = [f32::MIN; 3];
            for face in faces {
                for corner in &face.positions[..face.corners] {
                    for (axis, value) in [corner.x, corner.y, corner.z].into_iter().enumerate() {
                        min[axis] = min[axis].min(value);
                        max[axis] = max[axis].max(value);
                    }
                }
            }
            let centre = Vec3::new(
                (min[0] + max[0]) * 0.5,
                (min[1] + max[1]) * 0.5,
                (min[2] + max[2]) * 0.5,
            );
            let mut furthest = 0.0f32;
            for face in faces {
                for corner in &face.positions[..face.corners] {
                    let d = corner.minus(centre);
                    furthest = furthest.max(d.dot(d));
                }
            }
            let origin = world
                .placement_origins
                .get(pair)
                .map_or(centre, |o| Vec3::new(o[0], o[1], o[2]));
            let cell = (cell_of(origin.x), cell_of(origin.z));
            claimed[range.clone()].fill(true);
            bodies.push(PlacedBody {
                faces: range.clone(),
                centre,
                radius: furthest.sqrt(),
                cell: on_grid(cell).then_some(cell),
                far_scenery: world.placement_categories.get(pair).copied() == Some(0x90),
                sheet: sheets.contains(pair),
            });
        }
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (index, body) in bodies.iter().enumerate() {
            if let Some(cell) = body.cell {
                cells.entry(cell).or_default().push(index);
            }
        }
        let mut unplaced = Vec::new();
        let mut index = 0;
        while index < claimed.len() {
            if claimed[index] {
                index += 1;
                continue;
            }
            let start = index;
            while index < claimed.len() && !claimed[index] {
                index += 1;
            }
            unplaced.push(start..index);
        }
        let density = record.and_then(MissionParameters::density);
        let fog = if fog_mode == FogMode::Off {
            None
        } else {
            record.and_then(|r| {
                fog_distance(r).map(|distance| (distance, r.fog_colour().unwrap_or([0, 0, 0])))
            })
        };
        Self {
            mode,
            fog_mode,
            near: view.near as f32,
            // **The far distance reaches at least as far as the fog.** The
            // `VIEW` record's far is what the node cull reads, and the
            // reading stands; but the owner, who plays the original, saw the
            // training ground's mountain tiles at 100,000 to 220,000 units
            // on a map whose `VIEW` authors 80,000 and whose fog runs to
            // 256,000, and the strict far culled every one of them. So the
            // far is the greater of the two, which draws what the fog would
            // have shown, fogged as read. **A labelled departure** until the
            // path the original draws them by is found; `MERCS_DRAW_DISTANCE=view`
            // keeps the record's far alone.
            //
            // **The record's fog distance, not the device's.** How far the
            // world is *drawn* and where the fog *completes* are two
            // questions with two recovered answers — `density`'s third field
            // doubled and the plugin block's 50,000 — and the reason this
            // reaches for the fog at all is the tiles the owner can see. The
            // device's shorter figure would cull them again, which is the
            // fault this arm exists to fix. See [`fog_distance`].
            far: if strict_view {
                view.far as f32
            } else {
                (view.far as f32).max(
                    record
                        .and_then(MissionParameters::fog_distance)
                        .unwrap_or(0.0),
                )
            },
            fog,
            density,
            curve: FogCurve::Linear,
            // **The owner's rule, not the module's**: the altitude term is
            // off. `MERCS_FOG_ALTITUDE=classic` restores it. See
            // [`DrawReach::fog_at`].
            altitude_fog: std::env::var("MERCS_FOG_ALTITUDE")
                .is_ok_and(|v| v.eq_ignore_ascii_case("classic")),
            layer: None,
            layer_albedo: None,
            backface: !std::env::var("MERCS_BACKFACE").is_ok_and(|v| v.eq_ignore_ascii_case("off")),
            bodies,
            cells,
            unplaced,
            whole_sheets: false,
            whole_world: false,
            mission: record.map(|r| r.mission.to_ascii_lowercase()),
        }
    }

    /// Owner D9's Enhanced tuning, above the recovered distance/scale law.
    /// An explicit distance remains the diagnostic authority. A zero authored
    /// density remains clear; this is a host policy, not a claim that every
    /// original accelerated plugin disabled its independent table fog.
    ///
    /// **N11** (the owner's B4, "all the way up to 1.25km with a bit more of
    /// a ramp"): the range is 2.5 times the device's, 1.25 km
    /// ([`DEFAULT_FOG_TUNING`]; `MERCS_FOG_TUNING=1.5` is wave 3's 750 m),
    /// and the ramp to it is `MERCS_FOG_CURVE` ([`DEFAULT_FOG_CURVE`]; `linear`
    /// is the original's line). The curve reaches the explicit-distance
    /// diagnostic too, so `MERCS_FOG_DISTANCE` moves the range alone; only
    /// `MERCS_FOG_TUNING=legacy` takes both back. And the far distance
    /// reaches at least as far as the tuned fog, as it already reaches the
    /// record's ([`DrawReach::from_world`]): 16 of the 108 scenes author a
    /// far short of 1.25 km and 5 of them short of wave 3's 750 m, where the
    /// world stopped before its fog completed (`fog_reach_census`).
    /// `MERCS_FOG_FAR=record` keeps the far as it was before N11, and
    /// `MERCS_DRAW_DISTANCE=view` keeps the record's far alone.
    pub fn tune_fog(&mut self, enhanced: bool) {
        if !enhanced {
            return;
        }
        let value = std::env::var("MERCS_FOG_TUNING").ok();
        let Some(map_gain) = fog_tuning_gain(value.as_deref()) else {
            return;
        };
        // **sol1's own range** (E6, the owner: "750 m smooth looks good to
        // me for the sol1 fog. Lets lock that in.").
        let sol1 = std::env::var(SOL1_FOG_TUNING_ENV).ok();
        let storm = sandstorm(
            self.mission.as_deref(),
            std::env::var(SANDSTORM_LEVER).ok().as_deref(),
        );
        let gain = if storm {
            SANDSTORM_FOG_TUNING
        } else {
            mission_fog_gain(self.mission.as_deref(), map_gain, sol1.as_deref())
        };
        let curve = fog_curve(std::env::var(FOG_CURVE_ENV).ok().as_deref());
        if self.fog.is_some() {
            self.curve = curve;
        }
        let explicit = std::env::var("MERCS_FOG_DISTANCE").is_ok();
        if !explicit {
            self.fog = tuned_fog(self.fog, self.density, gain);
        }
        let strict_view =
            std::env::var("MERCS_DRAW_DISTANCE").is_ok_and(|v| v.eq_ignore_ascii_case("view"));
        let keep_far =
            std::env::var(FOG_FAR_ENV).is_ok_and(|v| v.trim().eq_ignore_ascii_case("record"));
        let far_before = self.far;
        if !strict_view && !keep_far {
            self.far = far_reaching(self.far, self.fog);
        }
        println!(
            "fog tuning: Enhanced range {}{}; curve {} ({FOG_CURVE_ENV}=linear is the original's line); far {far_before:.0}{}; zero authored density clear; MERCS_FOG_TUNING=legacy restores prior fog; explicit MERCS_FOG_DISTANCE takes precedence over the range",
            if explicit {
                "from MERCS_FOG_DISTANCE".to_owned()
            } else {
                format!("x{gain}")
            },
            if storm {
                format!(
                    " (the sandstorm's own, its sky veiled; {SANDSTORM_LEVER}=off takes every map's x{map_gain})"
                )
            } else if gain == map_gain {
                String::new()
            } else {
                format!(" (sol1's own, {SOL1_FOG_TUNING_ENV}=map takes every map's x{map_gain})")
            },
            self.curve.name(),
            if self.far > far_before {
                format!(" raised to {:.0} to reach the fog", self.far)
            } else {
                String::new()
            },
        );
    }

    /// **The mist made a layer of fog with depth** (ADR 0207, option C; the
    /// owner: "Option C sounds good to me"). On the records that author the
    /// layer (a negative first `density` field: the five `wol` scenes, the
    /// only ones of 94), under Enhanced and with the fog on, a level layer
    /// of fog whose top is where the original put its mist sheet
    /// ([`FOG_LAYER_TOP`]) and whose density rises with depth below it
    /// ([`FogLayer`]); the hardware draws it in every fogging pass and
    /// leaves the sheet undrawn. `MERCS_FOG_LAYER=off` keeps the sheet and
    /// no layer, as before; `MERCS_FOG_LAYER_DENSITY` sets its thickness per
    /// square metre ([`FOG_LAYER_DENSITY`] by default). Classic is unchanged
    /// (its eye never goes under the sheet).
    ///
    /// **Its look** (round twenty-four, the owner: "less dense, a bit more
    /// cloud-like ... varied and moving ... a bit brighter"): a pale mist
    /// of its own colour lit by `light` ([`LayerLook`]), and a field that
    /// thins and thickens it in banks drifting along `wind` (the props'
    /// and plumes' wind, a unit vector), each with its lever.
    pub fn layer_fog(
        &mut self,
        enhanced: bool,
        wind: [f32; 2],
        light: Option<mercs_render::scene_light::SceneLight>,
    ) {
        let look = LayerLook::from_levers(|name| std::env::var(name).ok());
        let density = std::env::var(FOG_LAYER_DENSITY_LEVER)
            .ok()
            .or_else(|| look.first.then(|| FOG_LAYER_FIRST_DENSITY.to_owned()));
        self.layer = fog_layer_for(
            self.fog.and(self.density),
            enhanced,
            std::env::var(FOG_LAYER_LEVER).ok().as_deref(),
            density.as_deref(),
        )
        .map(|layer| look.applied(layer, wind));
        self.layer_albedo = look.albedo;
        self.layer_frame(0.0, light);
        if self.density.is_some_and(|d| d[0] < 0.0) {
            match self.layer {
                Some(layer) => println!(
                    "fog layer: the mist a layer of fog with depth (ADR 0207, option C), its top {:.0} units, density {} per square metre ({FOG_LAYER_DENSITY_LEVER}); the mist sheet undrawn; {FOG_LAYER_LEVER}=off keeps the sheet; \
                     its look{}: variation {} ({FOG_LAYER_VARIATION_LEVER}), banks {} m ({FOG_LAYER_BANK_LEVER}), rising to {} ({FOG_LAYER_DEEPEST_LEVER}), drifting {} m/s along ({:.2}, {:.2}) ({FOG_LAYER_DRIFT_LEVER}), colour {} lit to [{:.3}, {:.3}, {:.3}] with a glow of {} toward the sun ({FOG_LAYER_COLOUR_LEVER})",
                    layer.top,
                    layer.density * UNITS_PER_METRE * UNITS_PER_METRE,
                    if look.first {
                        format!(" the first build's ({FOG_LAYER_LOOK_LEVER}=first)")
                    } else {
                        String::new()
                    },
                    layer.variation,
                    layer.bank / UNITS_PER_METRE,
                    look.deepest.map_or_else(
                        || "any depth".to_owned(),
                        |d| format!("{d} m under the top")
                    ),
                    look.drift,
                    wind[0],
                    wind[1],
                    look.albedo.map_or_else(
                        || "the fog's, unlit".to_owned(),
                        |a| format!("[{:.3}, {:.3}, {:.3}]", a[0], a[1], a[2]),
                    ),
                    layer.colour[0],
                    layer.colour[1],
                    layer.colour[2],
                    layer.glow,
                ),
                None => println!(
                    "fog layer: none ({}); the mist sheet drawn as the original's",
                    if enhanced {
                        "MERCS_FOG_LAYER=off or no fog"
                    } else {
                        "Classic"
                    }
                ),
            }
        }
    }

    /// **The mist's layer for a frame**: drifted for `seconds` of the
    /// mission, and lit by `light` (the scene's, a lightning flash's
    /// included), or the fog's colour unlit under
    /// `MERCS_FOG_LAYER_COLOUR=fog`. Nothing without a layer.
    pub fn layer_frame(
        &mut self,
        seconds: f64,
        light: Option<mercs_render::scene_light::SceneLight>,
    ) {
        let Some(layer) = self.layer.as_mut() else {
            return;
        };
        layer.seconds = seconds;
        *layer = match (self.layer_albedo, self.fog) {
            (Some(albedo), _) => layer.lit(albedo, light),
            (None, Some((_, colour))) => FogLayer {
                colour: colour.map(|c| f32::from(c) / 255.0),
                sun: [0.0; 3],
                glow: 0.0,
                ..*layer
            },
            (None, None) => *layer,
        };
    }

    /// The fog for a view from `eye`: [`Self::fog_at`] its height, and the
    /// mist's layer taken for its place.
    #[must_use]
    pub fn fog_seen_from(&self, eye: Vec3) -> Option<Fog> {
        self.fog_at(eye.y).map(|fog| Fog {
            layer: fog.layer.map(|l| l.seen_from([eye.x, eye.y, eye.z])),
            ..fog
        })
    }

    /// What the altitude term *would* scale the visibility byte by at a
    /// camera height, whether or not it is running.
    ///
    /// The instrument for it: `--selftest`'s `fog:` line prints the curve so
    /// a flight can be judged against the lever rather than against a memory.
    #[must_use]
    pub fn altitude_scale_at(&self, camera_y: f32) -> f32 {
        self.density.map_or(1.0, |d| scale_for(d, camera_y))
    }

    /// The fog for a camera at a height, or none.
    ///
    /// **The altitude term is off, which is a departure** (`MERCS_FOG_ALTITUDE=classic`).
    ///
    /// The rule itself is recovered and is not in doubt: `0x1006A594` scales
    /// the visibility byte by `density[0] / camera_y`, floored at
    /// `density[1]`, and the byte multiplies *every* vertex's — so a camera
    /// high enough for that quotient to fall below one is fogged at **zero
    /// depth**, arm's length included, and the whole frame goes to the fog
    /// colour. It is not a distance fog thinning or thickening; it is a wash
    /// over the picture.
    ///
    /// Three things put it behind a lever rather than leaving it on.
    ///
    /// - **The owner reports it as wrong**, having played the original: the
    ///   scene brightening as he climbs, and the external view, whose camera
    ///   sits higher, brighter still. Measured on `tra1scn1`'s opening frame,
    ///   the cockpit eye at 2,204 units is 9% fogged at zero depth and the
    ///   chase eye at 5,849 is 66%.
    /// - **The consumer chain has an unverified link.** Which submission
    ///   modes enable the device's fog is *not read* — see
    ///   `docs/reverse-engineering/frame-draw-reach.md`, which carries that as
    ///   the `probable` of its status line — and the same document records the
    ///   owner confirming a blue sky where the reading would paint the dome
    ///   entirely in the fog colour. One of the two is wrong there, and it is
    ///   the same byte.
    /// - **The archive mostly declines it.** Of 79 records, 26 author
    ///   `density[0] = 0`, which switches the term off outright, and 22 author
    ///   24,000 — 240 metres, which no Mech reaches. It bites on 21, and those
    ///   author between 1,000 and 8,000: ten to eighty metres, inside the
    ///   relief of their own terrain.
    ///
    /// The depth fog is untouched and is what a pilot should see: the world
    /// fading towards the mission's colour with distance.
    #[must_use]
    pub fn fog_at(&self, camera_y: f32) -> Option<Fog> {
        let (distance, colour) = self.fog?;
        let scale = if self.altitude_fog {
            self.density.map_or(1.0, |d| scale_for(d, camera_y))
        } else {
            1.0
        };
        Some(Fog {
            distance,
            colour,
            scale,
            curve: self.curve,
            // The layer for this eye, as the altitude term's scale is.
            layer: self.layer.map(|layer| FogLayer {
                eye: camera_y,
                ..layer
            }),
        })
    }

    /// The radar plan's reach: no far test at the face — the plan's far is
    /// the node cull's, and its projection carries no depth in `w` — and
    /// the frame's fog folded to the plan's depth.
    ///
    /// **The plan is fogged as read.** The main frame leaves the fog on
    /// (`0x1001C144`) and the radar's frame, which runs after it, clears
    /// it for the map alone (`0x1004F993`); the view set-up recomputes the
    /// fog scale for the plan camera's height, which is the range, and
    /// every vertex lies about `range` deep, so one byte serves the pane:
    /// `t(range) × scale(range)`. On `lut4` that is a scale of a fiftieth
    /// and a plan fogged nearly to the fog colour, which is what the
    /// reading says the original draws; `MERCS_RADAR_FOG=off` is the
    /// alternative. Unfogged in the far mode, like everything else.
    #[must_use]
    pub fn plan_reach(&self, range: f32, eye: Vec3) -> Reach {
        Reach {
            far: f32::INFINITY,
            eye: self.facing(eye),
            fog: match self.mode {
                DrawDistance::Original => self.fog_at(range).map(|fog| Fog {
                    distance: 0.0,
                    colour: fog.colour,
                    scale: fog.scale * fog.curve.visibility(1.0 - (range / fog.distance).min(1.0)),
                    curve: fog.curve,
                    // The radar's plan is drawn from above at the range:
                    // no layer.
                    layer: None,
                }),
                DrawDistance::Far => None,
            },
        }
    }

    /// The grid pass's reach: the `VIEW` far distance and the fog. Unbounded
    /// and unfogged in the far mode. L13: no far distance under
    /// [`Self::whole_world`], the fog as read; the image enhancement view
    /// puts the reading's back ([`Self::enhancement_far`]).
    #[must_use]
    pub fn world_reach(&self, eye: Vec3) -> Reach {
        match self.mode {
            DrawDistance::Original => Reach {
                far: if self.whole_world {
                    f32::INFINITY
                } else {
                    self.far
                },
                fog: self.fog_seen_from(eye),
                eye: self.facing(eye),
            },
            DrawDistance::Far => self.unbounded_facing(eye),
        }
    }

    /// The eye the emitter's back-face test subtracts, or `None` under
    /// `MERCS_BACKFACE=off`.
    #[must_use]
    pub fn facing(&self, eye: Vec3) -> Option<Vec3> {
        self.backface.then_some(eye)
    }

    /// No far distance and no fog, with the back-face test: the cockpit's
    /// pass, the target pane's, and the two modes' far arms.
    #[must_use]
    pub fn unbounded_facing(&self, eye: Vec3) -> Reach {
        Reach {
            eye: self.facing(eye),
            ..Reach::UNBOUNDED
        }
    }

    /// The far scenery's tree pass: no far distance, and the fog.
    #[must_use]
    pub fn scenery_reach(&self, eye: Vec3) -> Reach {
        match self.mode {
            DrawDistance::Original => Reach {
                far: f32::INFINITY,
                fog: self.fog_seen_from(eye),
                eye: self.facing(eye),
            },
            DrawDistance::Far => self.unbounded_facing(eye),
        }
    }

    /// The backdrop's tree pass: no far distance, and the fog only under
    /// `MERCS_FOG=all`. **A host choice, labelled.** The original runs its sky
    /// pass with the fog on and the device fogs every vertex by its byte; the
    /// skydome's vertices lie 1.4 million units out, past every shipped fog
    /// distance, so the reading says the sky is drawn in the fog colour — and
    /// the owner, who plays the original, has confirmed a blue sky with
    /// clouds on these maps. One of the two is wrong and the device's
    /// per-mode fog table is the discriminator; until it is read the sky is
    /// left as flown. See `docs/reverse-engineering/frame-draw-reach.md`.
    #[must_use]
    pub fn backdrop_reach(&self, eye: Vec3) -> Reach {
        match (self.mode, self.fog_mode) {
            (DrawDistance::Original, FogMode::All) => Reach {
                far: f32::INFINITY,
                fog: self.fog_seen_from(eye),
                eye: self.facing(eye),
            },
            _ => self.unbounded_facing(eye),
        }
    }

    /// The face ranges the grid pass submits this frame, and the far
    /// scenery's, for a camera: every body, through the node cull, since
    /// the shipped gather is the whole list. In the far mode: everything,
    /// split the same way.
    ///
    /// **The world's ranges come back nearest first.** A host choice, and
    /// labelled: the original's device fills for free and its display list
    /// sorts only the nodes flagged for it; this rasteriser pays per
    /// fragment, and a frame drawn far-to-near writes every pixel two or
    /// three times over where near-to-far tests and rejects them. The
    /// depth buffer makes the picture the same for opaque faces; the
    /// translucent ones are ordered by the caller.
    ///
    /// **The near and far distances are the caller's**: the main frame's are
    /// the `VIEW` record's (`self.near`, `self.far`), and the radar's plan
    /// sets its own far, the range less the `PLNT` floor (`0x1004C530`),
    /// keeping the near.
    #[must_use]
    pub fn visible(
        &self,
        frustum: &Frustum,
        near: f32,
        far: f32,
    ) -> (Vec<Range<usize>>, Vec<Range<usize>>, GatherStats) {
        self.visible_for(frustum, near, far, true)
    }

    /// [`Self::visible`], with `sheets_whole` false where the view must keep
    /// the reading (the image enhancement view, which outlines the world's
    /// faces and not the far scenery's). L10: with [`Self::whole_sheets`]
    /// set and `sheets_whole`, a terrain sheet the frustum's sides keep comes
    /// back with the far scenery, past the far distance; a plan's slabs (the
    /// radar, a shadow cascade) keep the reading.
    #[must_use]
    pub fn visible_for(
        &self,
        frustum: &Frustum,
        near: f32,
        far: f32,
        sheets_whole: bool,
    ) -> (Vec<Range<usize>>, Vec<Range<usize>>, GatherStats) {
        let whole = self.whole_sheets && sheets_whole && frustum.slab.is_none();
        // L13: every other body past the far distance too, under Enhanced.
        let body_far = self.body_far(frustum, far, sheets_whole);
        let mut scenery = Vec::new();
        let mut world: Vec<(f32, Range<usize>)> = Vec::new();
        let mut stats = GatherStats::default();
        // **The far scenery through the plan's cull too.** The main frame
        // draws it in its own pass with no far distance; the radar's frame
        // (`0x1004C64C`) has no such pass and the far scenery is one node
        // of the world list its gather takes, so it stands or falls by the
        // slabs like any other.
        for body in &self.bodies {
            if body.far_scenery
                && (frustum.slab.is_none()
                    || cull(frustum, near, far, body.centre, body.radius).is_none())
            {
                scenery.push(body.faces.clone());
            }
        }
        let depth_of = |body: &PlacedBody| body.centre.minus(frustum.eye).dot(frustum.forward);
        match self.mode {
            DrawDistance::Far => {
                for body in &self.bodies {
                    if !body.far_scenery {
                        world.push((depth_of(body), body.faces.clone()));
                    }
                }
                stats.drawn = world.len();
            }
            DrawDistance::Original => {
                stats.cells = 1;
                for body in &self.bodies {
                    if body.far_scenery {
                        continue;
                    }
                    stats.considered += 1;
                    let reach = if whole && body.sheet {
                        f32::INFINITY
                    } else {
                        body_far
                    };
                    match cull(frustum, near, reach, body.centre, body.radius) {
                        Some(Cull::BeyondFar) => stats.beyond_far += 1,
                        Some(Cull::BehindNear) => stats.behind_near += 1,
                        Some(Cull::Beside | Cull::Above) => stats.beside += 1,
                        None if whole && body.sheet => {
                            stats.drawn += 1;
                            stats.whole_sheets += 1;
                            scenery.push(body.faces.clone());
                        }
                        None => {
                            stats.drawn += 1;
                            world.push((depth_of(body), body.faces.clone()));
                        }
                    }
                }
            }
        }
        world.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut world: Vec<Range<usize>> = world.into_iter().map(|(_, range)| range).collect();
        world.extend(self.unplaced.iter().cloned());
        stats.faces = world.iter().map(ExactSizeIterator::len).sum();
        (scenery, world, stats)
    }
}

/// The **device's** fog end, the plugin configuration block's `+0x1C`.
///
/// `renderer-plugin-interface.md` records the field as the far/limit
/// distance with a value of `50000.0`, its offsets confirmed by a reader in
/// each of the three plugins, and `frame-draw-reach.md` records the block's
/// `+0x10`, `+0x18` and `+0x1C` being issued as `D3DLIGHTSTATE` 4, 5 and 6 —
/// the fog mode, start and end — at `0x10002C50`–`0x10002C7A`. So on an
/// accelerated device the fog is complete at 50,000 units, five hundred
/// metres, whatever the mission authors.
pub const DEVICE_FOG_DISTANCE: f32 = 50_000.0;

/// The distance at which the fog is complete: the device's, the mission's,
/// or a figure named outright.
///
/// **The device's by default, which is a choice between two recovered
/// numbers rather than a departure from one.** The mission's `density` third
/// field doubled is what the *engine* computes its per-vertex fog byte from,
/// and it runs to 160,000 units on `bet1` and 256,000 on `lut4` — a mile and
/// a half, over which a floor barely fades at all. The owner, comparing a
/// shot of the original against ours, reported the fade arriving far too
/// late; at the device's 50,000 the two agree. An accelerated device is what
/// he plays and what this client opens with.
///
/// `MERCS_FOG_DISTANCE=record` takes the mission's instead, and a number
/// takes that number, in world units.
fn fog_distance(record: &MissionParameters) -> Option<f32> {
    match std::env::var("MERCS_FOG_DISTANCE") {
        Ok(value) if value.trim().eq_ignore_ascii_case("record") => record.fog_distance(),
        Ok(value) => value
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|d| d.is_finite() && *d > 0.0)
            .or(Some(DEVICE_FOG_DISTANCE)),
        Err(_) => Some(DEVICE_FOG_DISTANCE),
    }
    .filter(|_| record.fog_distance().is_some())
}

fn tuned_fog(
    fog: Option<(f32, [u8; 3])>,
    density: Option<[f32; 3]>,
    gain: f32,
) -> Option<(f32, [u8; 3])> {
    if density == Some([0.0; 3]) {
        None
    } else {
        fog.map(|(distance, colour)| (distance * gain, colour))
    }
}

/// **Enhanced's fog range, as a share of the device's 500 m**: 2.5, the
/// owner's 1.25 km (B4, N11). Wave 3's was 1.5 (750 m), which
/// `MERCS_FOG_TUNING=1.5` keeps.
pub const DEFAULT_FOG_TUNING: f32 = 2.5;

/// **sol1's Enhanced fog range, as a share of the device's 500 m**: 1.5,
/// 750 m on the smooth curve, the owner's choice from the stage 9
/// comparisons ("750 m smooth looks good to me for the sol1 fog. Lets lock
/// that in."); every other map keeps [`DEFAULT_FOG_TUNING`]. sol1 alone
/// authors a red fog (`fog=255,0,0`, the only one of the 16-bit
/// `SKYGND.PAR`'s 94 records), and his choice was made for it.
pub const SOL1_FOG_TUNING: f32 = 1.5;

/// `MERCS_SOL1_FOG_TUNING=<gain>|map`: sol1's range over the device's 500 m
/// ([`SOL1_FOG_TUNING`] by default), or `map` for every map's
/// (`MERCS_FOG_TUNING`'s). `MERCS_FOG_TUNING=legacy` takes both back.
pub const SOL1_FOG_TUNING_ENV: &str = "MERCS_SOL1_FOG_TUNING";

/// **The sandstorm's maps**: the two whose `SKYGND.PAR` records alone of
/// the 94 author a fog of 8,000 units (`fog=134,113,93 density=4000,0,4000`;
/// the next shortest is the iva maps' 40,000), mcc3 and its alternative
/// mcc6. The owner, checklist 35 on mcc3scn1: "this mission implies a bit of
/// a sandstorm is raging ... we need to also have the fog effect appear much
/// closer in"; of mcc6scn1: "it will also need the closer fog distance".
pub const SANDSTORM_MISSIONS: [&str; 2] = ["mcc3", "mcc6"];

/// **The sandstorm's Enhanced fog range, as a share of the device's
/// 500 m**: 0.5, 250 m on the smooth curve, with the sky veiled
/// ([`SANDSTORM_SKY_FOG_HEIGHT`]): the owner's pick from the stills of
/// 2026-11-28 ("250 m, sky veiled").
pub const SANDSTORM_FOG_TUNING: f32 = 0.5;

/// **The sandstorm's sky**: its fog layer as high as the fog distance, so
/// the whole sky is drawn in the fog's colour (`sky_modern`; every other
/// map's layer is [`crate::sky_modern::HAZE_DEGREES`]'s).
pub const SANDSTORM_SKY_FOG_HEIGHT: f32 = 1.0;

/// `MERCS_SANDSTORM=off`: the sandstorm's maps take every map's fog range
/// and sky, as build 35 drew them.
pub const SANDSTORM_LEVER: &str = "MERCS_SANDSTORM";

/// **Whether a mission draws the sandstorm** (Enhanced; the callers ask
/// only under it): one of [`SANDSTORM_MISSIONS`] by its record's key, and
/// the lever's `word` not `off`.
#[must_use]
pub fn sandstorm(mission: Option<&str>, word: Option<&str>) -> bool {
    !word.is_some_and(|w| w.trim().eq_ignore_ascii_case("off"))
        && mission.is_some_and(|m| SANDSTORM_MISSIONS.iter().any(|s| m.eq_ignore_ascii_case(s)))
}

/// **The range a mission's fog takes**: sol1's own
/// ([`SOL1_FOG_TUNING`], or `sol1_word`'s number), chosen by the record's
/// mission key, and `map_gain` for every other map or where `sol1_word` is
/// `map`. By the key rather than by the red fog: his decision names sol1,
/// and a rule on the fog's colour would take any record that authored one
/// later without his word.
#[must_use]
pub fn mission_fog_gain(mission: Option<&str>, map_gain: f32, sol1_word: Option<&str>) -> f32 {
    if mission != Some("sol1") {
        return map_gain;
    }
    match sol1_word.map(str::trim) {
        Some(word) if word.eq_ignore_ascii_case("map") => map_gain,
        Some(word) => word
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(SOL1_FOG_TUNING),
        None => SOL1_FOG_TUNING,
    }
}

/// **The debris trails in the mist's layer of fog** (ADR 0207): each
/// particle drawn toward the fog's colour by the layer's share of its sight
/// line from `eye`, as every fogging pass takes it. The original fogs no
/// particle by depth (the device leaves a flat-blended face unfogged), and
/// without a layer nothing changes; but a dark trail standing clear inside
/// the layer reads as a hole in it.
pub fn layer_particles(
    particles: &mut [mercs_render::raster::Particle],
    fog: Option<Fog>,
    eye: Vec3,
) {
    let Some(layer) = fog.and_then(|f| f.layer) else {
        return;
    };
    let layer = layer.seen_from([eye.x, eye.y, eye.z]);
    for particle in particles {
        let p = particle.position;
        let about = [p.x - eye.x, p.y - eye.y, p.z - eye.z];
        let share = layer.share(about);
        if share <= 0.0 {
            continue;
        }
        let mist = layer.mist(about);
        particle.colour = std::array::from_fn(|k| {
            let c = f32::from(particle.colour[k]);
            (c + (mist[k] * 255.0 - c) * share)
                .round()
                .clamp(0.0, 255.0) as u8
        });
    }
}

/// `MERCS_FOG_LAYER=off`: the mist sheet as before, and no layer of fog
/// (ADR 0207); anything else, or nothing, is the layer where it applies.
pub const FOG_LAYER_LEVER: &str = "MERCS_FOG_LAYER";

/// `MERCS_FOG_LAYER_DENSITY=<per square metre>`: the layer's thickness, by
/// eye (ADR 0207); [`FOG_LAYER_DENSITY`] unset or unreadable.
pub const FOG_LAYER_DENSITY_LEVER: &str = "MERCS_FOG_LAYER_DENSITY";

/// **The layer's top**: the height of `skydomf`'s level mist sheet over the
/// original's floor, 233 units (2.33 m), held at that world height as the
/// dome follows the camera (`0x10055758`; ADR 0207). The records' own
/// altitude term agrees: clear above 200 units.
pub const FOG_LAYER_TOP: f32 = 233.0;

/// **The layer's density by default**, per metre of sight line per metre of
/// depth below the top. ADR 0207's starting value was 0.003 (about 200 m of
/// sight 5 m under the top and 70 m at 15 m under); the owner, from the
/// hill's stills: "a bit too thick", so a third of that (round
/// twenty-four), and no denser than 5 m under ([`FOG_LAYER_DEEPEST`]):
/// about 600 m of sight 5 m under and deeper, and from the hill on wol1 a
/// basin half veiled in banks instead of one flat band.
pub const FOG_LAYER_DENSITY: f32 = 0.001;

/// `MERCS_FOG_LAYER_VARIATION=<0 to 1>`: how much the field varies the
/// layer, 0 the even layer (the first build's); [`FOG_LAYER_VARIATION`]
/// unset or unreadable.
pub const FOG_LAYER_VARIATION_LEVER: &str = "MERCS_FOG_LAYER_VARIATION";

/// `MERCS_FOG_LAYER_DRIFT=<metres a second>`: how fast the field drifts
/// along the map's wind, 0 still; [`FOG_LAYER_DRIFT`] unset or unreadable.
pub const FOG_LAYER_DRIFT_LEVER: &str = "MERCS_FOG_LAYER_DRIFT";

/// `MERCS_FOG_LAYER_COLOUR=<r,g,b>` (0 to 255): the mist's own colour before
/// the scene lights it; `fog`: the fog's colour unlit, as the first build
/// drew the layer; [`FOG_LAYER_ALBEDO`] unset or unreadable.
pub const FOG_LAYER_COLOUR_LEVER: &str = "MERCS_FOG_LAYER_COLOUR";

/// `MERCS_FOG_LAYER_BANK=<metres>`: the size of the field's banks (its
/// larger cells); [`FOG_LAYER_BANK`] unset or unreadable.
pub const FOG_LAYER_BANK_LEVER: &str = "MERCS_FOG_LAYER_BANK";

/// **The field's variation by default**: banks of twice the density and
/// gaps of a tenth, and the top swung by [`FOG_LAYER_BILLOW`].
pub const FOG_LAYER_VARIATION: f32 = 1.0;

/// **The field's drift by default**, metres a second along the map's wind:
/// about the smoke's (`atmospherics`, 1.4 m/s), its finer cells half as
/// fast again.
pub const FOG_LAYER_DRIFT: f32 = 1.5;

/// **The mist's own colour by default**: a pale grey (sRGB), which the
/// scene's light brightens or dims and tints a little: on wol1 it lights
/// to about 173,175,159, the original's sheet's 175,178,162 over the
/// ground there (paler first, 0.9, read as snow beside the olive scene).
pub const FOG_LAYER_ALBEDO: [f32; 3] = [0.78, 0.79, 0.78];

/// **The field's banks by default**, metres across: "tens of metres".
pub const FOG_LAYER_BANK: f32 = 40.0;

/// **How far the field lifts and lowers the top** at full variation,
/// metres each way.
pub const FOG_LAYER_BILLOW: f32 = 3.0;

/// `MERCS_FOG_LAYER_DEEPEST=<metres>|none`: the depth under the top the
/// density stops rising at; `none` for the first build's law (rising
/// however deep); [`FOG_LAYER_DEEPEST`] unset or unreadable.
pub const FOG_LAYER_DEEPEST_LEVER: &str = "MERCS_FOG_LAYER_DEEPEST";

/// **The depth the density stops rising at by default**, metres under the
/// top: a basin 40 m deep fills with a mist the eye reaches into from its
/// rim, and not a wall (the first build's rose for ever: from the hill on
/// wol1 the basin read as one flat band at any density).
pub const FOG_LAYER_DEEPEST: f32 = 5.0;

/// `MERCS_FOG_LAYER_LOOK=first`: the layer as round twenty-four's first
/// build drew it, the control for this look (an even layer of the fog's
/// colour, unlit, rising for ever, at 0.003 unless
/// `MERCS_FOG_LAYER_DENSITY` says); each look lever still wins.
pub const FOG_LAYER_LOOK_LEVER: &str = "MERCS_FOG_LAYER_LOOK";

/// The first build's density (ADR 0207's starting value), which
/// `MERCS_FOG_LAYER_LOOK=first` flies.
pub const FOG_LAYER_FIRST_DENSITY: &str = "0.003";

/// World units in a metre.
const UNITS_PER_METRE: f32 = 100.0;

/// **The mist's look** from its levers (round twenty-four): the field's
/// variation and banks, its drift, its own colour and the depth its density
/// stops rising at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerLook {
    /// `0..=1`.
    pub variation: f32,
    /// Metres a second.
    pub drift: f32,
    /// sRGB `0..=1`, or `None` for the fog's colour unlit.
    pub albedo: Option<[f32; 3]>,
    /// Metres.
    pub bank: f32,
    /// Metres, or `None` for no cap.
    pub deepest: Option<f32>,
    /// Whether `MERCS_FOG_LAYER_LOOK=first` asked for the first build's
    /// look (its density too, unless the density lever says).
    pub first: bool,
}

impl LayerLook {
    /// The levers' values read through `lever` (a lever's name to its
    /// value), each its default unset or unreadable: this look's, or under
    /// `MERCS_FOG_LAYER_LOOK=first` the first build's.
    #[must_use]
    pub fn from_levers(lever: impl Fn(&str) -> Option<String>) -> Self {
        let first =
            lever(FOG_LAYER_LOOK_LEVER).is_some_and(|v| v.trim().eq_ignore_ascii_case("first"));
        let number = |name: &str| {
            lever(name)
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
        };
        let default_albedo = (!first).then_some(FOG_LAYER_ALBEDO);
        let albedo = match lever(FOG_LAYER_COLOUR_LEVER).as_deref().map(str::trim) {
            Some(v) if v.eq_ignore_ascii_case("fog") => None,
            Some(v) => {
                let parts: Vec<f32> = v
                    .split(',')
                    .filter_map(|p| p.trim().parse::<f32>().ok())
                    .filter(|p| p.is_finite())
                    .collect();
                match parts[..] {
                    [r, g, b] if v.split(',').count() == 3 => {
                        Some([r, g, b].map(|c| c.clamp(0.0, 255.0) / 255.0))
                    }
                    _ => default_albedo,
                }
            }
            None => default_albedo,
        };
        let deepest = match lever(FOG_LAYER_DEEPEST_LEVER).as_deref().map(str::trim) {
            Some(v) if v.eq_ignore_ascii_case("none") => None,
            _ => number(FOG_LAYER_DEEPEST_LEVER)
                .filter(|v| *v > 0.0)
                .or((!first).then_some(FOG_LAYER_DEEPEST)),
        };
        Self {
            variation: number(FOG_LAYER_VARIATION_LEVER)
                .map_or(if first { 0.0 } else { FOG_LAYER_VARIATION }, |v| {
                    v.min(1.0)
                }),
            drift: number(FOG_LAYER_DRIFT_LEVER).unwrap_or(if first {
                0.0
            } else {
                FOG_LAYER_DRIFT
            }),
            albedo,
            bank: number(FOG_LAYER_BANK_LEVER)
                .filter(|v| *v >= 1.0)
                .unwrap_or(FOG_LAYER_BANK),
            deepest,
            first,
        }
    }

    /// `layer` with this look's field, drifting along `wind` (a unit vector
    /// or zero), and its cap.
    #[must_use]
    pub fn applied(self, layer: FogLayer, wind: [f32; 2]) -> FogLayer {
        let speed = self.drift * UNITS_PER_METRE;
        FogLayer {
            variation: self.variation,
            bank: self.bank * UNITS_PER_METRE,
            billow: FOG_LAYER_BILLOW * UNITS_PER_METRE,
            drift: [wind[0] * speed, wind[1] * speed],
            deepest: self
                .deepest
                .map_or(mercs_render::fog_layer::NO_DEEPEST, |d| d * UNITS_PER_METRE),
            ..layer
        }
    }
}

/// **Whether a mission draws the mist's layer, and how thick** (ADR 0207):
/// only for a record whose first `density` field is negative (the
/// original's altitude term turned upside down, a layer of fog lying on
/// the floor), only under Enhanced, and not with `lever` `off`. `density`
/// is the lever's per-square-metre value, read as the default when unset
/// or unreadable; the layer takes it per square world unit.
#[must_use]
pub fn fog_layer_for(
    record: Option<[f32; 3]>,
    enhanced: bool,
    lever: Option<&str>,
    density: Option<&str>,
) -> Option<FogLayer> {
    if !enhanced || !record.is_some_and(|d| d[0] < 0.0) {
        return None;
    }
    if lever.is_some_and(|v| v.trim().eq_ignore_ascii_case("off")) {
        return None;
    }
    let per_square_metre = density
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(FOG_LAYER_DENSITY);
    // An even layer here; its look (`LayerLook`) and its light are the
    // caller's.
    Some(FogLayer::even(
        FOG_LAYER_TOP,
        per_square_metre / (UNITS_PER_METRE * UNITS_PER_METRE),
        [0; 3],
    ))
}

/// `MERCS_FOG_CURVE=linear|smooth|haze`: the Enhanced fog's ramp to its
/// range (N11; [`FogCurve`]). Classic and `MERCS_FOG_TUNING=legacy` keep the
/// original's line whatever it says.
pub const FOG_CURVE_ENV: &str = "MERCS_FOG_CURVE";

/// `MERCS_FOG_FAR=fog|record`: whether Enhanced's far distance reaches its
/// tuned fog (`fog`, the default; N11) or stays as before N11 (`record`, the
/// greater of the `VIEW` far and the record's fog distance).
pub const FOG_FAR_ENV: &str = "MERCS_FOG_FAR";

/// **The ramp with no lever**: the smoothstep, clearer than the line near
/// the eye and with no corner where the fog completes — the reading of "a
/// bit more of a ramp" put to the owner with the other two (N11).
pub const DEFAULT_FOG_CURVE: FogCurve = FogCurve::Smooth;

/// A reviewable range adjustment. Both light spaces take the same distance;
/// this does not conceal linear-light differences by changing their inputs.
fn fog_tuning_gain(value: Option<&str>) -> Option<f32> {
    match value.map(str::trim) {
        Some("legacy" | "off") => None,
        Some(value) => value
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
            .or(Some(DEFAULT_FOG_TUNING)),
        None => Some(DEFAULT_FOG_TUNING),
    }
}

/// The lever's curve, or [`DEFAULT_FOG_CURVE`] for none or a word it does
/// not know.
fn fog_curve(value: Option<&str>) -> FogCurve {
    value
        .and_then(FogCurve::from_word)
        .unwrap_or(DEFAULT_FOG_CURVE)
}

/// The far distance, raised to the fog's where the fog runs further: the
/// world ends where the fog has completed, not before it, so no face is cut
/// against the sky while it still shows through the fog.
fn far_reaching(far: f32, fog: Option<(f32, [u8; 3])>) -> f32 {
    match fog {
        Some((distance, _)) if distance.is_finite() && distance > far => distance,
        _ => far,
    }
}

/// The fog byte's scale from the `density` fields and the camera height, as
/// `0x1006A594`–`0x1006A63D` computes it; see
/// `MissionParameters::fog_scale`, which this restates on the parsed fields.
fn scale_for(density: [f32; 3], camera_y: f32) -> f32 {
    let [a, b, _] = density;
    if a == 0.0 {
        return 1.0;
    }
    if camera_y > 0.0 {
        let s = if a > 0.0 { a / camera_y } else { -a * camera_y };
        if s < b {
            b
        } else if s < 1.0 {
            s
        } else {
            1.0
        }
    } else if a < 0.0 {
        b
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **sol1's fog runs to 750 m** (E6) whatever every map's range says,
    /// unless its own lever says `map`; every other map takes the map's.
    #[test]
    fn sol1_s_fog_takes_its_own_range() {
        assert_eq!(mission_fog_gain(Some("sol1"), 2.5, None), 1.5);
        assert_eq!(mission_fog_gain(Some("sol1"), 1.0, None), 1.5);
        assert_eq!(mission_fog_gain(Some("sol1"), 2.5, Some("map")), 2.5);
        assert_eq!(mission_fog_gain(Some("sol1"), 2.5, Some("2")), 2.0);
        assert_eq!(mission_fog_gain(Some("sol1"), 2.5, Some("nonsense")), 1.5);
        for other in [Some("sol2"), Some("sig2"), None] {
            assert_eq!(mission_fog_gain(other, 2.5, Some("3")), 2.5);
        }
        let device = DEVICE_FOG_DISTANCE * mission_fog_gain(Some("sol1"), DEFAULT_FOG_TUNING, None);
        assert_eq!(device, 75_000.0, "750 m");
    }

    /// **The sandstorm is mcc3 and mcc6's** (checklist 35) by the record's
    /// key in either case, 250 m, unless its lever says `off`.
    #[test]
    fn the_sandstorm_is_mcc3_and_mcc6_s() {
        for mission in ["mcc3", "mcc6", "MCC3"] {
            assert!(sandstorm(Some(mission), None), "{mission}");
            assert!(sandstorm(Some(mission), Some("on")), "{mission}");
            assert!(!sandstorm(Some(mission), Some(" OFF ")), "{mission}");
        }
        for other in [Some("mcc1"), Some("mcc5"), Some("iva1"), Some("sol1"), None] {
            assert!(!sandstorm(other, None), "{other:?}");
        }
        assert_eq!(
            DEVICE_FOG_DISTANCE * SANDSTORM_FOG_TUNING,
            25_000.0,
            "250 m"
        );
    }

    #[test]
    fn enhanced_fog_tuning_is_explicit_finite_and_reversible() {
        let fog = Some((50_000., [250, 200, 150]));
        assert_eq!(tuned_fog(None, None, 1.5), None);
        assert_eq!(tuned_fog(fog, Some([0.; 3]), 1.5), None);
        assert_eq!(
            tuned_fog(fog, Some([0., 0., 128_000.]), 1.5),
            Some((75_000., [250, 200, 150]))
        );
        assert_eq!(
            tuned_fog(fog, Some([0., 0., 128_000.]), DEFAULT_FOG_TUNING),
            Some((125_000., [250, 200, 150])),
            "N11: 1.25 km by default"
        );
        assert_eq!(
            tuned_fog(Some((0., [1, 2, 3])), Some([-0.005, 0.1, 0.]), 1.5),
            Some((0., [1, 2, 3]))
        );
        assert_eq!(fog_tuning_gain(None), Some(2.5));
        assert_eq!(fog_tuning_gain(Some("1.5")), Some(1.5));
        assert_eq!(fog_tuning_gain(Some("legacy")), None);
        assert_eq!(fog_tuning_gain(Some("2")), Some(2.0));
        for invalid in ["NaN", "inf", "-1", "0"] {
            assert_eq!(fog_tuning_gain(Some(invalid)), Some(2.5));
        }
        assert_eq!(fog_curve(None), FogCurve::Smooth);
        assert_eq!(fog_curve(Some("linear")), FogCurve::Linear);
        assert_eq!(fog_curve(Some(" Haze ")), FogCurve::Haze);
        assert_eq!(fog_curve(Some("steep")), FogCurve::Smooth);
        for (curve, step) in [
            (FogCurve::Linear, 0.00101),
            (FogCurve::Smooth, 0.00151),
            (FogCurve::Haze, 0.00201),
        ] {
            for distance in [50_000.0, 75_000.0, 125_000.0] {
                let fog = mercs_render::device::FogDepth {
                    distance,
                    scale: 1.0,
                    curve,
                };
                let samples: Vec<_> = (0..=1000)
                    .map(|n| fog.fraction(n as f32 * distance / 1000.0))
                    .collect();
                assert_eq!(samples[0], 0.0);
                assert_eq!(samples[1000], 1.0);
                assert!(
                    samples
                        .windows(2)
                        .all(|w| w[1] >= w[0] && w[1] - w[0] < step),
                    "{curve:?} at {distance}"
                );
            }
        }
    }

    /// **The far reaches the fog** (N11): a world whose far stops short of
    /// the tuned fog is drawn to the fog's distance; a far already beyond it
    /// and a clear world keep theirs.
    #[test]
    fn the_far_distance_reaches_the_tuned_fog() {
        let colour = [1, 2, 3];
        assert_eq!(far_reaching(80_000.0, Some((125_000.0, colour))), 125_000.0);
        assert_eq!(
            far_reaching(256_000.0, Some((125_000.0, colour))),
            256_000.0
        );
        assert_eq!(far_reaching(80_000.0, None), 80_000.0);
        assert_eq!(
            far_reaching(80_000.0, Some((f32::INFINITY, colour))),
            80_000.0
        );
    }

    /// **The radar plan's fog follows the curve** (N11): the line gives the
    /// plan's byte as before, to the bit, and the smoothstep the clearer
    /// plan its curve gives at the range.
    #[test]
    fn the_plan_fog_takes_the_curve() {
        let world = MissionWorld::default();
        let mut reach =
            DrawReach::from_world(&world, None, None, DrawDistance::Original, FogMode::World);
        reach.fog = Some((125_000.0, [10, 20, 30]));
        let eye = Vec3::new(0.0, 0.0, 0.0);
        let line = reach.plan_reach(25_000.0, eye).fog.expect("fogged");
        assert_eq!(line.scale.to_bits(), (1.0f32 - 0.2).to_bits());
        reach.curve = FogCurve::Smooth;
        let smooth = reach.plan_reach(25_000.0, eye).fog.expect("fogged");
        assert!((smooth.scale - (1.0 - FogCurve::Smooth.share(0.2))).abs() < 1e-6);
        assert_eq!(smooth.curve, FogCurve::Smooth);
    }

    /// The cell arithmetic, including the truncation that folds the row just
    /// below the grid into its first cell.
    #[test]
    fn a_coordinate_cells_as_the_original_does() {
        assert_eq!(cell_of(-150_000.0), 0);
        assert_eq!(cell_of(0.0), 6);
        assert_eq!(cell_of(24_999.0), 6);
        assert_eq!(cell_of(25_000.0), 7);
        assert_eq!(cell_of(149_999.0), 11);
        assert_eq!(cell_of(150_000.0), 12, "the first cell off the grid");
        assert_eq!(cell_of(-160_000.0), 0, "the row below the grid folds in");
        assert_eq!(cell_of(-200_000.0), -1);
        assert!(!on_grid((12, 0)));
        assert!(on_grid((0, 11)));
    }

    /// Sector 0 is a heading within 22 degrees of `+Z` either way, and the
    /// sectors go round through `+X` at 90.
    #[test]
    fn headings_fall_into_eight_sectors_about_the_axes() {
        assert_eq!(sector_of(0.0), 0);
        assert_eq!(sector_of(22.0), 0);
        assert_eq!(sector_of(23.0), 1);
        assert_eq!(sector_of(-22.0), 0);
        assert_eq!(sector_of(-23.0), 7);
        assert_eq!(sector_of(90.0), 2);
        assert_eq!(sector_of(180.0), 4);
        assert_eq!(sector_of(270.0), 6);
        assert_eq!(sector_of(359.0), 0);
    }

    /// Facing `+Z` from the grid's centre, the gather is the camera's row
    /// three wide and the two rows ahead five wide: thirteen cells, the
    /// camera's own last.
    #[test]
    fn the_gather_facing_an_axis_is_a_thirteen_cell_wedge_ahead() {
        let cells = gathered_cells(0.0, 0.0, 0.0);
        assert_eq!(cells.len(), 13);
        assert_eq!(*cells.last().unwrap(), (6, 6));
        let mut sorted = cells.clone();
        sorted.sort_unstable();
        let mut expected = Vec::new();
        for dx in -2..=2 {
            expected.push((6 + dx, 8));
            expected.push((6 + dx, 7));
        }
        for dx in -1..=1 {
            expected.push((6 + dx, 6));
        }
        expected.sort_unstable();
        assert_eq!(sorted, expected);
        // Facing `−Z` is the mirror.
        let back = gathered_cells(0.0, 0.0, 180.0);
        assert_eq!(back.len(), 13);
        assert!(back.contains(&(6, 4)) && back.contains(&(4, 4)) && !back.contains(&(6, 8)));
    }

    /// Facing a diagonal, fourteen cells: the ones the odd-sector tables
    /// list, which include one at `(+2, −2)` for `+X+Z`.
    #[test]
    fn the_gather_facing_a_diagonal_is_fourteen_cells() {
        let cells = gathered_cells(0.0, 0.0, 45.0);
        assert_eq!(cells.len(), 14);
        for expected in [
            (8, 8),
            (8, 4),
            (5, 8),
            (7, 8),
            (8, 7),
            (8, 5),
            (5, 7),
            (6, 8),
            (7, 7),
            (8, 6),
            (7, 5),
            (6, 7),
            (7, 6),
            (6, 6),
        ] {
            assert!(
                cells.contains(&expected),
                "{expected:?} missing from {cells:?}"
            );
        }
    }

    /// At the grid's edge the cells off it are left out.
    #[test]
    fn cells_off_the_grid_are_not_gathered() {
        let cells = gathered_cells(140_000.0, 140_000.0, 0.0);
        assert!(cells.iter().all(|cell| on_grid(*cell)));
        // The two rows ahead are off the grid, and so is the cell to the
        // right: the cell to the left and the camera's own remain.
        assert_eq!(cells, vec![(10, 11), (11, 11)]);
    }

    fn frustum() -> Frustum {
        Frustum::looking(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            std::f32::consts::FRAC_PI_2,
            1.0,
        )
    }

    /// The node cull's four rejections and its acceptance.
    #[test]
    fn the_node_cull_rejects_by_far_near_and_the_sides() {
        let f = frustum();
        assert_eq!(
            cull(&f, 64.0, 1000.0, Vec3::new(0.0, 0.0, 500.0), 10.0),
            None
        );
        assert_eq!(
            cull(&f, 64.0, 1000.0, Vec3::new(0.0, 0.0, 1020.0), 10.0),
            Some(Cull::BeyondFar)
        );
        assert_eq!(
            cull(&f, 64.0, 1000.0, Vec3::new(0.0, 0.0, 1005.0), 10.0),
            None,
            "a sphere straddling the far distance is drawn"
        );
        assert_eq!(
            cull(&f, 64.0, 1000.0, Vec3::new(0.0, 0.0, 40.0), 10.0),
            Some(Cull::BehindNear)
        );
        // A 90-degree field: the side planes are at |x| = z.
        assert_eq!(
            cull(&f, 64.0, 1000.0, Vec3::new(600.0, 0.0, 500.0), 10.0),
            Some(Cull::Beside)
        );
        assert_eq!(
            cull(&f, 64.0, 1000.0, Vec3::new(505.0, 0.0, 500.0), 10.0),
            None
        );
        assert_eq!(
            cull(&f, 64.0, 1000.0, Vec3::new(0.0, 600.0, 500.0), 10.0),
            Some(Cull::Above)
        );
        assert_eq!(
            cull(&f, 64.0, f32::INFINITY, Vec3::new(0.0, 0.0, 1e9), 10.0),
            None,
            "an infinite far distance is the sky pass's"
        );
    }

    /// **L10: under Enhanced a terrain sheet is drawn whole.** Three bodies
    /// 5 km ahead of a camera with a 1 km far distance: a sheet, a
    /// structure, and a sheet off to the side. With [`DrawReach::whole_sheets`]
    /// the ahead sheet comes back with the far scenery and the rest stay
    /// culled; without it (Classic, `MERCS_SHEET_REACH=view`), with the
    /// view's flag off (the image enhancement view) and through a plan's
    /// slabs, all are culled as before.
    #[test]
    fn under_enhanced_a_terrain_sheet_is_drawn_past_the_far_distance() {
        let body = |at: Vec3, faces: Range<usize>, sheet: bool| PlacedBody {
            faces,
            centre: at,
            radius: 100.0,
            cell: None,
            far_scenery: false,
            sheet,
        };
        let mut reach = DrawReach::from_world(
            &MissionWorld::default(),
            None,
            None,
            DrawDistance::Original,
            FogMode::World,
        );
        reach.bodies = vec![
            body(Vec3::new(0.0, 0.0, 5_000.0), 0..10, true),
            body(Vec3::new(0.0, 0.0, 5_000.0), 10..20, false),
            body(Vec3::new(9_000.0, 0.0, 5_000.0), 20..30, true),
        ];
        let f = frustum();
        let (scenery, world, stats) = reach.visible(&f, 64.0, 1_000.0);
        assert!(
            scenery.is_empty() && world.is_empty(),
            "the reading culls all three"
        );
        assert_eq!(stats.beyond_far, 3, "the far test comes first");
        reach.whole_sheets = true;
        let (scenery, world, stats) = reach.visible(&f, 64.0, 1_000.0);
        assert_eq!(
            scenery,
            vec![0..10],
            "the sheet ahead, with the far scenery"
        );
        assert!(
            world.is_empty(),
            "the structure stays culled by the far distance"
        );
        assert_eq!(
            (stats.whole_sheets, stats.beside),
            (1, 1),
            "the side sheet by the sides"
        );
        let (scenery, _, _) = reach.visible_for(&f, 64.0, 1_000.0, false);
        assert!(
            scenery.is_empty(),
            "the image enhancement view keeps the reading"
        );
        let plan = Frustum::plan(
            Vec3::new(0.0, 1_000.0, 0.0),
            Vec3::new(0.0, -1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            10_000.0,
            10_000.0,
        );
        let (scenery, world, _) = reach.visible(&plan, 64.0, 500.0);
        assert!(
            scenery.is_empty() && world.is_empty(),
            "a plan's slabs keep the reading"
        );
        assert!(sheet_reach_whole(None) && sheet_reach_whole(Some("whole")));
        assert!(!sheet_reach_whole(Some(" View ")));
    }

    /// **L13: under Enhanced the world is drawn as far as the sheets.** The
    /// same three bodies as L10's test, 5 km ahead past a 1 km far distance:
    /// with [`DrawReach::whole_world`] the structure ahead is drawn in the
    /// lit world's pass (not the far scenery's), the side sheet stays
    /// culled by the sides, and the world pass's faces take no far
    /// distance; the image enhancement view, a plan's slabs, Classic and
    /// `MERCS_WORLD_REACH=view` keep the reading.
    #[test]
    fn under_enhanced_the_world_is_drawn_as_far_as_the_sheets() {
        let body = |at: Vec3, faces: Range<usize>, sheet: bool| PlacedBody {
            faces,
            centre: at,
            radius: 100.0,
            cell: None,
            far_scenery: false,
            sheet,
        };
        let mut reach = DrawReach::from_world(
            &MissionWorld::default(),
            None,
            None,
            DrawDistance::Original,
            FogMode::World,
        );
        reach.far = 1_000.0;
        reach.bodies = vec![
            body(Vec3::new(0.0, 0.0, 5_000.0), 0..10, true),
            body(Vec3::new(0.0, 0.0, 5_000.0), 10..20, false),
            body(Vec3::new(9_000.0, 0.0, 5_000.0), 20..30, true),
        ];
        reach.whole_sheets = true;
        let f = frustum();
        let eye = Vec3::new(0.0, 0.0, 0.0);
        let (_, world, _) = reach.visible(&f, 64.0, 1_000.0);
        assert!(world.is_empty(), "the reading culls the structure");
        assert_eq!(reach.world_reach(eye).far, 1_000.0);
        reach.whole_world = true;
        let (scenery, world, stats) = reach.visible(&f, 64.0, 1_000.0);
        assert_eq!(scenery, vec![0..10], "the sheet with the far scenery");
        assert_eq!(world, vec![10..20], "the structure in the lit world");
        assert_eq!((stats.beyond_far, stats.beside), (0, 1));
        assert_eq!(reach.world_reach(eye).far, f32::INFINITY);
        assert_eq!(reach.body_far(&f, 1_000.0, true), f32::INFINITY);
        assert_eq!(reach.body_far(&f, 1_000.0, false), 1_000.0);
        assert_eq!(reach.enhancement_far(), 1_000.0);
        let (_, world, _) = reach.visible_for(&f, 64.0, 1_000.0, false);
        assert!(
            world.is_empty(),
            "the image enhancement view keeps the reading"
        );
        let plan = Frustum::plan(
            Vec3::new(0.0, 1_000.0, 0.0),
            Vec3::new(0.0, -1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            10_000.0,
            10_000.0,
        );
        assert_eq!(reach.body_far(&plan, 500.0, true), 500.0, "a plan's slabs");
        let (_, world, _) = reach.visible(&plan, 64.0, 500.0);
        assert!(world.is_empty(), "a plan's slabs keep the reading");
        reach.mode = DrawDistance::Far;
        assert_eq!(reach.enhancement_far(), f32::INFINITY);
        assert!(world_reach_whole(None) && world_reach_whole(Some("whole")));
        assert!(!world_reach_whole(Some(" View ")));
    }

    /// **L13: a box is seen unless it lies behind the eye or past a side.**
    #[test]
    fn a_frustum_sees_a_box_unless_it_is_behind_or_beside() {
        let f = frustum();
        let seen = |c: [f32; 3], h: f32| f.sees_box(c.map(|v| v - h), c.map(|v| v + h));
        assert!(seen([0.0, 0.0, 1_000.0], 10.0), "ahead");
        assert!(!seen([0.0, 0.0, -1_000.0], 10.0), "behind");
        assert!(seen([0.0, 0.0, -5.0], 10.0), "about the eye");
        assert!(!seen([2_000.0, 0.0, 1_000.0], 10.0), "past the right side");
        assert!(!seen([-2_000.0, 0.0, 1_000.0], 10.0), "past the left side");
        assert!(!seen([0.0, 2_000.0, 1_000.0], 10.0), "above");
        assert!(seen([1_050.0, 0.0, 1_000.0], 100.0), "straddling a side");
        let plan = Frustum::plan(
            Vec3::new(0.0, 1_000.0, 0.0),
            Vec3::new(0.0, -1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            10.0,
            10.0,
        );
        assert!(
            plan.sees_box([1e6; 3], [1e6 + 1.0; 3]),
            "a plan keeps every box"
        );
    }

    /// **Lane sheet-batch: a box the frustum holds has no box within it
    /// that the frustum turns away**, from eyes at the world's magnitudes;
    /// a box across a plane is seen and not held; a plan holds every box.
    #[test]
    fn a_held_box_has_every_box_within_it_seen() {
        let base = frustum();
        assert!(base.holds_box([-10.0, -10.0, 990.0], [10.0, 10.0, 1_010.0]));
        assert!(!base.holds_box([1_000.0, -10.0, 900.0], [1_100.0, 10.0, 1_100.0]));
        assert!(base.sees_box([1_000.0, -10.0, 900.0], [1_100.0, 10.0, 1_100.0]));
        assert!(
            !base.holds_box([-10.0, -10.0, -10.0], [10.0, 10.0, 10.0]),
            "about the eye"
        );
        // A stream of boxes about eyes far from the origin, looking every
        // way: of those held, each of its parts is seen (a cell, a
        // sub-cell, a corner's point and a face's sliver among them).
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f32 / (1u64 << 53) as f32
        };
        let (mut held, mut parts) = (0, 0);
        for _ in 0..4_000 {
            let eye = Vec3::new(
                (next() - 0.5) * 2.0e6,
                next() * 5_000.0,
                (next() - 0.5) * 2.0e6,
            );
            let turn = next() * std::f32::consts::TAU;
            let tilt = (next() - 0.5) * 1.2;
            let forward = Vec3::new(turn.sin() * tilt.cos(), tilt.sin(), turn.cos() * tilt.cos());
            let f = Frustum::looking(eye, forward, 1.0, 16.0 / 9.0);
            let ahead = 500.0 + next() * 200_000.0;
            let size = 100.0 + next() * 60_000.0;
            let across = (next() - 0.5) * ahead;
            let middle = [
                eye.x + forward.x * ahead + f.right.x * across,
                eye.y + forward.y * ahead + f.right.y * across,
                eye.z + forward.z * ahead + f.right.z * across,
            ];
            let low = middle.map(|v| v - size);
            let high = middle.map(|v| v + size);
            if !f.holds_box(low, high) {
                continue;
            }
            held += 1;
            assert!(f.sees_box(low, high), "a held box is seen");
            for _ in 0..24 {
                let a: [f32; 3] = std::array::from_fn(|i| low[i] + next() * (high[i] - low[i]));
                let b: [f32; 3] = std::array::from_fn(|i| low[i] + next() * (high[i] - low[i]));
                let (part_low, part_high): ([f32; 3], [f32; 3]) = (
                    std::array::from_fn(|i| a[i].min(b[i])),
                    std::array::from_fn(|i| a[i].max(b[i])),
                );
                assert!(f.sees_box(part_low, part_high), "a part of a held box");
                assert!(f.sees_box(part_low, part_low), "a point of a held box");
                let mut sliver = part_high;
                sliver[0] = part_low[0];
                assert!(f.sees_box(part_low, sliver), "a sliver of a held box");
                parts += 3;
            }
            for corner in 0..8 {
                let p: [f32; 3] = std::array::from_fn(|i| {
                    if corner >> i & 1 == 0 {
                        low[i]
                    } else {
                        high[i]
                    }
                });
                assert!(f.sees_box(p, p), "a held box's corner");
            }
        }
        assert!(held > 200 && parts > 10_000, "{held} held, {parts} parts");
        let plan = Frustum::plan(
            Vec3::new(0.0, 1_000.0, 0.0),
            Vec3::new(0.0, -1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            10.0,
            10.0,
        );
        assert!(
            plan.holds_box([1e6; 3], [1e6 + 1.0; 3]),
            "a plan holds every box"
        );
    }

    /// The plan's cull: a camera `range` above the Mech looking down, with
    /// the pane's top toward `+Z`; a sphere is kept while it touches the
    /// slabs, and the far distance is the ground's depth.
    #[test]
    fn the_plan_cull_tests_slabs_rather_than_planes() {
        let range = 200_000.0;
        let f = Frustum::plan(
            Vec3::new(0.0, range, 0.0),
            Vec3::new(0.0, -1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            range / 2.0,
            range / 3.0,
        );
        assert!(f.slab.is_some());
        assert!((f.up.z - 1.0).abs() < 1e-5, "the pane's top is +Z");
        assert!(
            (f.right.x + 1.0).abs() < 1e-5,
            "the pane's right is −X, the pilot's right"
        );
        let keep = |x: f32, z: f32, r: f32| cull(&f, 64.0, range, Vec3::new(x, 0.0, z), r);
        assert_eq!(keep(0.0, 0.0, 100.0), None);
        assert_eq!(keep(99_000.0, 0.0, 100.0), None);
        assert_eq!(keep(100_200.0, 0.0, 100.0), Some(Cull::Beside));
        assert_eq!(keep(100_050.0, 0.0, 100.0), None, "straddling the slab");
        assert_eq!(keep(0.0, -66_900.0, 100.0), Some(Cull::Above));
        // A body above the ground is deeper than nothing; one wholly below
        // the ground's depth is beyond the far.
        assert_eq!(
            cull(&f, 64.0, range, Vec3::new(0.0, -500.0, 0.0), 100.0),
            Some(Cull::BeyondFar)
        );
        assert_eq!(
            cull(&f, 64.0, range, Vec3::new(0.0, 5_000.0, 0.0), 100.0),
            None
        );
        // No straight-line far test in the plan's cull: a body at the
        // slab's edge on the ground is further than `range` from the eye
        // and is kept, where the main cull would have rejected it.
        assert_eq!(keep(99_900.0, 0.0, 100.0), None);
    }

    /// The fog scale from the density fields.
    #[test]
    fn the_fog_scale_thins_nothing_below_the_first_density_height() {
        assert_eq!(scale_for([4000.0, 0.0, 128_000.0], 300.0), 1.0);
        assert_eq!(scale_for([4000.0, 0.0, 128_000.0], 8000.0), 0.5);
        assert_eq!(scale_for([0.0, 0.0, 0.0], 8000.0), 1.0);
        assert_eq!(scale_for([-0.005, 0.1, 0.0], 10.0), 0.1);
    }

    /// **The mist's layer only where a record authors it** (ADR 0207): the
    /// wol records' negative first field under Enhanced; never Classic,
    /// never another record (a positive or zero first field, or none), and
    /// not with the lever off. The density lever is per square metre.
    #[test]
    fn the_layer_only_where_a_record_authors_it() {
        let wol = Some([-0.005, 0.1, 0.0]);
        let layer = fog_layer_for(wol, true, None, None).expect("wol's layer under Enhanced");
        assert_eq!(layer.top, 233.0);
        assert!((layer.density - FOG_LAYER_DENSITY / 10_000.0).abs() < 1e-12);
        assert_eq!(fog_layer_for(wol, false, None, None), None, "Classic");
        assert_eq!(
            fog_layer_for(wol, true, Some("off"), None),
            None,
            "the lever"
        );
        assert_eq!(fog_layer_for(wol, true, Some(" OFF "), None), None);
        assert!(fog_layer_for(wol, true, Some("on"), None).is_some());
        for other in [
            Some([2000.0, 0.0, 128_000.0]),
            Some([0.0, 0.0, 0.0]),
            Some([0.0, 0.0, 50_000.0]),
            None,
        ] {
            assert_eq!(fog_layer_for(other, true, None, None), None, "{other:?}");
        }
        let thick = fog_layer_for(wol, true, None, Some("0.006")).expect("the layer");
        assert!((thick.density - 0.006 / 10_000.0).abs() < 1e-12);
        let unread = fog_layer_for(wol, true, None, Some("thick")).expect("the layer");
        assert_eq!(
            unread.density, layer.density,
            "an unreadable lever is the default"
        );
    }

    /// **The layer's law at the ADR's numbers**: 5 m under the top, a level
    /// sight line 200 m long is about 95% fogged and one 20 m long about a
    /// quarter; 15 m under, 70 m is about 95%; a hill 5 m over the top is
    /// clear from over it, and a point under the top seen from over it is
    /// fogged only by the stretch below the top. The sky straight up from
    /// 5 m under is nearly clear, near the horizon nearly fogged.
    #[test]
    fn the_layers_law_at_the_adrs_numbers() {
        // The ADR's numbers are the even layer at 0.003.
        let layer =
            fog_layer_for(Some([-0.005, 0.1, 0.0]), true, None, Some("0.003")).expect("layer");
        assert_eq!(layer.variation, 0.0, "fog_layer_for makes an even layer");
        let under = |metres: f32| FOG_LAYER_TOP - metres * 100.0;
        let at = |eye: f32| FogLayer { eye, ..layer };
        let level = |eye: f32, metres: f32| at(eye).share([metres * 100.0, 0.0, 0.0]);
        assert!((level(under(5.0), 200.0) - 0.95).abs() < 0.01);
        assert!((level(under(5.0), 20.0) - 0.26).abs() < 0.01);
        assert!((level(under(15.0), 70.0) - 0.957).abs() < 0.01);
        // Over the top: nothing on a level line, nothing up to a hill.
        let over = FOG_LAYER_TOP + 500.0;
        assert_eq!(at(over).share([30_000.0, 0.0, 0.0]), 0.0);
        assert_eq!(at(over).share([30_000.0, 2_000.0, 0.0]), 0.0);
        // From 5 m over the top, a basin floor 20 m under it, 60 m ahead
        // and 25 m down: the line 65 m long, its last four fifths below the
        // top at a mean of 10 m, 0.003 x 52 x 10 = 1.56, about 79%.
        let down = at(over).share([6_000.0, -2_500.0, 0.0]);
        assert!((down - 0.79).abs() < 0.01, "{down}");
        // The same from inside the basin, both ends under: more.
        assert!(at(under(1.0)).share([6_000.0, -1_900.0, 0.0]) > down);
        // The sky: straight up from 5 m under, 0.003 x 25 / 2 = 3.7%; at
        // 3 degrees, about 51%; level or down, all of it; from over, none
        // upward.
        let eye = at(under(5.0));
        assert!((eye.sky_share([0.0, 1.0, 0.0]) - 0.037).abs() < 0.002);
        let low = eye.sky_share([3f32.to_radians().cos(), 3f32.to_radians().sin(), 0.0]);
        assert!((low - 0.51).abs() < 0.02, "{low}");
        assert_eq!(eye.sky_share([1.0, 0.0, 0.0]), 1.0);
        assert_eq!(at(over).sky_share([1.0, 0.2, 0.0]), 0.0);
        assert_eq!(at(over).sky_share([1.0, 0.0, 0.0]), 0.0);
        assert_eq!(
            FogLayer::terms(Some(eye))[..4],
            [500.0, layer.density, 1.0, 0.0]
        );
        assert_eq!(FogLayer::terms(None), [0.0; 20]);
        assert!((FogLayer::combined(0.5, 0.5) - 0.75).abs() < 1e-6);
    }

    /// **The mist's look from its levers** (round twenty-four): a pale
    /// colour lit by the scene, a field varying the layer fully, drifting
    /// 1.5 m/s along the wind in banks of 40 m, rising to 5 m under the
    /// top, by default; `fog` the fog's colour unlit; variation 0 the even
    /// layer; an unreadable lever its default; `MERCS_FOG_LAYER_LOOK=first`
    /// the first build's look, each lever still winning.
    #[test]
    fn the_mists_look_from_its_levers() {
        let levers = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        let look = LayerLook::from_levers(levers(&[]));
        assert_eq!(look.variation, 1.0);
        assert_eq!(look.drift, 1.5);
        assert_eq!(look.albedo, Some(FOG_LAYER_ALBEDO));
        assert_eq!(look.bank, 40.0);
        assert_eq!(look.deepest, Some(5.0));
        assert!(!look.first);
        let set = LayerLook::from_levers(levers(&[
            ("MERCS_FOG_LAYER_VARIATION", "0.4"),
            ("MERCS_FOG_LAYER_DRIFT", "3"),
            ("MERCS_FOG_LAYER_COLOUR", "255, 240, 200"),
            ("MERCS_FOG_LAYER_BANK", "25"),
            ("MERCS_FOG_LAYER_DEEPEST", "10"),
        ]));
        assert_eq!(set.variation, 0.4);
        assert_eq!(set.drift, 3.0);
        assert_eq!(set.albedo, Some([1.0, 240.0 / 255.0, 200.0 / 255.0]));
        assert_eq!(set.bank, 25.0);
        assert_eq!(set.deepest, Some(10.0));
        let fog = LayerLook::from_levers(levers(&[("MERCS_FOG_LAYER_COLOUR", " FOG ")]));
        assert_eq!(fog.albedo, None);
        let none = LayerLook::from_levers(levers(&[("MERCS_FOG_LAYER_DEEPEST", "None")]));
        assert_eq!(none.deepest, None);
        let unread = LayerLook::from_levers(levers(&[
            ("MERCS_FOG_LAYER_VARIATION", "lots"),
            ("MERCS_FOG_LAYER_DRIFT", "-1"),
            ("MERCS_FOG_LAYER_COLOUR", "1,2"),
            ("MERCS_FOG_LAYER_BANK", "0.5"),
            ("MERCS_FOG_LAYER_DEEPEST", "0"),
        ]));
        assert_eq!(unread, look);
        let most = LayerLook::from_levers(levers(&[("MERCS_FOG_LAYER_VARIATION", "7")]));
        assert_eq!(most.variation, 1.0);
        // The first build's look, and a lever over it.
        let first = LayerLook::from_levers(levers(&[("MERCS_FOG_LAYER_LOOK", "first")]));
        assert_eq!(
            (
                first.variation,
                first.drift,
                first.albedo,
                first.deepest,
                first.first
            ),
            (0.0, 0.0, None, None, true)
        );
        let first_varied = LayerLook::from_levers(levers(&[
            ("MERCS_FOG_LAYER_LOOK", "First"),
            ("MERCS_FOG_LAYER_VARIATION", "0.5"),
        ]));
        assert_eq!(first_varied.variation, 0.5);
        // Applied: the field in world units, drifting along the wind.
        let layer = fog_layer_for(Some([-0.005, 0.1, 0.0]), true, None, None).expect("layer");
        assert!((layer.density - FOG_LAYER_DENSITY / 10_000.0).abs() < 1e-12);
        let applied = look.applied(layer, [0.6, 0.8]);
        assert_eq!(applied.bank, 4_000.0);
        assert_eq!(applied.billow, 300.0);
        assert_eq!(applied.deepest, 500.0);
        assert_eq!(
            first.applied(layer, [0.6, 0.8]).deepest,
            mercs_render::fog_layer::NO_DEEPEST
        );
        assert!((applied.drift[0] - 90.0).abs() < 1e-4 && (applied.drift[1] - 120.0).abs() < 1e-4);
        assert_eq!(applied.density, layer.density);
        // Lit per frame; the fog's colour unlit under `fog`.
        let mut reach = DrawReach::from_world(
            &MissionWorld::default(),
            None,
            None,
            DrawDistance::Original,
            FogMode::World,
        );
        reach.layer = Some(applied);
        reach.layer_albedo = None;
        reach.fog = Some((125_000.0, [126, 136, 78]));
        reach.layer_frame(2.0, None);
        let l = reach.layer.expect("layer");
        assert_eq!(l.colour, [126.0 / 255.0, 136.0 / 255.0, 78.0 / 255.0]);
        assert_eq!((l.glow, l.seconds), (0.0, 2.0));
        reach.layer_albedo = Some(FOG_LAYER_ALBEDO);
        reach.layer_frame(3.0, None);
        let l = reach.layer.expect("layer");
        assert!(l.colour.iter().all(|c| *c > 0.6), "{:?}", l.colour);
        // A view takes its eye's place for the field.
        let seen = reach
            .fog_seen_from(Vec3::new(1_000.0, 50.0, -2_000.0))
            .and_then(|f| f.layer)
            .expect("the layer");
        assert_eq!((seen.place, seen.eye), ([1_000.0, -2_000.0], 50.0));
    }
}
