//! **The city's roofs and their raised tiers** (layer 3 of the city maps'
//! uplift, `docs/PLAN_CITY_UPLIFT.md`; Enhanced, ADR 0108): where a roof is
//! flat, and the blocks raised on it, which both the dressing (that draws
//! them and dresses their tops) and the simulation (that stands a Mech on
//! them, stops it and a shot at their walls) read. So this lives here, in a
//! crate both may depend on, and is exact across machines: integer hashing
//! for every draw, no transcendental function.
//!
//! **A roof** is found from what is drawn, not from a collision box: the
//! world's triangles rasterised from above on a grid of [`CELL`], each cell
//! keeping the highest surface over it. A cell is roof when that surface
//! faces up (within 5 degrees, [`FLAT_COS`]) and stands at least
//! [`LEAST_HEIGHT`] up. Roof cells of one height (within [`STEP`]), joined
//! edge to edge, are one [`Roof`].
//!
//! **The tiers** (the owner, 2026-10-28: "adding a few raised blocks on the
//! roof tops and then placing these objects upon those tiers as well";
//! solid like a building, Enhanced only, his picks): plant plinths, machine
//! rooms and setback storeys ([`TierKind`]), a few on each roof by its
//! area, square to the world's axes, [`TIER_CLEAR`] in from its edge and
//! from each other. Placing one raises the map's cells under it to its top,
//! a new [`Roof`]; a setback or the widest plinth may carry a machine room
//! in turn (a stepped pair). A roof the caller names bare takes none: one a
//! craft comes down on (bet4's rescue helicopter), or one the simulation
//! does not hold a Mech up on where it is drawn. World units
//! are centimetres. Deterministic from the scene's name, each roof's place
//! and [`TIER_VERSION`].

use crate::hash::{GOLDEN_GAMMA, fnv1a64, mix64};

/// **The tiers' layout in force**, bumped when a rule here moves any tier;
/// every earlier one stays buildable ([`tier_scale`]), so a recorded
/// flight replays with the tiers it was flown with. 1, the first
/// (2026-10-29); 2, every tier twice the size (the owner on his flight of
/// the first: "about twice the size"); 3, bet3 and bet5 take tiers too
/// (`mercs_app::roof_tiers::scenes`, ADR 0173), every roof's the same as
/// 2's ([`draws_of`]), so bet1, bet2 and bet4 keep theirs; 4, the desert
/// city mcc4 and mcc7 take tiers too (ADR 0180), every roof's again 2's,
/// and only a roof over the city's blocks takes any ([`blocks_only`]).
pub const TIER_VERSION: u64 = 4;

/// A layout's size over the first's: 1 for version 1, 2 for versions 2 to
/// 4; `None` for a version this build does not know.
#[must_use]
pub fn tier_scale(version: u64) -> Option<f64> {
    match version {
        1 => Some(1.0),
        2..=4 => Some(2.0),
        _ => None,
    }
}

/// **The layout whose draws a version's tiers take**: its own, but 3 and 4
/// take 2's, for they move no tier of 2's (they add scenes, which the
/// scene list's version says, not the draws).
#[must_use]
pub fn draws_of(version: u64) -> u64 {
    match version {
        3 | 4 => 2,
        v => v,
    }
}

/// **Whether layout `version` keeps its tiers and the roofs' clutter to the
/// city's blocks** ([`off_the_blocks`]): from 4 (ADR 0180). The tall
/// scenery's region a roof is searched in holds more than the city: mcc4's
/// base, in a hole of the slab two blocks by two, and the 62 m structure
/// west of it, which took 11 tiers at layout 4 before this rule (the
/// census, `city_census`).
#[must_use]
pub fn blocks_only(version: u64) -> bool {
    version >= 4
}

/// Every this many cells of a roof is tested against the slab: 5 m.
const BLOCK_STRIDE: usize = 10;

/// **The roofs of `map` off the city's blocks**: those with fewer than half
/// their cells (every [`BLOCK_STRIDE`]th, in order) over a face of `faces`,
/// the city's slab (`STREET00`, `STREET01` and `SIDEWAL0`, which lies
/// under every block's buildings too). A roof in a hole the slab leaves (a
/// base's) or beside it is off; a city building whose edge overhangs a
/// street is on, for the street is slab too. None for no slab.
#[must_use]
pub fn off_the_blocks(map: &RoofMap, faces: &[crate::streets::StreetFace]) -> Vec<usize> {
    if faces.is_empty() {
        return Vec::new();
    }
    let boxes: Vec<([f64; 2], [f64; 2])> = faces
        .iter()
        .map(|face| {
            face.corners.iter().fold(
                ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
                |(lo, hi), p| {
                    (
                        [lo[0].min(p[0]), lo[1].min(p[1])],
                        [hi[0].max(p[0]), hi[1].max(p[1])],
                    )
                },
            )
        })
        .collect();
    let mut out = Vec::new();
    for (index, roof) in map.roofs.iter().enumerate() {
        // The faces whose box meets the roof's, and a cell round it.
        let near: Vec<usize> = (0..faces.len())
            .filter(|&f| {
                let (lo, hi) = boxes[f];
                lo[0] <= roof.max[0] + CELL
                    && hi[0] >= roof.min[0] - CELL
                    && lo[1] <= roof.max[1] + CELL
                    && hi[1] >= roof.min[1] - CELL
            })
            .collect();
        let (mut on, mut sampled) = (0usize, 0usize);
        for &cell in roof.cells.iter().step_by(BLOCK_STRIDE) {
            let p = map.centre(cell);
            sampled += 1;
            on += usize::from(near.iter().any(|&f| inside(p, &faces[f].corners)));
        }
        if on * 2 < sampled {
            out.push(index);
        }
    }
    out
}

/// Whether `p` lies inside the polygon `corners` (either winding).
fn inside(p: [f64; 2], corners: &[[f64; 2]]) -> bool {
    if corners.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = corners.len() - 1;
    for i in 0..corners.len() {
        let (a, b) = (corners[i], corners[j]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// The grid a roof is found on: 50 cm.
pub const CELL: f64 = 50.0;
/// Nothing lower than 3 m is a roof.
pub const LEAST_HEIGHT: f64 = 300.0;
/// A surface within 5 degrees of level is flat: the cosine of 5 degrees,
/// written out so no machine's `cos` decides a roof.
pub const FLAT_COS: f64 = 0.996_194_698_091_745_5;
/// Neighbouring cells within 10 cm of each other are one roof.
pub const STEP: f64 = 10.0;
/// A roof under 12 m² takes nothing.
pub const LEAST_AREA: f64 = 12.0e4;
/// A tier stands 3 m in from its roof's edge and from any other tier.
pub const TIER_CLEAR: f64 = 300.0;
/// No roof prop within 15 m of a landing pad.
pub const PAD_CLEAR: f64 = 1_500.0;
/// No roof here.
pub const NO_ROOF: u32 = u32::MAX;

/// One flat roof: its height, the box round its cells and the cells
/// themselves (indices into its [`RoofMap`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Roof {
    pub height: f64,
    pub min: [f64; 2],
    pub max: [f64; 2],
    pub cells: Vec<usize>,
}

impl Roof {
    /// Its flat area in square centimetres.
    #[must_use]
    pub fn area(&self) -> f64 {
        self.cells.len() as f64 * CELL * CELL
    }
}

/// The highest drawn surface over each cell of a box, and the roofs found
/// in it. Cell `(column, row)` covers `origin + [column, row] * CELL` to one
/// cell further, its row along `+z`.
#[derive(Debug, Clone, PartialEq)]
pub struct RoofMap {
    pub origin: [f64; 2],
    pub columns: usize,
    pub rows: usize,
    /// The highest surface over each cell; `f64::NEG_INFINITY` for none.
    pub top: Vec<f64>,
    /// The roof each cell is part of, an index into `roofs`; [`NO_ROOF`] for
    /// none.
    pub roof: Vec<u32>,
    pub roofs: Vec<Roof>,
}

impl RoofMap {
    /// Find the roofs between `low` and `high` (`[x, z]`) among `triangles`
    /// (world `[x, y, z]` corners, y up).
    #[must_use]
    pub fn find(triangles: &[[[f64; 3]; 3]], low: [f64; 2], high: [f64; 2]) -> Self {
        let columns = (((high[0] - low[0]) / CELL).ceil().max(1.0)) as usize;
        let rows = (((high[1] - low[1]) / CELL).ceil().max(1.0)) as usize;
        let mut top = vec![f64::NEG_INFINITY; columns * rows];
        let mut flat = vec![false; columns * rows];
        for t in triangles {
            if t.iter().all(|p| p[1] < LEAST_HEIGHT) {
                continue;
            }
            let u = [t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]];
            let v = [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]];
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            // Seen edge-on from above: a wall, which covers no cell.
            if length == 0.0 || n[1].abs() < 1e-6 * length {
                continue;
            }
            let is_flat = n[1].abs() / length >= FLAT_COS;
            let x_low = t.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
            let x_high = t.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
            let z_low = t.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
            let z_high = t.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max);
            let first = |value: f64, origin: f64, count: usize| {
                (((value - origin) / CELL - 0.5).ceil().max(0.0) as usize).min(count)
            };
            let last = |value: f64, origin: f64, count: usize| {
                let k = ((value - origin) / CELL - 0.5).floor();
                if k < 0.0 {
                    None
                } else {
                    Some((k as usize).min(count - 1))
                }
            };
            let (Some(c_last), Some(r_last)) =
                (last(x_high, low[0], columns), last(z_high, low[1], rows))
            else {
                continue;
            };
            let side = |a: [f64; 3], b: [f64; 3], p: [f64; 2]| {
                (b[0] - a[0]) * (p[1] - a[2]) - (b[2] - a[2]) * (p[0] - a[0])
            };
            for row in first(z_low, low[1], rows)..=r_last {
                for column in first(x_low, low[0], columns)..=c_last {
                    let p = [
                        low[0] + (column as f64 + 0.5) * CELL,
                        low[1] + (row as f64 + 0.5) * CELL,
                    ];
                    let s = [
                        side(t[0], t[1], p),
                        side(t[1], t[2], p),
                        side(t[2], t[0], p),
                    ];
                    if !(s.iter().all(|&k| k >= 0.0) || s.iter().all(|&k| k <= 0.0)) {
                        continue;
                    }
                    let y = t[0][1] - (n[0] * (p[0] - t[0][0]) + n[2] * (p[1] - t[0][2])) / n[1];
                    let i = row * columns + column;
                    if y > top[i] + 1.0 {
                        top[i] = y;
                        flat[i] = is_flat;
                    } else if y >= top[i] - 1.0 && is_flat {
                        top[i] = top[i].max(y);
                        flat[i] = true;
                    }
                }
            }
        }

        // Join the roof cells into roofs.
        let mut roof = vec![NO_ROOF; columns * rows];
        let mut roofs = Vec::new();
        let is_roof = |i: usize| flat[i] && top[i] >= LEAST_HEIGHT;
        let mut stack = Vec::new();
        for start in 0..columns * rows {
            if roof[start] != NO_ROOF || !is_roof(start) {
                continue;
            }
            let id = roofs.len() as u32;
            let height = top[start];
            let mut cells = Vec::new();
            roof[start] = id;
            stack.push(start);
            while let Some(i) = stack.pop() {
                cells.push(i);
                let (column, row) = (i % columns, i / columns);
                let mut visit = |j: usize| {
                    if roof[j] == NO_ROOF && is_roof(j) && (top[j] - height).abs() <= STEP {
                        roof[j] = id;
                        stack.push(j);
                    }
                };
                if column > 0 {
                    visit(i - 1);
                }
                if column + 1 < columns {
                    visit(i + 1);
                }
                if row > 0 {
                    visit(i - columns);
                }
                if row + 1 < rows {
                    visit(i + columns);
                }
            }
            cells.sort_unstable();
            let mut min = [f64::INFINITY; 2];
            let mut max = [f64::NEG_INFINITY; 2];
            for &i in &cells {
                let (column, row) = (i % columns, i / columns);
                let corner = [low[0] + column as f64 * CELL, low[1] + row as f64 * CELL];
                min = [min[0].min(corner[0]), min[1].min(corner[1])];
                max = [max[0].max(corner[0] + CELL), max[1].max(corner[1] + CELL)];
            }
            roofs.push(Roof {
                height,
                min,
                max,
                cells,
            });
        }
        Self {
            origin: low,
            columns,
            rows,
            top,
            roof,
            roofs,
        }
    }

    /// The cell over world `[x, z]`, if inside.
    #[must_use]
    pub fn cell_of(&self, p: [f64; 2]) -> Option<usize> {
        let c = ((p[0] - self.origin[0]) / CELL).floor();
        let r = ((p[1] - self.origin[1]) / CELL).floor();
        (c >= 0.0 && r >= 0.0 && (c as usize) < self.columns && (r as usize) < self.rows)
            .then(|| r as usize * self.columns + c as usize)
    }

    /// The centre of cell `i`.
    #[must_use]
    pub fn centre(&self, i: usize) -> [f64; 2] {
        [
            self.origin[0] + ((i % self.columns) as f64 + 0.5) * CELL,
            self.origin[1] + ((i / self.columns) as f64 + 0.5) * CELL,
        ]
    }

    /// The cells whose centres fall in the box `[low, high]`; `None` for one
    /// off the map.
    pub fn cells_in(&self, low: [f64; 2], high: [f64; 2]) -> impl Iterator<Item = Option<usize>> {
        let span = |a: f64, b: f64, origin: f64| {
            (
                ((a - origin) / CELL - 0.5).ceil() as i64,
                ((b - origin) / CELL - 0.5).floor() as i64,
            )
        };
        let (c0, c1) = span(low[0], high[0], self.origin[0]);
        let (r0, r1) = span(low[1], high[1], self.origin[1]);
        let (columns, rows) = (self.columns as i64, self.rows as i64);
        (r0..=r1).flat_map(move |row| {
            (c0..=c1).map(move |column| {
                (column >= 0 && column < columns && row >= 0 && row < rows)
                    .then(|| (row * columns + column) as usize)
            })
        })
    }

    /// The roof holding world `[x, z]`, if any.
    #[must_use]
    pub fn roof_at(&self, p: [f64; 2]) -> Option<usize> {
        self.cell_of(p)
            .map(|i| self.roof[i])
            .filter(|&r| r != NO_ROOF)
            .map(|r| r as usize)
    }
}

/// **A raised tier**: plant plinths (1.2 m, the widest 1.5), machine rooms
/// (3.5 m, the largest 4) and setback storeys (6 and 7 m).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TierKind {
    PlinthSmall,
    PlinthLarge,
    PlinthWide,
    RoomSmall,
    RoomMedium,
    RoomLarge,
    SetbackSmall,
    SetbackLarge,
}

impl TierKind {
    pub const ALL: [TierKind; 8] = [
        TierKind::PlinthSmall,
        TierKind::PlinthLarge,
        TierKind::PlinthWide,
        TierKind::RoomSmall,
        TierKind::RoomMedium,
        TierKind::RoomLarge,
        TierKind::SetbackSmall,
        TierKind::SetbackLarge,
    ];
    const PLINTHS: [TierKind; 3] = [
        TierKind::PlinthSmall,
        TierKind::PlinthLarge,
        TierKind::PlinthWide,
    ];
    const ROOMS: [TierKind; 3] = [
        TierKind::RoomSmall,
        TierKind::RoomMedium,
        TierKind::RoomLarge,
    ];

    /// Its model's name in the tier package.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            TierKind::PlinthSmall => "plinth-6x4",
            TierKind::PlinthLarge => "plinth-10x6",
            TierKind::PlinthWide => "plinth-14x9",
            TierKind::RoomSmall => "room-5x4",
            TierKind::RoomMedium => "room-7x5",
            TierKind::RoomLarge => "room-10x6",
            TierKind::SetbackSmall => "setback-16x12",
            TierKind::SetbackLarge => "setback-24x16",
        }
    }

    /// Its footprint, `[depth along its front, width across]`, centimetres.
    #[must_use]
    pub fn size(self) -> [f64; 2] {
        match self {
            TierKind::PlinthSmall => [400.0, 600.0],
            TierKind::PlinthLarge => [600.0, 1_000.0],
            TierKind::PlinthWide => [900.0, 1_400.0],
            TierKind::RoomSmall => [400.0, 500.0],
            TierKind::RoomMedium => [500.0, 700.0],
            TierKind::RoomLarge => [600.0, 1_000.0],
            TierKind::SetbackSmall => [1_200.0, 1_600.0],
            TierKind::SetbackLarge => [1_600.0, 2_400.0],
        }
    }

    /// Its height: its flat top that far over its roof, centimetres.
    #[must_use]
    pub fn height(self) -> f64 {
        match self {
            TierKind::PlinthSmall | TierKind::PlinthLarge => 120.0,
            TierKind::PlinthWide => 150.0,
            TierKind::RoomSmall | TierKind::RoomMedium => 350.0,
            TierKind::RoomLarge => 400.0,
            TierKind::SetbackSmall => 600.0,
            TierKind::SetbackLarge => 700.0,
        }
    }
}

/// Half a footprint `[depth, width]` along the world's `x` and `z` for a
/// prop facing `facing` (an axis).
#[must_use]
pub fn half(size: [f64; 2], facing: [f64; 2]) -> [f64; 2] {
    let [depth, width] = size;
    if facing[0].abs() > 0.5 {
        [depth * 0.5, width * 0.5]
    } else {
        [width * 0.5, depth * 0.5]
    }
}

/// The four axes a prop faces along.
pub const AXES: [[f64; 2]; 4] = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]];

/// **One tier**: its centre, the height of the roof it stands on, its
/// facing (its front), its kind, a draw for its variant, the roof it stands
/// on and the roof its top is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tier {
    pub at: [f64; 2],
    pub y: f64,
    pub facing: [f64; 2],
    pub kind: TierKind,
    pub variant: u32,
    pub roof: usize,
    pub top: usize,
    /// Its size over its kind's first ([`tier_scale`]): its footprint and
    /// height, and its model drawn, this many times.
    pub scale: f64,
}

impl Tier {
    /// Half its footprint along the world's `x` and `z`.
    #[must_use]
    pub fn half(&self) -> [f64; 2] {
        half(self.kind.size().map(|v| v * self.scale), self.facing)
    }

    /// Its box: `[x, z]` low and high corners, and its base and top heights.
    #[must_use]
    pub fn bounds(&self) -> ([f64; 2], [f64; 2], f64, f64) {
        let h = self.half();
        (
            [self.at[0] - h[0], self.at[1] - h[1]],
            [self.at[0] + h[0], self.at[1] + h[1]],
            self.y,
            self.y + self.kind.height() * self.scale,
        )
    }
}

/// A SplitMix64 stream for the tiers' draws: integers throughout.
struct Stream(u64);

impl Stream {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(GOLDEN_GAMMA);
        mix64(self.0)
    }

    /// Uniform in `[0, 1)`, exact.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform in `0..n`; `n` must not be zero.
    fn below(&mut self, n: u32) -> u32 {
        (((self.next() >> 32) * u64::from(n)) >> 32) as u32
    }
}

/// **Every roof's tiers**, raised into `map`: a found roof takes them by
/// its area, a setback's or the widest plinth's top may take a machine
/// room, and a roof of `bare` (indices into `map.roofs`) takes none. The
/// roofs the tiers' tops make are appended to `map.roofs`. At layout
/// `version` ([`TIER_VERSION`] for a flight now); none for a version this
/// build does not know.
#[must_use]
pub fn place_tiers(scene: &str, map: &mut RoofMap, bare: &[usize], version: u64) -> Vec<Tier> {
    let Some(scale) = tier_scale(version) else {
        return Vec::new();
    };
    let scene = scene.to_ascii_lowercase();
    let mut carried: Vec<Option<TierKind>> = vec![None; map.roofs.len()];
    let mut out = Vec::new();
    let mut index = 0;
    while index < map.roofs.len() {
        let roof = &map.roofs[index];
        if roof.area() < LEAST_AREA || bare.contains(&index) {
            index += 1;
            continue;
        }
        // Seeded by the roof's place, so a roof found or lost elsewhere
        // moves nothing here.
        let mut s = mix64(fnv1a64(scene.as_bytes()) ^ mix64(draws_of(version)));
        for n in [roof.min[0], roof.min[1], roof.height] {
            s = mix64(s ^ mix64(n.round() as i64 as u64));
        }
        let mut stream = Stream(s);
        // Each raised tier's top is the next roof, in turn.
        let first = map.roofs.len();
        let raised = raise_tiers(map, index, carried[index], scale, &mut stream);
        for (k, (kind, at, facing)) in raised.into_iter().enumerate() {
            carried.push(Some(kind));
            out.push(Tier {
                at,
                y: map.roofs[index].height,
                facing,
                kind,
                variant: stream.below(1 << 16),
                roof: index,
                top: first + k,
                scale,
            });
        }
        index += 1;
    }
    out
}

/// The tiers roof `index` takes, raised into `map`: each its kind, its
/// centre and its facing.
fn raise_tiers(
    map: &mut RoofMap,
    index: usize,
    carrier: Option<TierKind>,
    scale: f64,
    s: &mut Stream,
) -> Vec<(TierKind, [f64; 2], [f64; 2])> {
    let area = map.roofs[index].area() / 1.0e4;
    let mut wanted: Vec<TierKind> = Vec::new();
    match carrier {
        None => {
            let count = if area < 150.0 {
                0
            } else if area < 600.0 {
                u32::from(s.unit() < 0.5)
            } else if area < 2_000.0 {
                1 + s.below(2)
            } else {
                2 + s.below(3)
            };
            if area >= 3_000.0 && s.unit() < 0.5 {
                wanted.push(if area >= 5_000.0 {
                    TierKind::SetbackLarge
                } else {
                    TierKind::SetbackSmall
                });
            }
            while (wanted.len() as u32) < count {
                wanted.push(if s.unit() < 0.45 {
                    TierKind::PLINTHS[s.below(3) as usize]
                } else {
                    TierKind::ROOMS[s.below(3) as usize]
                });
            }
        }
        Some(TierKind::SetbackSmall | TierKind::SetbackLarge) if s.unit() < 0.6 => {
            wanted.push(TierKind::ROOMS[s.below(3) as usize]);
        }
        Some(TierKind::PlinthWide) if s.unit() < 0.7 => {
            wanted.push(TierKind::ROOMS[s.below(2) as usize]);
        }
        Some(_) => {}
    }
    let mut out = Vec::new();
    for kind in wanted {
        for _ in 0..40 {
            let cells = &map.roofs[index].cells;
            if cells.is_empty() {
                break;
            }
            let at = map.centre(cells[s.below(cells.len() as u32) as usize]);
            let facing = AXES[s.below(4) as usize];
            let h = half(kind.size().map(|v| v * scale), facing);
            // Its footprint and a margin round it all this roof's.
            let clear = map
                .cells_in(
                    [at[0] - h[0] - TIER_CLEAR, at[1] - h[1] - TIER_CLEAR],
                    [at[0] + h[0] + TIER_CLEAR, at[1] + h[1] + TIER_CLEAR],
                )
                .all(|i| i.is_some_and(|i| map.roof[i] as usize == index));
            if !clear {
                continue;
            }
            raise(map, index, kind.height() * scale, at, h);
            out.push((kind, at, facing));
            break;
        }
    }
    out
}

/// Raise the cells under a tier `rise` tall at `at` (half its footprint
/// `h`) from roof `index` to the tier's top, a new roof.
fn raise(map: &mut RoofMap, index: usize, rise: f64, at: [f64; 2], h: [f64; 2]) {
    let height = map.roofs[index].height + rise;
    let id = map.roofs.len() as u32;
    let mut cells: Vec<usize> = map
        .cells_in([at[0] - h[0], at[1] - h[1]], [at[0] + h[0], at[1] + h[1]])
        .flatten()
        .collect();
    cells.sort_unstable();
    for &i in &cells {
        map.roof[i] = id;
        map.top[i] = height;
    }
    map.roofs[index]
        .cells
        .retain(|i| map.roof[*i] as usize == index);
    map.roofs.push(Roof {
        height,
        min: [at[0] - h[0], at[1] - h[1]],
        max: [at[0] + h[0], at[1] + h[1]],
        cells,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box building: its roof at `height` over `[low, high]`, and its four
    /// walls.
    fn building(low: [f64; 2], high: [f64; 2], height: f64) -> Vec<[[f64; 3]; 3]> {
        let p = |x: f64, y: f64, z: f64| [x, y, z];
        let (a, b, c, d) = (
            p(low[0], height, low[1]),
            p(high[0], height, low[1]),
            p(high[0], height, high[1]),
            p(low[0], height, high[1]),
        );
        let ground = |q: [f64; 3]| [q[0], 0.0, q[2]];
        let mut out = vec![[a, b, c], [a, c, d]];
        for (s, e) in [(a, b), (b, c), (c, d), (d, a)] {
            out.push([ground(s), ground(e), e]);
            out.push([ground(s), e, s]);
        }
        out
    }

    #[test]
    fn the_flat_cosine_is_five_degrees() {
        assert!((FLAT_COS - 5.0_f64.to_radians().cos()).abs() < 1e-15);
    }

    #[test]
    fn a_box_buildings_roof_is_one_roof_of_its_area() {
        let tris = building([1_000.0, 2_000.0], [3_000.0, 5_000.0], 1_200.0);
        let map = RoofMap::find(&tris, [0.0, 0.0], [6_000.0, 6_000.0]);
        assert_eq!(map.roofs.len(), 1);
        let roof = &map.roofs[0];
        assert!((roof.height - 1_200.0).abs() < 1e-6);
        assert!(
            (roof.area() - 20.0 * 30.0 * 1.0e4).abs() < 1.0,
            "{}",
            roof.area()
        );
        assert_eq!(roof.min, [1_000.0, 2_000.0]);
        assert_eq!(roof.max, [3_000.0, 5_000.0]);
    }

    #[test]
    fn a_pitched_roof_and_a_low_one_are_no_roofs() {
        let low = building([0.0, 0.0], [1_000.0, 1_000.0], 250.0);
        let pitched = vec![
            [
                [2_000.0, 800.0, 0.0],
                [3_000.0, 800.0, 0.0],
                [2_500.0, 1_300.0, 500.0],
            ],
            [
                [2_000.0, 800.0, 1_000.0],
                [2_500.0, 1_300.0, 500.0],
                [3_000.0, 800.0, 1_000.0],
            ],
        ];
        let tris: Vec<_> = low.into_iter().chain(pitched).collect();
        let map = RoofMap::find(&tris, [0.0, 0.0], [4_000.0, 2_000.0]);
        assert!(map.roofs.is_empty(), "{:?}", map.roofs.len());
    }

    fn twelve_big_roofs() -> RoofMap {
        let mut tris = Vec::new();
        for k in 0..12 {
            let x = f64::from(k) * 8_000.0;
            tris.extend(building([x, 0.0], [x + 6_000.0, 6_000.0], 3_000.0));
        }
        RoofMap::find(&tris, [0.0, 0.0], [96_000.0, 6_000.0])
    }

    #[test]
    fn a_tier_raises_its_cells_into_a_roof_at_its_top() {
        let mut map = twelve_big_roofs();
        let found = map.roofs.len();
        let tiers = place_tiers("tiers", &mut map, &[], TIER_VERSION);
        assert!(tiers.len() >= 12, "{}", tiers.len());
        assert_eq!(map.roofs.len(), found + tiers.len());
        assert_eq!(
            tiers,
            place_tiers("TIERS", &mut twelve_big_roofs(), &[], TIER_VERSION)
        );
        for t in &tiers {
            let (low, high, base, top) = t.bounds();
            let raised = &map.roofs[t.top];
            assert_eq!((raised.min, raised.max), (low, high), "{t:?}");
            assert!((raised.height - top).abs() < 1e-9, "{t:?}");
            assert!((base - map.roofs[t.roof].height).abs() < 1e-9, "{t:?}");
            // Clear of its roof's edge.
            let roof = &map.roofs[t.roof];
            if t.roof < found {
                assert!(low[0] >= roof.min[0] + TIER_CLEAR - CELL, "{t:?}");
                assert!(high[1] <= roof.max[1] - TIER_CLEAR + CELL, "{t:?}");
            }
        }
        // Tiers on one roof stand apart.
        for (k, a) in tiers.iter().enumerate() {
            for b in tiers[k + 1..].iter().filter(|b| b.roof == a.roof) {
                let (ha, hb) = (a.half(), b.half());
                let apart = (a.at[0] - b.at[0]).abs() >= ha[0] + hb[0] + TIER_CLEAR - CELL
                    || (a.at[1] - b.at[1]).abs() >= ha[1] + hb[1] + TIER_CLEAR - CELL;
                assert!(apart, "{a:?} {b:?}");
            }
        }
        assert!(tiers.iter().any(|t| t.roof >= found), "no stepped pair");
    }

    #[test]
    fn the_second_layout_doubles_every_tier_and_the_first_still_builds() {
        let first = place_tiers("tiers", &mut twelve_big_roofs(), &[], 1);
        let second = place_tiers("tiers", &mut twelve_big_roofs(), &[], 2);
        assert!(!first.is_empty() && !second.is_empty());
        assert!(first.iter().all(|t| t.scale == 1.0));
        for t in &second {
            let (low, high, base, top) = t.bounds();
            assert_eq!(t.scale, 2.0);
            assert!((top - base - 2.0 * t.kind.height()).abs() < 1e-9, "{t:?}");
            let size = t.kind.size();
            let (dx, dz) = (high[0] - low[0], high[1] - low[1]);
            assert!(
                (dx.max(dz) - 2.0 * size[0].max(size[1])).abs() < 1e-9,
                "{t:?}"
            );
        }
        assert!(place_tiers("tiers", &mut twelve_big_roofs(), &[], 5).is_empty());
    }

    /// **The third and fourth layouts move no tier of the second's** (ADR
    /// 0173, 0180): they only add scenes, so a roof takes the same tiers at
    /// 3 and 4 as at 2.
    #[test]
    fn the_third_layout_raises_the_seconds_tiers() {
        let second = place_tiers("bet1scn1", &mut twelve_big_roofs(), &[], 2);
        let third = place_tiers("bet1scn1", &mut twelve_big_roofs(), &[], 3);
        let fourth = place_tiers("bet1scn1", &mut twelve_big_roofs(), &[], 4);
        assert!(!second.is_empty());
        assert_eq!(second, third);
        assert_eq!(second, fourth);
        assert_eq!(TIER_VERSION, 4);
    }

    /// **Layout 4 keeps to the city's blocks** (ADR 0180): a roof over the
    /// slab is on, whether its block's face or a street's lies under it; one
    /// in a hole the slab leaves is off, and one mostly over it is on. No
    /// slab, no roof off.
    #[test]
    fn layout_four_keeps_to_the_city_blocks() {
        use crate::streets::{StreetFace, StreetKind};
        let face = |kind, low: [f64; 2], high: [f64; 2]| StreetFace {
            kind,
            corners: vec![low, [high[0], low[1]], high, [low[0], high[1]]],
            uv: vec![[0.0; 2]; 4],
        };
        // A block's sidewalk 0..40 m by 0..40 m, a street 40..50 m east of
        // it, and nothing from 50 m on (the hole).
        let slab = [
            face(StreetKind::Sidewalk, [0.0, 0.0], [4_000.0, 4_000.0]),
            face(StreetKind::Road, [4_000.0, 0.0], [5_000.0, 4_000.0]),
        ];
        let mut tris = building([500.0, 500.0], [2_000.0, 2_000.0], 1_500.0);
        // Over the block and the street.
        tris.extend(building([3_000.0, 500.0], [4_800.0, 2_000.0], 1_800.0));
        // In the hole.
        tris.extend(building([6_000.0, 500.0], [8_000.0, 2_000.0], 2_100.0));
        // Three parts over the street, one in the hole.
        tris.extend(building([4_400.0, 2_500.0], [5_200.0, 3_500.0], 2_400.0));
        let map = RoofMap::find(&tris, [0.0, 0.0], [9_000.0, 4_000.0]);
        assert_eq!(map.roofs.len(), 4);
        let at = |x: f64, z: f64| map.roof_at([x, z]).expect("a roof");
        let off = off_the_blocks(&map, &slab);
        assert_eq!(off, vec![at(7_000.0, 1_000.0)]);
        assert!(off_the_blocks(&map, &[]).is_empty());
        assert!(!blocks_only(3));
        assert!(blocks_only(TIER_VERSION));
    }

    #[test]
    fn a_bare_roof_takes_no_tier() {
        let mut map = twelve_big_roofs();
        let tiers = place_tiers("tiers", &mut map, &[0], TIER_VERSION);
        assert!(!tiers.is_empty());
        assert!(
            tiers.iter().all(|t| t.roof != 0),
            "a tier on the padded roof"
        );
    }
}
