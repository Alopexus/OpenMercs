//! **The relief left out under the remade sheets** (L12e; the owner's Q18 of
//! stage 11, "Yes, certainly"). L12d counted the relief ground drawn under
//! the remade terrain sheets: 27% of the relief triangles the view keeps on
//! gra4, 59% on lut4, 11% on sig2 lie a metre or more under a sheet. Here a
//! view leaves out each relief tile that a sheet covers wholly and that no
//! ray from its eye can reach, **exactly**: the picture is the same to the
//! pixel.
//!
//! **What covers a tile** ([`Grid`]), computed once per map at load, per
//! sheet, on the relief's own 4 m lattice ([`CELL`]), from every triangle
//! the sheet can draw: its full level and, with W5b's sidecar, its two
//! coarser levels and the morph between them (a morphing triangle lies
//! within the box of its corners and their targets):
//! - **under it**: each lattice cell holds the lowest height any of those
//!   triangles reaches over its box ([`Grid::low`]), a lower bound of the
//!   sheet drawn there at any level and morph, and the highest;
//! - **inside it**: no open edge of the sheet (welded by position across its
//!   primitives, at any level, its morph swept) touches the cell, and the
//!   full level's triangles wind round the cell's sample point (a non-zero
//!   winding number in plan): with no border in the cell, the sheet then
//!   covers all of it, at every level, and a hole is never covered;
//! - **opaque**: no primitive over the cell is drawn keyed (an image that
//!   carries alpha: a keyed texel shows what lies behind it).
//!
//! A tile is **covered** when one sheet covers every one of its cells with
//! the relief drawn there at least [`UNDER`] below that sheet's lower bound:
//! each cell's own corners inside the tile, and along an edge the whole
//! edge's two rows (the device snaps an edge's vertices onto a coarser
//! neighbour's, `crate::hardware::terrain::cell_indices`, so a strip's
//! triangles take any of its heights). Decided once per tile, from its own
//! drawn heights, the first time a view keeps it.
//!
//! **Where a ray can get under a sheet: its open border.** Each border edge
//! is measured against the relief drawn under it at every level the relief
//! draws (exactly, at its ends and wherever it crosses a lattice line or a
//! cell's diagonal). An edge that lies on the relief or under it **seals**;
//! one that stands more than [`SEAL`] above it (lut4's valley rims stand
//! 200-355 m above the relief, which runs on under them) is **open**, and so
//! is one whose morph moves it.
//!
//! **What a view leaves out** ([`Sight`]): from the view's eye, a covered
//! tile when no open border of any sheet meets, in plan, the hull of the
//! eye and the tile's square (every ray from the eye to the tile runs over
//! it), unless the eye stands under a sheet (between a cell's lowest and
//! highest drawn height: then the view leaves nothing out). The open
//! borders are listed once a map on a 32 m grid ([`Openings`]), so a view
//! asks only the cells each covered tile's hull crosses, after its eye's
//! clearance from them (a tile wholly nearer the eye than any open border
//! is left out at once: its hull lies in the clear disc) (relief-cull,
//! round twenty-four: L12e's angular table of every open border's nearest
//! distance, built a view, cost the GTX 960 2.5 ms a frame under out1's
//! 139 remade sheets; `MERCS_RELIEF_UNDER_SHEETS=table` builds it again).
//! The table's directions take in every point of the hull and more, so the
//! hull leaves out every tile the table did, and a few more.
//!
//! **Why that is exact.** Follow a ray from the eye to a point of a left-out
//! tile, which lies a metre under a sheet inside that sheet's border. The
//! eye is above the sheets and the relief; the point is below a sheet. The
//! first place the ray goes below something is one of: the sheet's surface
//! (drawn, opaque, so the ray stops there); the drawn relief (it stops
//! there); or a sheet's border, passing under it. A sealed border lies on
//! or under the relief, so passing under it is passing under the relief,
//! which stopped the ray first; an open border meets no ray to the tile,
//! whose plan lies in the hull of the eye and the tile. The views draw a sheet whenever its
//! box is in the frustum (L10: past the far distance under Enhanced), and
//! the crossing lies in the frustum whenever the point does. So the tiles
//! are left out by the GPU world's views alone ([`crate::relief_ground`]'s
//! view cull, `device.holds_world()`), with the sheets drawn whole
//! (`crate::reach::DrawReach::whole_sheets`). The panes and the image
//! enhancement view, which draw the original's faces through the stage,
//! draw every tile as before; the shadow cascades take their own rule
//! below (L12g).
//!
//! **What a shadow cascade leaves out** (L12g, the owner's Q10 of stage 12:
//! "Yes, leave it out there too"; [`Shade`]). A cascade's map keeps, for
//! each texel, the depth nearest the light; a relief point changes it only
//! where nothing nearer the light covers the same texel. A cascade leaves
//! out a covered tile when:
//! - **no border of any sheet, sealed or open, nor any keyed primitive**
//!   lies towards the light within the tile's way across it (in plan, the
//!   strip the tile sweeps towards the light), low enough that a ray from
//!   the tile's lowest point to the light could pass under it (its highest
//!   point above the ray's height there);
//! - **every point of the tile, moved towards the light until it rises to
//!   the sheets' highest point, stays a metre inside the cascade's box**
//!   on the light's side;
//! - the light rises at least [`LEAST_RISE`] (a downward share of its
//!   travel; under it nothing is left out).
//!
//! **Why that is exact.** Follow a ray from a point of the tile towards the
//! light. It starts under the covering sheet, and the light is above every
//! sheet; with no border or keyed primitive to pass under before the ray
//! rises above the sheets, it must cross a sheet's drawn, opaque surface
//! first, at the same texel (the map is orthographic along the light) and
//! nearer the light, before it rises to the sheets' highest point: inside
//! the cascade's box, so drawn there. The cascade culls a remade sheet by
//! its own box and its cells by theirs (`crate::modern_shadows`), so the
//! crossing's cell is drawn. The map's texel holds that crossing's depth or
//! a nearer one, with the tile or without it. Sealed borders are kept clear
//! too (L12e's view rule lets them pass: under them lies the relief, which
//! stops a view's ray), because a cascade does not draw a tile wholly in
//! the floor's plane, so the relief there may not be drawn to stop the ray.
//! The exceptions are L12e's: a sheet's own pinholes, where the drawn sheet
//! leaves a texel's centre open; and the slope-scaled bias of the casters'
//! depth (1.5 a texel's slope, unclamped), which could push a crossing
//! nearly edge-on to the light behind the relief under it.
//!
//! **Its one exception: a sheet's own pinholes.** The argument needs the
//! sheet drawn without a hole where it covers. Where the drawn sheet leaves
//! a pixel's centre open (a sparkle in the base, showing the relief), the
//! ray now runs on to the fogged sky: on his whole lut4 flight one pixel in
//! 4 of 4,683 frames; none on gra4, mou1 or sig2 (ADR 0077's L12e
//! amendment).
//!
//! `MERCS_RELIEF_UNDER_SHEETS=drawn` ([`LEVER`]) draws every tile again;
//! `MERCS_RELIEF_UNDER_SHEETS=views` keeps L12e's views and the cascades'
//! passes before L12g (the sheets culled by the archive's sphere, every
//! tile drawn). `MERCS_RELIEF_UNDER_SHEETS=control` is the must-differ
//! control, not exact: the cascades leave out every tile the rule judges,
//! covered or not. `MERCS_RELIEF_UNDER_SHEETS=table`: the views judge by
//! L12e's angular table, built a view, as before relief-cull (its cost's
//! control).
//! `MERCS_RELIEF_UNDER_SHEETS_CENSUS=1` ([`CENSUS_LEVER`]) prints, at load,
//! every tile under a sheet's box at every level, covered or kept and why,
//! with the control: the tiles kept only by a border or a hole.
//!
//! Presentation only: the simulation's support and collision read the
//! relief and the sheets themselves, never what the views draw.

use crate::terrain_tiles::{self, COARSEST, TileId};
use crate::world_assets::{Matched, place};
use mercs_render::device::TERRAIN_SIDE;
use mercs_sim::relief::TILE_STEP;
use std::cell::Cell;
use std::collections::HashMap;

/// `MERCS_RELIEF_UNDER_SHEETS=drawn` (or `off`): every relief tile drawn
/// again, as before L12e. `views` (L12g): L12e's views, with the shadow
/// cascades' passes as before L12g. `control`: the must-differ control (the
/// cascades leave out every tile the rule judges; not exact). `table`
/// (relief-cull): the views judge by L12e's angular table, as before
/// relief-cull. Anything else, or nothing,
/// leaves out the tiles the sheets cover, in the views and the cascades.
pub const LEVER: &str = "MERCS_RELIEF_UNDER_SHEETS";

/// `MERCS_RELIEF_UNDER_SHEETS_CENSUS=1`: the census at load (step 1's table).
pub const CENSUS_LEVER: &str = "MERCS_RELIEF_UNDER_SHEETS_CENSUS";

/// How far under a sheet's lowest drawn height a tile's drawn relief must
/// lie, world units: a metre, the brief's and L12d's census's.
pub const UNDER: f32 = 100.0;

/// How far a border edge may stand above the relief drawn under it, world
/// units, and still seal: 1 cm, W3s's tolerance for a sheet meeting the
/// relief (`world-sheet-check`), past `f32`'s rounding at the sheets'
/// coordinates.
pub const SEAL: f32 = 1.0;

/// The lattice the cover is held on: the relief's level-0 step, 4 m, so a
/// level-`n` relief cell is `2^n` by `2^n` of its cells.
pub const CELL: i64 = TILE_STEP;

/// The angular table's bins a view ([`Sight`]).
const BINS: usize = 4096;

/// The most cells one sheet's grid may hold (a 32 km square at 4 m).
const MOST_CELLS: usize = 64 * 1024 * 1024;

/// A cell a border of the sheet touches, at some level or morph.
const BORDER: u8 = 1;
/// A cell whose sample point the full level does not wind round: outside
/// the sheet or in a hole.
const OUTSIDE: u8 = 2;
/// A cell a keyed primitive reaches.
const KEYED: u8 = 4;

/// Whether the lever leaves the covered tiles out.
#[must_use]
pub fn requested(value: Option<&str>) -> bool {
    !value.is_some_and(|v| {
        let v = v.trim();
        v.eq_ignore_ascii_case("drawn") || v.eq_ignore_ascii_case("off") || v == "0"
    })
}

/// **Whether the shadow cascades take L12g's cull** (the lever's value):
/// unless it draws every tile ([`requested`]) or says `views`, L12e's
/// alone (the views leave tiles out, the cascades draw as before).
#[must_use]
pub fn in_shadows(value: Option<&str>) -> bool {
    requested(value) && !value.is_some_and(|v| v.trim().eq_ignore_ascii_case("views"))
}

/// [`in_shadows`] for [`LEVER`]'s value, read once.
#[must_use]
pub fn shadows_requested() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| in_shadows(std::env::var(LEVER).ok().as_deref()))
}

/// Whether the lever's value is the must-differ control, `control`.
#[must_use]
pub fn control(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.trim().eq_ignore_ascii_case("control"))
}

/// [`control`] for [`LEVER`]'s value, read once.
fn control_requested() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| control(std::env::var(LEVER).ok().as_deref()))
}

/// Whether the lever's value is `table`: the views judge by L12e's angular
/// table, built a view, as before relief-cull.
#[must_use]
pub fn table(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.trim().eq_ignore_ascii_case("table"))
}

/// [`table`] for [`LEVER`]'s value, read once.
fn table_requested() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| table(std::env::var(LEVER).ok().as_deref()))
}

/// One level of one primitive: its triangles and, where it morphs toward a
/// coarser level, each vertex's target.
pub struct Level<'a> {
    pub triangles: &'a [[u32; 3]],
    pub targets: Option<&'a [u32]>,
}

/// One primitive of a sheet, placed in the world: its positions, its levels
/// (the full level first) and whether it is drawn keyed.
pub struct Part<'a> {
    pub positions: Vec<[f32; 3]>,
    pub levels: Vec<Level<'a>>,
    pub keyed: bool,
}

/// A plan box, `[x0, x1, z0, z1]`.
type PlanBox = [f32; 4];

/// The box of nothing, which any point grows.
const EMPTY: PlanBox = [
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::INFINITY,
    f32::NEG_INFINITY,
];

/// **One sheet's cover** on the lattice: the lowest and highest height
/// drawn over each cell, the cell's flags, and its open border.
#[derive(Debug)]
pub struct Grid {
    pub name: String,
    /// The first cell, in lattice cells (`x / CELL`, `z / CELL`).
    pub origin: [i64; 2],
    pub across: usize,
    pub down: usize,
    /// The lowest height any triangle reaching the cell draws, at any level
    /// and morph; `+inf` where none reaches it.
    pub low: Vec<f32>,
    /// The highest; `-inf` where none reaches it.
    pub high: Vec<f32>,
    pub flags: Vec<u8>,
    /// The open border edges' plan boxes, each over its morph.
    pub open: Vec<PlanBox>,
    /// L12g: every border edge's plan box over its morph, sealed or open,
    /// with the highest it reaches; and every keyed triangle's, which a
    /// ray may pass through where its texel is cut. What a ray towards the
    /// light may pass under ([`Shade`]).
    pub borders: Vec<(PlanBox, f32)>,
    /// L12g: the highest any triangle of the sheet draws, at any level and
    /// morph.
    pub top: f32,
    /// The border edges (every level), and of them those within 0, 1 cm,
    /// 10 cm, 1 m and past 1 m of the relief drawn under them at the worst
    /// level, the sealed first.
    pub border_edges: usize,
    pub gaps: [usize; 5],
    /// The largest gap, world units.
    pub widest: f32,
    /// Border vertices whose morph target is not themselves.
    pub border_morphing: usize,
}

impl Grid {
    fn index(&self, cx: i64, cz: i64) -> Option<usize> {
        let i = usize::try_from(cx - self.origin[0]).ok()?;
        let j = usize::try_from(cz - self.origin[1]).ok()?;
        (i < self.across && j < self.down).then(|| j * self.across + i)
    }

    /// Whether lattice cells `[cx0, cx1) × [cz0, cz1)` lie in the grid.
    fn holds(&self, cx0: i64, cz0: i64, cx1: i64, cz1: i64) -> bool {
        cx0 >= self.origin[0]
            && cz0 >= self.origin[1]
            && cx1 <= self.origin[0] + self.across as i64
            && cz1 <= self.origin[1] + self.down as i64
    }

    /// The lowest bound over cells `[cx0, cx1) × [cz0, cz1)`:
    /// `NEG_INFINITY` if any cell carries a flag `mask` keeps.
    fn lowest(&self, cx0: i64, cz0: i64, cx1: i64, cz1: i64, mask: u8) -> f32 {
        let mut low = f32::INFINITY;
        for cz in cz0..cz1 {
            for cx in cx0..cx1 {
                let Some(i) = self.index(cx, cz) else {
                    return f32::NEG_INFINITY;
                };
                if self.flags[i] & mask != 0 {
                    return f32::NEG_INFINITY;
                }
                low = low.min(self.low[i]);
            }
        }
        low
    }

    /// **Whether this sheet covers tile `id`** drawn with `heights`
    /// ([`TERRAIN_SIDE`]² of them, row by row along `z`), with the flags in
    /// `mask` taken into account (all of them for the rule).
    #[must_use]
    pub fn covers_with(&self, id: TileId, heights: &[f32], mask: u8) -> bool {
        let side = TERRAIN_SIDE;
        let cells = side - 1;
        if heights.len() < side * side {
            return false;
        }
        let span = 1i64 << id.level;
        let cx0 = id.tx * id.size() / CELL;
        let cz0 = id.tz * id.size() / CELL;
        let width = cells as i64 * span;
        if !self.holds(cx0, cz0, cx0 + width, cz0 + width) {
            return false;
        }
        let drawn = drawn_highest(heights);
        for j in 0..cells {
            for i in 0..cells {
                let x = cx0 + i as i64 * span;
                let z = cz0 + j as i64 * span;
                let low = self.lowest(x, z, x + span, z + span, mask);
                if low.is_nan() || low < drawn[j * cells + i] + UNDER {
                    return false;
                }
            }
        }
        true
    }

    /// Whether `eye` stands under this sheet: within a cell some triangle
    /// reaches, below the highest it draws there.
    fn over(&self, eye: [f64; 3]) -> bool {
        let c = CELL as f64;
        self.index((eye[0] / c).floor() as i64, (eye[2] / c).floor() as i64)
            .is_some_and(|i| self.low[i].is_finite() && eye[1] <= f64::from(self.high[i]))
    }
}

/// **The highest a tile draws over each of its cells**: a cell's own four
/// corners inside the tile; along each edge the two rows of the whole edge,
/// since the device may snap an edge's vertices onto any of the edge's
/// coarser neighbour's (`crate::hardware::terrain::cell_indices`), so a
/// strip's triangles take any of those heights.
#[must_use]
pub fn drawn_highest(heights: &[f32]) -> Vec<f32> {
    let side = TERRAIN_SIDE;
    let cells = side - 1;
    let h = |i: usize, j: usize| heights[j * side + i];
    let mut out = vec![f32::NEG_INFINITY; cells * cells];
    for j in 0..cells {
        for i in 0..cells {
            out[j * cells + i] = h(i, j)
                .max(h(i + 1, j))
                .max(h(i, j + 1))
                .max(h(i + 1, j + 1));
        }
    }
    // The four strips: rows 0-1 and 15-16, columns 0-1 and 15-16.
    let strip = |along_x: bool, first: usize| {
        let mut top = f32::NEG_INFINITY;
        for k in 0..side {
            for r in first..first + 2 {
                top = top.max(if along_x { h(k, r) } else { h(r, k) });
            }
        }
        top
    };
    for (along_x, first) in [(true, 0), (true, cells - 1), (false, 0), (false, cells - 1)] {
        let top = strip(along_x, first);
        for k in 0..cells {
            let at = if along_x {
                first * cells + k
            } else {
                k * cells + first
            };
            out[at] = out[at].max(top);
        }
    }
    out
}

/// A position's key for welding: its bits, the two zeros as one.
fn key(p: [f32; 3]) -> [u32; 3] {
    p.map(|v| if v == 0.0 { 0 } else { v.to_bits() })
}

/// The lattice cells a plan box touches, closed: `(x0, x1, z0, z1)`.
fn cells_of(b: PlanBox) -> (i64, i64, i64, i64) {
    let c = CELL as f64;
    (
        (f64::from(b[0]) / c).floor() as i64,
        (f64::from(b[1]) / c).floor() as i64,
        (f64::from(b[2]) / c).floor() as i64,
        (f64::from(b[3]) / c).floor() as i64,
    )
}

/// **The relief drawn at level `level` at `(x, z)`**: its lattice's heights,
/// each the function's rounded to `f32` at a vertex, interpolated on the
/// cell's triangle as the device splits it (`a c b`, `b c d`, along `b c`).
fn relief_at(
    level: u8,
    x: f64,
    z: f64,
    height: &dyn Fn(f64, f64) -> f64,
    held: &mut HashMap<(u8, i64, i64), f32>,
) -> f32 {
    let step = (TILE_STEP << level) as f64;
    let (fi, fj) = ((x / step).floor(), (z / step).floor());
    let (i, j) = (fi as i64, fj as i64);
    let (fx, fz) = (x / step - fi, z / step - fj);
    let mut at = |i: i64, j: i64| {
        f64::from(
            *held
                .entry((level, i, j))
                .or_insert_with(|| height(i as f64 * step, j as f64 * step) as f32),
        )
    };
    let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
    let h = if fx + fz <= 1.0 {
        a + (b - a) * fx + (c - a) * fz
    } else {
        d + (c - d) * (1.0 - fx) + (b - d) * (1.0 - fz)
    };
    h as f32
}

/// **The largest gap between edge `p q` and the relief at `level`**: the
/// edge's height less the relief's, at its ends and wherever it crosses a
/// lattice line or a cell's diagonal, where the two piecewise-linear
/// heights' difference turns.
fn edge_gap(
    p: [f32; 3],
    q: [f32; 3],
    level: u8,
    height: &dyn Fn(f64, f64) -> f64,
    held: &mut HashMap<(u8, i64, i64), f32>,
) -> f32 {
    let step = (TILE_STEP << level) as f64;
    let (px, pz, qx, qz) = (
        f64::from(p[0]),
        f64::from(p[2]),
        f64::from(q[0]),
        f64::from(q[2]),
    );
    let mut ts = vec![0.0, 1.0];
    let mut crossings = |from: f64, to: f64| {
        if (to - from).abs() < 1e-9 {
            return;
        }
        let (lo, hi) = (from.min(to) / step, from.max(to) / step);
        let mut k = lo.ceil();
        while k <= hi {
            let t = (k * step - from) / (to - from);
            if (0.0..=1.0).contains(&t) {
                ts.push(t);
            }
            k += 1.0;
        }
    };
    crossings(px, qx);
    crossings(pz, qz);
    crossings(px + pz, qx + qz);
    let mut gap = f32::NEG_INFINITY;
    for t in ts {
        let x = px + (qx - px) * t;
        let z = pz + (qz - pz) * t;
        let y = f64::from(p[1]) + (f64::from(q[1]) - f64::from(p[1])) * t;
        gap = gap.max(y as f32 - relief_at(level, x, z, height, held));
    }
    gap
}

/// **One sheet's [`Grid`]** from its placed parts, `height` the relief's
/// function (world units), `name` for the census.
#[must_use]
#[allow(clippy::too_many_lines)] // one pass a property, in order
pub fn grid_of(name: &str, parts: &[Part<'_>], height: &dyn Fn(f64, f64) -> f64) -> Option<Grid> {
    let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    for p in parts.iter().flat_map(|part| &part.positions) {
        lo = [lo[0].min(p[0]), lo[1].min(p[2])];
        hi = [hi[0].max(p[0]), hi[1].max(p[2])];
    }
    if !(lo[0] <= hi[0] && lo[1] <= hi[1]) {
        return None;
    }
    let (cx0, cx1, cz0, cz1) = cells_of([lo[0], hi[0], lo[1], hi[1]]);
    let across = usize::try_from(cx1 - cx0 + 1).ok()?;
    let down = usize::try_from(cz1 - cz0 + 1).ok()?;
    if across.checked_mul(down)? > MOST_CELLS {
        return None;
    }
    let mut grid = Grid {
        name: name.to_owned(),
        origin: [cx0, cz0],
        across,
        down,
        low: vec![f32::INFINITY; across * down],
        high: vec![f32::NEG_INFINITY; across * down],
        flags: vec![0; across * down],
        open: Vec::new(),
        borders: Vec::new(),
        top: f32::NEG_INFINITY,
        border_edges: 0,
        gaps: [0; 5],
        widest: f32::NEG_INFINITY,
        border_morphing: 0,
    };
    let mark = |grid: &mut Grid, b: PlanBox, heights: Option<(f32, f32)>, flag: u8| {
        let (x0, x1, z0, z1) = cells_of(b);
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                if let Some(i) = grid.index(cx, cz) {
                    if let Some((low, high)) = heights {
                        grid.low[i] = grid.low[i].min(low);
                        grid.high[i] = grid.high[i].max(high);
                    }
                    grid.flags[i] |= flag;
                }
            }
        }
    };
    let grow = |b: &mut PlanBox, p: [f32; 3]| {
        *b = [
            b[0].min(p[0]),
            b[1].max(p[0]),
            b[2].min(p[2]),
            b[3].max(p[2]),
        ];
    };
    // **Under it**: every triangle of every level, with its morph targets.
    for part in parts {
        let flag = if part.keyed { KEYED } else { 0 };
        for level in &part.levels {
            for t in level.triangles {
                let mut b = EMPTY;
                let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
                for &v in t {
                    let target = level.targets.map(|targets| targets[v as usize]);
                    for c in std::iter::once(v).chain(target) {
                        let p = part.positions[c as usize];
                        grow(&mut b, p);
                        low = low.min(p[1]);
                        high = high.max(p[1]);
                    }
                }
                mark(&mut grid, b, Some((low, high)), flag);
                grid.top = grid.top.max(high);
            }
        }
        // L12g: a keyed primitive's whole box, which a ray may pass
        // through anywhere a texel is cut.
        if part.keyed && !part.positions.is_empty() {
            let mut b = EMPTY;
            let mut high = f32::NEG_INFINITY;
            for &p in &part.positions {
                grow(&mut b, p);
                high = high.max(p[1]);
            }
            grid.borders.push((b, high));
        }
    }
    // **Inside it**: the border edges, welded by position across the parts,
    // at every level, each swept over its morph; each measured against the
    // relief at every level.
    let mut weld: HashMap<[u32; 3], u32> = HashMap::new();
    let mut welded: Vec<Vec<u32>> = Vec::with_capacity(parts.len());
    let mut first: Vec<(usize, u32)> = Vec::new();
    for (pi, part) in parts.iter().enumerate() {
        welded.push(
            part.positions
                .iter()
                .enumerate()
                .map(|(v, p)| {
                    *weld.entry(key(*p)).or_insert_with(|| {
                        first.push((pi, v as u32));
                        (first.len() - 1) as u32
                    })
                })
                .collect(),
        );
    }
    let place_of = |w: usize| parts[first[w].0].positions[first[w].1 as usize];
    let levels = parts.iter().map(|p| p.levels.len()).max().unwrap_or(0);
    let mut seen: std::collections::HashSet<u64> = std::collections::HashSet::new();
    let mut held = HashMap::new();
    for l in 0..levels {
        // Each welded vertex's sweep: its place and every target its
        // copies morph to.
        let mut sweep: Vec<PlanBox> = (0..first.len())
            .map(|w| {
                let p = place_of(w);
                [p[0], p[0], p[2], p[2]]
            })
            .collect();
        // L12g: and the highest its place and targets reach.
        let mut sweep_top: Vec<f32> = (0..first.len()).map(|w| place_of(w)[1]).collect();
        let mut moves = vec![false; first.len()];
        let mut edges: Vec<u64> = Vec::new();
        for (pi, part) in parts.iter().enumerate() {
            let Some(level) = part.levels.get(l) else {
                continue;
            };
            if let Some(targets) = level.targets {
                for (v, &t) in targets.iter().enumerate() {
                    let w = welded[pi][v] as usize;
                    let p = part.positions[t as usize];
                    grow(&mut sweep[w], p);
                    sweep_top[w] = sweep_top[w].max(p[1]);
                    if key(p) != key(part.positions[v]) {
                        moves[w] = true;
                    }
                }
            }
            for t in level.triangles {
                let w = t.map(|v| welded[pi][v as usize]);
                for (a, b) in [(w[0], w[1]), (w[1], w[2]), (w[2], w[0])] {
                    if a != b {
                        edges.push((u64::from(a.min(b)) << 32) | u64::from(a.max(b)));
                    }
                }
            }
        }
        edges.sort_unstable();
        let mut at = 0;
        while at < edges.len() {
            let e = edges[at];
            let mut end = at + 1;
            while end < edges.len() && edges[end] == e {
                end += 1;
            }
            let uses = end - at;
            at = end;
            // Used once (open), or by three or more triangles (not a
            // surface there): a border either way.
            if uses == 2 {
                continue;
            }
            let (a, b) = ((e >> 32) as usize, (e & 0xffff_ffff) as usize);
            let (sa, sb) = (sweep[a], sweep[b]);
            let swept = [
                sa[0].min(sb[0]),
                sa[1].max(sb[1]),
                sa[2].min(sb[2]),
                sa[3].max(sb[3]),
            ];
            mark(&mut grid, swept, None, BORDER);
            let moving = moves[a] || moves[b];
            grid.border_morphing += usize::from(moves[a]) + usize::from(moves[b]);
            if !seen.insert(e) && !moving {
                continue;
            }
            grid.border_edges += 1;
            grid.borders.push((swept, sweep_top[a].max(sweep_top[b])));
            let (pa, pb) = (place_of(a), place_of(b));
            let gap = (0..=COARSEST)
                .map(|level| edge_gap(pa, pb, level, height, &mut held))
                .fold(f32::NEG_INFINITY, f32::max);
            grid.widest = grid.widest.max(gap);
            let bucket = [0.0, 1.0, 10.0, 100.0]
                .iter()
                .position(|limit| gap <= *limit)
                .unwrap_or(4);
            grid.gaps[bucket] += 1;
            if gap > SEAL || moving {
                grid.open.push(swept);
            }
        }
    }
    // The full level's winding round each cell's sample point.
    let mut winding = vec![0i32; across * down];
    let sample = |cx: i64, cz: i64| {
        (
            (cx as f64 + 0.5) * CELL as f64 + 13.37,
            (cz as f64 + 0.5) * CELL as f64 - 21.11,
        )
    };
    for part in parts {
        let Some(level) = part.levels.first() else {
            continue;
        };
        for t in level.triangles {
            let [a, b, c] = t.map(|v| part.positions[v as usize].map(f64::from));
            let det = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
            if det == 0.0 {
                continue;
            }
            let sign = if det > 0.0 { 1 } else { -1 };
            let (x0, x1, z0, z1) = cells_of([
                a[0].min(b[0]).min(c[0]) as f32,
                a[0].max(b[0]).max(c[0]) as f32,
                a[2].min(b[2]).min(c[2]) as f32,
                a[2].max(b[2]).max(c[2]) as f32,
            ]);
            for cz in z0..=z1 {
                for cx in x0..=x1 {
                    let Some(i) = grid.index(cx, cz) else {
                        continue;
                    };
                    let (x, z) = sample(cx, cz);
                    let u = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / det;
                    let v = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / det;
                    if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                        winding[i] += sign;
                    }
                }
            }
        }
    }
    for (flag, w) in grid.flags.iter_mut().zip(&winding) {
        if *w == 0 {
            *flag |= OUTSIDE;
        }
    }
    Some(grid)
}

/// **The sheets' cover for a flight**: each sheet's grid and every sheet's
/// open border. Empty when the lever draws every tile.
#[derive(Debug, Default)]
pub struct Cover {
    pub grids: Vec<Grid>,
    /// relief-cull: every sheet's open border on a grid, what a view's
    /// covered tiles ask ([`Sight`]).
    openings: Openings,
    /// L12g: the borders laid out for the last light's way ([`Shade`]),
    /// kept while the light keeps it.
    lit: std::cell::RefCell<Option<Lit>>,
}

/// **The borders laid out across a light's way** (L12g): in plan, `along`
/// the way towards the light and `across` it; the borders binned
/// [`ACROSS_BIN`] wide by their spread across, each bin's sorted by its
/// nearest point along, with the highest reach of those from each on.
#[derive(Debug)]
struct Lit {
    /// The light's travel, bit for bit, that this was laid out for.
    travel: [u64; 3],
    along: [f64; 2],
    across: [f64; 2],
    /// The rise towards the light a unit of plan (`None`: the light
    /// straight overhead), and the way along the ray a unit of rise.
    rise: Option<f64>,
    lift: f64,
    /// The light's travel.
    travel_f: [f64; 3],
    /// The first bin's start across.
    start: f64,
    bins: Vec<Bin>,
    /// The sheets' highest point.
    top: f64,
}

/// One bin of [`Lit`]: its borders' nearest and farthest point along, the
/// highest each reaches, sorted by the nearest; the most any spans along;
/// and from each on, the most of `high - rise × near`.
#[derive(Debug, Default)]
struct Bin {
    near: Vec<f64>,
    far: Vec<f64>,
    high: Vec<f64>,
    longest: f64,
    beyond: Vec<f64>,
}

/// L12g: the bins across a light's way, world units: 8 m.
const ACROSS_BIN: f64 = 800.0;

/// L12g: the least rise of the light, its travel's downward share, for the
/// cascades to leave anything out: under it (about half a degree) the way
/// to the light runs too far over the ground to bound.
const LEAST_RISE: f64 = 0.01;

/// L12g: how far a tile, moved towards the light as far as a sheet could
/// stand over it, must stay inside a cascade's box on the light's side,
/// world units: a metre.
const NEAR_MARGIN: f64 = 100.0;

/// **What a shadow cascade's light reaches under the sheets** (L12g,
/// [`Cover::shade`]): the borders laid out across its way.
pub struct Shade<'c> {
    cover: &'c Cover,
    lit: std::cell::Ref<'c, Lit>,
}

/// **Why a cascade keeps or leaves out a tile** ([`Shade::judge`]), in the
/// order the rule tests: no sheet covers it; its way to the light leaves
/// the cascade's box; a border or keyed primitive lies towards the light;
/// left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judged {
    Uncovered,
    Box,
    Border,
    Hidden,
}

impl Shade<'_> {
    /// [`Self::judge`]'s verdict, counted by the ground tally: whether the
    /// cascade leaves the tile out.
    pub fn hides(
        &self,
        id: TileId,
        heights: &[f32],
        memo: &Cell<Option<bool>>,
        start: f64,
    ) -> bool {
        let judged = self.judge(id, heights, memo, start);
        crate::ground_tally::relief_judged(judged as usize);
        judged == Judged::Hidden
    }

    /// **Whether a cascade leaves tile `id` out**, drawn with `heights`:
    /// a sheet covers it (decided once, kept in `memo`); every point of it,
    /// moved towards the light as far as the sheets' highest point stands
    /// over it, stays [`NEAR_MARGIN`] inside the cascade's box, whose face
    /// on the light's side lies at `start` along the light's travel; and no
    /// border of any sheet (sealed or open) nor keyed primitive lies
    /// towards the light within the tile's way across, low enough for a
    /// ray from the tile to the light to pass under it.
    #[must_use]
    pub fn judge(
        &self,
        id: TileId,
        heights: &[f32],
        memo: &Cell<Option<bool>>,
        start: f64,
    ) -> Judged {
        if control_requested() {
            return Judged::Hidden;
        }
        if !self.cover.covers(id, heights, memo) {
            return Judged::Uncovered;
        }
        let lit = &*self.lit;
        let (x0, z0) = id.vertex(0, 0);
        let size = id.size() as f64;
        let (low, high) = heights
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &v| {
                (l.min(f64::from(v)), h.max(f64::from(v)))
            });
        // Each corner of the tile's box, moved towards the light until it
        // rises to the sheets' top: still in the cascade's box.
        let t = lit.travel_f;
        let mut nearest = f64::INFINITY;
        for x in [x0, x0 + size] {
            for z in [z0, z0 + size] {
                for y in [low, high] {
                    let along = t[0] * x + t[1] * y + t[2] * z;
                    nearest = nearest.min(along - (lit.top - y).max(0.0) * lit.lift);
                }
            }
        }
        if nearest.is_nan() || nearest < start + NEAR_MARGIN {
            return Judged::Box;
        }
        // The tile's spread across the light's way and along it.
        let (mut u0, mut u1, mut v0, mut v1) = (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        );
        for (x, z) in [
            (x0, z0),
            (x0 + size, z0),
            (x0, z0 + size),
            (x0 + size, z0 + size),
        ] {
            let u = lit.across[0] * x + lit.across[1] * z;
            let v = lit.along[0] * x + lit.along[1] * z;
            (u0, u1, v0, v1) = (u0.min(u), u1.max(u), v0.min(v), v1.max(v));
        }
        let first = ((u0 - lit.start) / ACROSS_BIN).floor().max(0.0) as usize;
        let last = ((u1 - lit.start) / ACROSS_BIN).floor();
        if last < 0.0 {
            return Judged::Hidden;
        }
        let last = (last as usize).min(lit.bins.len().saturating_sub(1));
        for bin in lit.bins.get(first..=last).unwrap_or(&[]) {
            // Beyond the tile towards the light: a border whose nearest
            // point lies past the tile's far side, reached by a ray from the
            // tile's lowest point rising `rise` a unit.
            let past = bin.near.partition_point(|&n| n <= v1);
            if let Some(rise) = lit.rise
                && bin.beyond.get(past).is_some_and(|&b| b >= low - rise * v1)
            {
                return Judged::Border;
            }
            // Beside the tile along the way: any reaching above its lowest.
            let from = bin.near.partition_point(|&n| n < v0 - bin.longest);
            for k in from..past {
                if bin.far[k] >= v0 && bin.high[k] >= low {
                    return Judged::Border;
                }
            }
        }
        Judged::Hidden
    }
}

impl Lit {
    /// The borders of `grids` laid out across the way towards a light that
    /// travels along `travel` (normalised), rising `rise` (its downward
    /// share, above [`LEAST_RISE`]).
    fn of(grids: &[Grid], travel: [f64; 3]) -> Self {
        let rise_y = -travel[1];
        let plan = travel[0].hypot(travel[2]);
        let (along, rise) = if plan > 1e-9 {
            ([-travel[0] / plan, -travel[2] / plan], Some(rise_y / plan))
        } else {
            ([1.0, 0.0], None)
        };
        let across = [-along[1], along[0]];
        let top = grids
            .iter()
            .map(|g| f64::from(g.top))
            .fold(f64::NEG_INFINITY, f64::max);
        let mut spans: Vec<(f64, f64, f64, f64, f64)> = Vec::new();
        for (b, high) in grids.iter().flat_map(|g| &g.borders) {
            let (mut u0, mut u1, mut v0, mut v1) = (
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
            );
            for (x, z) in [(b[0], b[2]), (b[1], b[2]), (b[0], b[3]), (b[1], b[3])] {
                let (x, z) = (f64::from(x), f64::from(z));
                let u = across[0] * x + across[1] * z;
                let v = along[0] * x + along[1] * z;
                (u0, u1, v0, v1) = (u0.min(u), u1.max(u), v0.min(v), v1.max(v));
            }
            spans.push((u0, u1, v0, v1, f64::from(*high)));
        }
        let start = spans.iter().map(|s| s.0).fold(f64::INFINITY, f64::min);
        let end = spans.iter().map(|s| s.1).fold(f64::NEG_INFINITY, f64::max);
        let count = if spans.is_empty() {
            0
        } else {
            ((end - start) / ACROSS_BIN).floor() as usize + 1
        };
        let mut lists: Vec<Vec<(f64, f64, f64)>> = vec![Vec::new(); count];
        for &(u0, u1, v0, v1, high) in &spans {
            let a = ((u0 - start) / ACROSS_BIN).floor() as usize;
            let z = (((u1 - start) / ACROSS_BIN).floor() as usize).min(count - 1);
            for list in &mut lists[a..=z] {
                list.push((v0, v1, high));
            }
        }
        let bins = lists
            .into_iter()
            .map(|mut list| {
                list.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut bin = Bin {
                    longest: list.iter().map(|e| e.1 - e.0).fold(0.0, f64::max),
                    ..Bin::default()
                };
                bin.beyond = vec![f64::NEG_INFINITY; list.len() + 1];
                for k in (0..list.len()).rev() {
                    let key = rise.map_or(f64::NEG_INFINITY, |r| list[k].2 - r * list[k].0);
                    bin.beyond[k] = bin.beyond[k + 1].max(key);
                }
                bin.beyond.pop();
                bin.near = list.iter().map(|e| e.0).collect();
                bin.far = list.iter().map(|e| e.1).collect();
                bin.high = list.iter().map(|e| e.2).collect();
                bin
            })
            .collect();
        Self {
            travel: travel.map(f64::to_bits),
            along,
            across,
            rise,
            lift: 1.0 / rise_y,
            travel_f: travel,
            start,
            bins,
            top,
        }
    }
}

/// **What one view's eye can see under the sheets** ([`Cover::sight`]):
/// its eye in plan, asked of the open borders' grid tile by tile.
pub struct Sight<'c> {
    cover: &'c Cover,
    eye: [f64; 2],
    /// The eye stands under a sheet: nothing is left out.
    under: bool,
    /// `MERCS_RELIEF_UNDER_SHEETS=table`: L12e's angular table, per
    /// direction in plan the nearest open border (relief-cull's control).
    table: Option<Vec<f32>>,
    /// The eye's clearance from the open borders in plan
    /// ([`Openings::clearance`]), found when a covered tile first asks.
    clear: Cell<Option<f64>>,
    /// The covered tiles judged against the eye, of them those left out,
    /// and of those the ones the eye's clearance left out alone (the frame
    /// split's counts).
    judged: Cell<u32>,
    left_out: Cell<u32>,
    near: Cell<u32>,
}

/// relief-cull: the open borders' grid's cell, world units: 32 m.
const OPEN_CELL: f64 = 3200.0;

/// relief-cull: the most cells the open borders' grid may hold; past it
/// the cell doubles.
const MOST_OPEN_CELLS: usize = 1 << 22;

/// relief-cull: how far each open border's box is grown, and each hull's
/// row and run of cells, world units (a centimetre): rounding never lets a
/// hull past a border it touches.
const OPEN_MARGIN: f64 = 1.0;

/// **Every sheet's open border in plan, on a grid** (relief-cull): each
/// open border's box, grown by [`OPEN_MARGIN`], listed in every cell of an
/// [`OPEN_CELL`] grid it touches. Made once a map, with the cover.
#[derive(Debug, Default)]
struct Openings {
    /// The first cell's corner, world units.
    origin: [f64; 2],
    cell: f64,
    across: usize,
    down: usize,
    /// Cell `c`'s boxes are `listed[starts[c]..starts[c + 1]]`.
    starts: Vec<u32>,
    listed: Vec<u32>,
    /// `[x0, x1, z0, z1]`.
    boxes: Vec<[f64; 4]>,
}

impl Openings {
    /// The open borders of `grids`.
    fn of(grids: &[Grid]) -> Self {
        let boxes: Vec<[f64; 4]> = grids
            .iter()
            .flat_map(|g| &g.open)
            .map(|b| {
                [
                    f64::from(b[0]) - OPEN_MARGIN,
                    f64::from(b[1]) + OPEN_MARGIN,
                    f64::from(b[2]) - OPEN_MARGIN,
                    f64::from(b[3]) + OPEN_MARGIN,
                ]
            })
            .filter(|b| b.iter().all(|v| v.is_finite()))
            .collect();
        if boxes.is_empty() {
            return Self::default();
        }
        let origin = [
            boxes.iter().map(|b| b[0]).fold(f64::INFINITY, f64::min),
            boxes.iter().map(|b| b[2]).fold(f64::INFINITY, f64::min),
        ];
        let end = [
            boxes.iter().map(|b| b[1]).fold(f64::NEG_INFINITY, f64::max),
            boxes.iter().map(|b| b[3]).fold(f64::NEG_INFINITY, f64::max),
        ];
        let mut cell = OPEN_CELL;
        let (across, down) = loop {
            let across = ((end[0] - origin[0]) / cell).floor() as usize + 1;
            let down = ((end[1] - origin[1]) / cell).floor() as usize + 1;
            if across.saturating_mul(down) <= MOST_OPEN_CELLS {
                break (across, down);
            }
            cell *= 2.0;
        };
        let cells = |b: &[f64; 4]| {
            let at = |v: f64, from: f64, n: usize| {
                (((v - from) / cell).floor().max(0.0) as usize).min(n - 1)
            };
            (
                at(b[0], origin[0], across),
                at(b[1], origin[0], across),
                at(b[2], origin[1], down),
                at(b[3], origin[1], down),
            )
        };
        let mut starts = vec![0u32; across * down + 1];
        for b in &boxes {
            let (x0, x1, z0, z1) = cells(b);
            for z in z0..=z1 {
                for x in x0..=x1 {
                    starts[z * across + x + 1] += 1;
                }
            }
        }
        for c in 0..across * down {
            starts[c + 1] += starts[c];
        }
        let mut next = starts.clone();
        let mut listed = vec![0u32; starts[across * down] as usize];
        for (k, b) in boxes.iter().enumerate() {
            let (x0, x1, z0, z1) = cells(b);
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let c = z * across + x;
                    listed[next[c] as usize] = k as u32;
                    next[c] += 1;
                }
            }
        }
        Self {
            origin,
            cell,
            across,
            down,
            starts,
            listed,
            boxes,
        }
    }

    /// **Whether any open border's box meets the convex polygon `hull`**
    /// (its corners anticlockwise in plan, `[x, z]`): the cells of each row
    /// it crosses, and in them each box against it exactly.
    fn meet(&self, hull: &[[f64; 2]]) -> bool {
        if self.boxes.is_empty() || hull.is_empty() {
            return false;
        }
        // Each edge from its low end to its high end in `z`: the two `z`,
        // the low end's `x`, `x` a unit of `z`, the high end's `x`.
        let mut edges = [[0.0f64; 5]; 6];
        let (mut zlo, mut zhi) = (f64::INFINITY, f64::NEG_INFINITY);
        for (k, edge) in edges.iter_mut().enumerate().take(hull.len()) {
            let (a, b) = (hull[k], hull[(k + 1) % hull.len()]);
            let (lo, hi) = if a[1] <= b[1] { (a, b) } else { (b, a) };
            let slope = if hi[1] > lo[1] {
                (hi[0] - lo[0]) / (hi[1] - lo[1])
            } else {
                0.0
            };
            *edge = [lo[1], hi[1], lo[0], slope, hi[0]];
            zlo = zlo.min(lo[1]);
            zhi = zhi.max(hi[1]);
        }
        let edges = &edges[..hull.len()];
        let cell = self.cell;
        let row0 = ((zlo - OPEN_MARGIN - self.origin[1]) / cell)
            .floor()
            .max(0.0);
        let row1 = ((zhi + OPEN_MARGIN - self.origin[1]) / cell)
            .floor()
            .min(self.down as f64 - 1.0);
        if row0 > row1 {
            return false;
        }
        for row in row0 as usize..=row1 as usize {
            // The hull's run across the row, its edges clipped to it.
            let s0 = self.origin[1] + row as f64 * cell - OPEN_MARGIN;
            let s1 = s0 + cell + 2.0 * OPEN_MARGIN;
            let (mut xlo, mut xhi) = (f64::INFINITY, f64::NEG_INFINITY);
            for &[z0, z1, x0, slope, x1] in edges {
                if z1 < s0 || z0 > s1 {
                    continue;
                }
                let (xa, xb) = if z1 > z0 {
                    (
                        x0 + slope * (s0.max(z0) - z0),
                        x0 + slope * (s1.min(z1) - z0),
                    )
                } else {
                    (x0, x1)
                };
                xlo = xlo.min(xa.min(xb));
                xhi = xhi.max(xa.max(xb));
            }
            let c0 = ((xlo - OPEN_MARGIN - self.origin[0]) / cell)
                .floor()
                .max(0.0);
            let c1 = ((xhi + OPEN_MARGIN - self.origin[0]) / cell)
                .floor()
                .min(self.across as f64 - 1.0);
            if c0 > c1 {
                continue;
            }
            let first = row * self.across;
            let from = self.starts[first + c0 as usize] as usize;
            let to = self.starts[first + c1 as usize + 1] as usize;
            if self.listed[from..to]
                .iter()
                .any(|&k| box_meets(&self.boxes[k as usize], hull))
            {
                return true;
            }
        }
        false
    }

    /// **How far from `e` in plan no open border's box reaches, at
    /// least**: the grid's rings of cells round the eye's, out until the
    /// next ring lies past the nearest box found (then exact) or past `cap`
    /// (then at least `cap`). A cell in the `r`th ring round the eye's lies
    /// `r - 1` cells from the eye or more, so a box not yet met does too.
    fn clearance(&self, e: [f64; 2], cap: f64) -> f64 {
        if self.boxes.is_empty() {
            return f64::INFINITY;
        }
        let cell = self.cell;
        let at = |v: f64, from: f64| ((v - from) / cell).floor().clamp(-1e9, 1e9) as i64;
        let (ci, cj) = (at(e[0], self.origin[0]), at(e[1], self.origin[1]));
        let (w, h) = (self.across as i64, self.down as i64);
        // The first ring that reaches the grid, and the one that holds it.
        let first = (-ci).max(ci - (w - 1)).max(-cj).max(cj - (h - 1)).max(0);
        let last = ci.max(w - 1 - ci).max(cj).max(h - 1 - cj);
        // The nearest squared of the boxes listed in a run of row `j`.
        let run = |i0: i64, i1: i64, j: i64| {
            let (i0, i1) = (i0.max(0), i1.min(w - 1));
            if !(0..h).contains(&j) || i0 > i1 {
                return f64::INFINITY;
            }
            let row = j as usize * self.across;
            let (from, to) = (
                self.starts[row + i0 as usize] as usize,
                self.starts[row + i1 as usize + 1] as usize,
            );
            self.listed[from..to]
                .iter()
                .map(|&k| {
                    let b = &self.boxes[k as usize];
                    let dx = (b[0] - e[0]).max(e[0] - b[1]).max(0.0);
                    let dz = (b[2] - e[1]).max(e[1] - b[3]).max(0.0);
                    dx * dx + dz * dz
                })
                .fold(f64::INFINITY, f64::min)
        };
        let mut nearest = f64::INFINITY;
        for r in first..=last {
            let reach = (r - 1).max(0) as f64 * cell;
            if reach * reach >= nearest {
                return nearest.sqrt();
            }
            if reach >= cap {
                return reach;
            }
            nearest = nearest.min(run(ci - r, ci + r, cj - r));
            if r > 0 {
                nearest = nearest.min(run(ci - r, ci + r, cj + r));
                for j in (cj - r + 1).max(0)..(cj + r).min(h) {
                    nearest = nearest.min(run(ci - r, ci - r, j).min(run(ci + r, ci + r, j)));
                }
            }
        }
        nearest.sqrt()
    }
}

/// relief-cull: how far a view's eye looks for its clearance from the open
/// borders, world units: 2 km.
const CLEARANCE_CAP: f64 = 200_000.0;

/// **Whether plan box `b` (`[x0, x1, z0, z1]`) meets the convex polygon
/// `hull`** (anticlockwise, `[x, z]`), touching included: no axis of the
/// box's or of the hull's edges separates them.
fn box_meets(b: &[f64; 4], hull: &[[f64; 2]]) -> bool {
    let (mut xlo, mut xhi, mut zlo, mut zhi) = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for p in hull {
        (xlo, xhi, zlo, zhi) = (xlo.min(p[0]), xhi.max(p[0]), zlo.min(p[1]), zhi.max(p[1]));
    }
    if xlo > b[1] || xhi < b[0] || zlo > b[3] || zhi < b[2] {
        return false;
    }
    for (k, a) in hull.iter().enumerate() {
        let c = hull[(k + 1) % hull.len()];
        // The edge's outward normal (the hull lies to its left).
        let (nx, nz) = (c[1] - a[1], a[0] - c[0]);
        // The box's corner least along it.
        let x = if nx > 0.0 { b[0] } else { b[1] };
        let z = if nz > 0.0 { b[2] } else { b[3] };
        if nx * (x - a[0]) + nz * (z - a[1]) > 0.0 {
            return false;
        }
    }
    true
}

/// **The hull of eye `e` and plan square `b`** (`[x0, x1, z0, z1]`) in
/// plan, anticlockwise: what every ray from the eye to the square runs
/// over. The square alone when the eye is in it. Its corners, and how many.
fn hull_of(e: [f64; 2], b: [f64; 4]) -> ([[f64; 2]; 6], usize) {
    let square = [[b[0], b[2]], [b[1], b[2]], [b[1], b[3]], [b[0], b[3]]];
    let mut out = [[0.0; 2]; 6];
    if (b[0]..=b[1]).contains(&e[0]) && (b[2]..=b[3]).contains(&e[1]) {
        out[..4].copy_from_slice(&square);
        return (out, 4);
    }
    // Andrew's monotone chain over the five points.
    let mut points = [e, square[0], square[1], square[2], square[3]];
    points.sort_by(|p, q| p[0].total_cmp(&q[0]).then(p[1].total_cmp(&q[1])));
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut chain = [[0.0; 2]; 12];
    let mut n = 0;
    for p in points {
        while n >= 2 && cross(chain[n - 2], chain[n - 1], p) <= 0.0 {
            n -= 1;
        }
        chain[n] = p;
        n += 1;
    }
    let lower = n + 1;
    for p in points.iter().rev().skip(1) {
        while n >= lower && cross(chain[n - 2], chain[n - 1], *p) <= 0.0 {
            n -= 1;
        }
        chain[n] = *p;
        n += 1;
    }
    // The last is the first again.
    n -= 1;
    out[..n].copy_from_slice(&chain[..n]);
    (out, n)
}

/// The bin of plan angle `a` (radians).
fn bin_of(a: f64) -> usize {
    let turn = std::f64::consts::TAU;
    ((a.rem_euclid(turn) / turn * BINS as f64) as usize).min(BINS - 1)
}

/// The bins a plan box spans seen from `eye`, and its nearest and farthest
/// distance from it; every bin when the eye is in it.
fn spanned(eye: [f64; 2], b: [f64; 4]) -> (Vec<(usize, usize)>, f64, f64) {
    let dx = (b[0] - eye[0]).max(eye[0] - b[1]).max(0.0);
    let dz = (b[2] - eye[1]).max(eye[1] - b[3]).max(0.0);
    let near = dx.hypot(dz);
    let corners = [(b[0], b[2]), (b[1], b[2]), (b[0], b[3]), (b[1], b[3])];
    let far = corners
        .iter()
        .map(|(x, z)| (x - eye[0]).hypot(z - eye[1]))
        .fold(0.0, f64::max);
    if near == 0.0 {
        return (vec![(0, BINS - 1)], near, far);
    }
    let mid = (0.5 * (b[2] + b[3]) - eye[1]).atan2(0.5 * (b[0] + b[1]) - eye[0]);
    let (mut lo, mut hi) = (0.0f64, 0.0f64);
    for (x, z) in corners {
        let a = (z - eye[1]).atan2(x - eye[0]) - mid;
        let a = (a + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        lo = lo.min(a);
        hi = hi.max(a);
    }
    let (first, last) = (bin_of(mid + lo), bin_of(mid + hi));
    let runs = if first <= last {
        vec![(first, last)]
    } else {
        vec![(first, BINS - 1), (0, last)]
    };
    (runs, near, far)
}

impl Sight<'_> {
    /// **Whether the view leaves tile `id` out**, drawn with `heights`: a
    /// sheet covers it (decided once, kept in `memo`) and no open border
    /// meets the hull of the eye and the tile's square in plan (with
    /// `table`, none lies nearer the eye in the directions it spans). First
    /// the eye's clearance: a tile whose farthest corner lies nearer the
    /// eye than any open border is left out at once, its hull inside the
    /// clear disc.
    pub fn hides(&self, id: TileId, heights: &[f32], memo: &Cell<Option<bool>>) -> bool {
        if self.under || !self.cover.covers(id, heights, memo) {
            return false;
        }
        let (x0, z0) = id.vertex(0, 0);
        let size = id.size() as f64;
        let square = [x0, x0 + size, z0, z0 + size];
        let hidden = match &self.table {
            Some(nearest) => {
                let (runs, _, far) = spanned(self.eye, square);
                runs.into_iter()
                    .all(|(a, b)| nearest[a..=b].iter().all(|n| f64::from(*n) > far))
            }
            None => {
                let clear = self.clear.get().unwrap_or_else(|| {
                    let clear = self.cover.openings.clearance(self.eye, CLEARANCE_CAP);
                    self.clear.set(Some(clear));
                    clear
                });
                let dx = (square[0] - self.eye[0])
                    .abs()
                    .max((square[1] - self.eye[0]).abs());
                let dz = (square[2] - self.eye[1])
                    .abs()
                    .max((square[3] - self.eye[1]).abs());
                if dx * dx + dz * dz < clear * clear {
                    self.near.set(self.near.get() + 1);
                    true
                } else {
                    let (hull, n) = hull_of(self.eye, square);
                    !self.cover.openings.meet(&hull[..n])
                }
            }
        };
        self.judged.set(self.judged.get() + 1);
        self.left_out.set(self.left_out.get() + u32::from(hidden));
        hidden
    }

    /// The covered tiles judged against the eye so far, of them those left
    /// out, and of those the ones its clearance left out alone.
    #[must_use]
    pub fn counts(&self) -> (u32, u32, u32) {
        (self.judged.get(), self.left_out.get(), self.near.get())
    }
}

impl Cover {
    /// The cover of `grids`.
    #[must_use]
    pub fn of_grids(grids: Vec<Grid>) -> Self {
        Self {
            openings: Openings::of(&grids),
            grids,
            lit: std::cell::RefCell::new(None),
        }
    }

    /// **What a shadow cascade's light reaches under the sheets** (L12g):
    /// the borders laid out across the way towards a light travelling
    /// along `travel` (normalised); `None` with no sheets, or a light
    /// rising less than [`LEAST_RISE`] (then the cascades draw every tile).
    #[must_use]
    pub fn shade(&self, travel: [f64; 3]) -> Option<Shade<'_>> {
        if self.grids.is_empty() || travel[1].is_nan() || -travel[1] < LEAST_RISE {
            return None;
        }
        let bits = travel.map(f64::to_bits);
        let stale = self.lit.borrow().as_ref().is_none_or(|l| l.travel != bits);
        if stale {
            let lit = Lit::of(&self.grids, travel);
            if self.lit.borrow().is_none() {
                println!(
                    "relief under sheets (L12g): the cascades' light rises {:.1} degrees; {} borders and keyed primitives laid out across its way in {} bins, the sheets' top at {:.1} m",
                    (-travel[1]).clamp(-1.0, 1.0).asin().to_degrees(),
                    self.grids.iter().map(|g| g.borders.len()).sum::<usize>(),
                    lit.bins.len(),
                    lit.top / 100.0
                );
            }
            *self.lit.borrow_mut() = Some(lit);
        }
        let lit = std::cell::Ref::filter_map(self.lit.borrow(), Option::as_ref).ok()?;
        Some(Shade { cover: self, lit })
    }

    /// **Whether a sheet covers tile `id`** drawn with `heights`, decided
    /// once and kept in `memo`.
    pub fn covers(&self, id: TileId, heights: &[f32], memo: &Cell<Option<bool>>) -> bool {
        if let Some(known) = memo.get() {
            return known;
        }
        let covered = self
            .grids
            .iter()
            .any(|g| g.covers_with(id, heights, BORDER | OUTSIDE | KEYED));
        memo.set(Some(covered));
        covered
    }

    /// **What a view from `eye` can see under the sheets**: whether the eye
    /// stands under a sheet; each covered tile then asks the open borders'
    /// grid ([`Sight::hides`]). With `MERCS_RELIEF_UNDER_SHEETS=table`,
    /// L12e's table of the nearest open border in each direction.
    #[must_use]
    pub fn sight(&self, eye: [f64; 3]) -> Sight<'_> {
        self.sight_by(eye, table_requested())
    }

    /// [`Self::sight`], by L12e's angular table when `table`.
    fn sight_by(&self, eye: [f64; 3], table: bool) -> Sight<'_> {
        let under = self.grids.iter().any(|g| g.over(eye));
        let plan = [eye[0], eye[2]];
        let table = table.then(|| {
            let mut nearest = vec![f32::INFINITY; BINS];
            if !under {
                for b in self.grids.iter().flat_map(|g| &g.open) {
                    let (runs, near, _) = spanned(plan, b.map(f64::from));
                    let near = near as f32;
                    for (a, z) in runs {
                        for n in &mut nearest[a..=z] {
                            *n = n.min(near);
                        }
                    }
                }
            }
            nearest
        });
        Sight {
            cover: self,
            eye: plan,
            under,
            table,
            clear: Cell::new(None),
            judged: Cell::new(0),
            left_out: Cell::new(0),
            near: Cell::new(0),
        }
    }

    /// The open borders' boxes the views ask (the frame split's count).
    #[must_use]
    pub fn open_borders(&self) -> usize {
        self.openings.boxes.len()
    }

    /// Whether it leaves anything out.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.grids.is_empty()
    }

    /// **The cover for a flight's remade sheets**, `images` the world's
    /// (whose alpha keys a primitive), `whole` whether the views draw the
    /// sheets whole (`crate::reach::DrawReach::whole_sheets`). Says what it
    /// found on the log; with [`CENSUS_LEVER`] set, the census.
    #[must_use]
    pub fn of_flight(
        relief: &mercs_app::relief_install::TerrainRelief,
        assets: Option<&Matched>,
        images: &[mercs_render::texture::Texture],
        whole: bool,
    ) -> Self {
        let lever = std::env::var(LEVER).ok();
        let Some(assets) = assets else {
            return Self::default();
        };
        if !requested(lever.as_deref()) {
            println!(
                "relief under sheets (L12e): {LEVER}={} draws every relief tile under the remade sheets",
                lever.as_deref().unwrap_or("")
            );
            return Self::default();
        }
        if !whole {
            println!(
                "relief under sheets (L12e): every tile drawn, since the sheets keep the far distance's cull (MERCS_SHEET_REACH=view or Classic)"
            );
            return Self::default();
        }
        let height = |x: f64, z: f64| relief.relief.height(x, z);
        let mut grids = Vec::new();
        let mut lines = Vec::new();
        for sub in assets.substitutes.iter().filter(|s| s.package.sheet) {
            let Some(primitives) = sub.package.blocks.get(&sub.block) else {
                continue;
            };
            let lods = sub.package.lods.as_ref().and_then(|l| l.get(&sub.block));
            let parts: Vec<Part<'_>> = primitives
                .iter()
                .enumerate()
                .map(|(pi, primitive)| {
                    let positions = primitive
                        .positions
                        .iter()
                        .map(|p| {
                            let v = place(&sub.world, sub.scale, *p);
                            [v.x, v.y, v.z]
                        })
                        .collect();
                    let levels = match lods.and_then(|l| l.get(pi)) {
                        Some(levels) => levels
                            .iter()
                            .enumerate()
                            .map(|(l, level)| Level {
                                triangles: &level.triangles,
                                targets: (l + 1 < levels.len()).then_some(&level.targets[..]),
                            })
                            .collect(),
                        None => vec![Level {
                            triangles: &primitive.triangles,
                            targets: None,
                        }],
                    };
                    let keyed = sub.bindings.get(pi).is_some_and(|b| {
                        b.image
                            .and_then(|i| images.get(i))
                            .is_some_and(mercs_render::texture::Texture::carries_alpha)
                    });
                    Part {
                        positions,
                        levels,
                        keyed,
                    }
                })
                .collect();
            let name = format!("{} {}", sub.package.poly, sub.placement.1);
            let Some(grid) = grid_of(&name, &parts, &height) else {
                lines.push(format!("  {name}: no grid (empty or too large)"));
                continue;
            };
            let count = |flag: u8| grid.flags.iter().filter(|f| **f & flag != 0).count();
            lines.push(format!(
                "  {name}: {} by {} cells, {} on its border, {} outside it, {} keyed; {} border edges ({} vertices morphing), above the relief drawn under them: {} on or under it, {} within 1 cm, {} within 10 cm, {} within 1 m, {} more (the widest {:.2} m); {} open",
                grid.across,
                grid.down,
                count(BORDER),
                count(OUTSIDE),
                count(KEYED),
                grid.border_edges,
                grid.border_morphing,
                grid.gaps[0],
                grid.gaps[1],
                grid.gaps[2],
                grid.gaps[3],
                grid.gaps[4],
                grid.widest / 100.0,
                grid.open.len(),
            ));
            grids.push(grid);
        }
        let census = census_requested().then(|| census(&grids, &height));
        println!(
            "relief under sheets (L12e): {} remade sheets; a view leaves out a relief tile one covers a metre under it, with no open border {} ({LEVER}=drawn draws them all):",
            grids.len(),
            if table(lever.as_deref()) {
                "nearer its eye in the tile's directions (L12e's table, built a view: the lever's `table`)"
            } else {
                "between its eye and it (relief-cull: in the hull of the eye and the tile's square, asked of the open borders' grid)"
            }
        );
        for line in lines {
            println!("{line}");
        }
        for line in census.into_iter().flatten() {
            println!("{line}");
        }
        let cover = Self::of_grids(grids);
        let o = &cover.openings;
        println!(
            "relief under sheets (relief-cull): {} open border boxes on a grid of {} by {} cells of {:.0} m, {} listings",
            o.boxes.len(),
            o.across,
            o.down,
            o.cell / 100.0,
            o.listed.len()
        );
        let in_shadows = in_shadows(lever.as_deref());
        println!(
            "relief under sheets (L12g): the shadow cascades {} ({LEVER}=views draws them as before L12g: the remade sheets culled by the archive's sphere, every tile drawn)",
            if in_shadows {
                "cull a remade sheet by its own box, as the relief, and leave out a covered tile that no ray from the light can reach without crossing a sheet first (every border and keyed primitive towards the light kept clear)"
            } else {
                "draw as before"
            }
        );
        cover
    }
}

/// Whether [`CENSUS_LEVER`] asks for the census.
fn census_requested() -> bool {
    std::env::var(CENSUS_LEVER).is_ok_and(|v| {
        let v = v.trim();
        !(v.is_empty() || v == "0" || v.eq_ignore_ascii_case("off"))
    })
}

/// **Step 1's census**: for each sheet and each relief level, the tiles
/// whose square lies in the sheet's box, covered or kept and why; the
/// control is the tiles kept only by the sheet's border or a hole (they
/// would pass with those flags ignored): a sheet's edge that must stay.
fn census(grids: &[Grid], height: &dyn Fn(f64, f64) -> f64) -> Vec<String> {
    let mut out = vec![
        "relief under sheets census (L12e): sheet, level: tiles in its box, covered, kept by the border (control), by a hole or outside (control), keyed, by the clearance".to_owned(),
    ];
    for grid in grids {
        for level in 0..=COARSEST {
            let size = TileId {
                level,
                tx: 0,
                tz: 0,
            }
            .size();
            let x0 = (grid.origin[0] * CELL).div_euclid(size);
            let z0 = (grid.origin[1] * CELL).div_euclid(size);
            let x1 = ((grid.origin[0] + grid.across as i64) * CELL).div_euclid(size);
            let z1 = ((grid.origin[1] + grid.down as i64) * CELL).div_euclid(size);
            let mut counts = [0usize; 6];
            let mut example: [Option<TileId>; 2] = [None; 2];
            for tz in z0..=z1 {
                for tx in x0..=x1 {
                    let id = TileId { level, tx, tz };
                    let span = 1i64 << level;
                    let (cx, cz) = (tx * size / CELL, tz * size / CELL);
                    let width = (TERRAIN_SIDE as i64 - 1) * span;
                    if !grid.holds(cx, cz, cx + width, cz + width) {
                        continue;
                    }
                    counts[0] += 1;
                    let heights = terrain_tiles::heights(id, height);
                    let kind = if grid.covers_with(id, &heights, BORDER | OUTSIDE | KEYED) {
                        1
                    } else if grid.covers_with(id, &heights, OUTSIDE | KEYED) {
                        example[0].get_or_insert(id);
                        2
                    } else if grid.covers_with(id, &heights, KEYED) {
                        example[1].get_or_insert(id);
                        3
                    } else if grid.covers_with(id, &heights, 0) {
                        4
                    } else {
                        5
                    };
                    counts[kind] += 1;
                }
            }
            if counts[0] > 0 {
                let at = |id: Option<TileId>| {
                    id.map_or_else(String::new, |id| {
                        format!(
                            " (e.g. tile {},{} at {} m, {} m)",
                            id.tx,
                            id.tz,
                            id.tx * size / 100,
                            id.tz * size / 100
                        )
                    })
                };
                out.push(format!(
                    "  {} level {level}: {} in its box, {} covered, {} kept by its border{}, {} by a hole or outside{}, {} keyed, {} by the clearance",
                    grid.name,
                    counts[0],
                    counts[1],
                    counts[2],
                    at(example[0]),
                    counts[3],
                    at(example[1]),
                    counts[4],
                    counts[5],
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: f32 = 6400.0;

    /// A square sheet over `[0, 3 SIZE]²`, `n` quads a side, its border on
    /// the floor at `rim` and `top` inside, the quad `(hole, hole)` left
    /// out when given.
    fn dome(n: u32, rim: f32, top: f32, hole: Option<u32>) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
        let side = 3.0 * SIZE;
        let mut positions = Vec::new();
        for j in 0..=n {
            for i in 0..=n {
                let edge = i == 0 || j == 0 || i == n || j == n;
                positions.push([
                    side * i as f32 / n as f32,
                    if edge { rim } else { top },
                    side * j as f32 / n as f32,
                ]);
            }
        }
        let mut triangles = Vec::new();
        for j in 0..n {
            for i in 0..n {
                if hole == Some(i) && hole == Some(j) {
                    continue;
                }
                let a = j * (n + 1) + i;
                let (b, c, d) = (a + 1, a + n + 1, a + n + 2);
                triangles.push([a, c, b]);
                triangles.push([b, c, d]);
            }
        }
        (positions, triangles)
    }

    fn cover_of(positions: Vec<[f32; 3]>, triangles: &[[u32; 3]], keyed: bool) -> Cover {
        let parts = [Part {
            positions,
            levels: vec![Level {
                triangles,
                targets: None,
            }],
            keyed,
        }];
        Cover::of_grids(vec![grid_of("test", &parts, &|_, _| 0.0).expect("a grid")])
    }

    const MIDDLE: TileId = TileId {
        level: 0,
        tx: 1,
        tz: 1,
    };

    fn flat(y: f32) -> Vec<f32> {
        vec![y; TERRAIN_SIDE * TERRAIN_SIDE]
    }

    /// **Covered inside, kept at the edge, under a hole and too close**: a
    /// sheet 3 tiles a side, its border on the floor and 10 m over it
    /// inside, covers the middle tile; not a tile at its border, nor the
    /// middle tile under a hole, under a sheet only 0.5 m over it, or under
    /// a keyed one.
    #[test]
    fn a_tile_is_covered_only_wholly_under_a_sheet() {
        let memo = || Cell::new(None);
        let ground = flat(0.0);
        let (p, t) = dome(12, 0.0, 1000.0, None);
        let cover = cover_of(p, &t, false);
        assert_eq!(cover.grids[0].open.len(), 0, "a border on the floor seals");
        assert!(cover.covers(MIDDLE, &ground, &memo()));
        let edge = TileId {
            level: 0,
            tx: 0,
            tz: 1,
        };
        assert!(
            !cover.covers(edge, &ground, &memo()),
            "a tile at the border stays"
        );
        // Under a hole: the quad (6, 6) of 12. The control: with the border
        // and the winding ignored it would pass, the hole's rim 10 m up.
        let (p, t) = dome(12, 0.0, 1000.0, Some(6));
        let cover = cover_of(p, &t, false);
        let g = &cover.grids[0];
        assert!(g.covers_with(MIDDLE, &ground, KEYED));
        assert!(!g.covers_with(MIDDLE, &ground, KEYED | OUTSIDE));
        assert!(!g.covers_with(MIDDLE, &ground, KEYED | BORDER));
        assert!(
            !cover.covers(MIDDLE, &ground, &memo()),
            "a tile under a hole stays"
        );
        let (p, t) = dome(12, 0.0, 50.0, None);
        assert!(
            !cover_of(p, &t, false).covers(MIDDLE, &ground, &memo()),
            "half a metre is too close"
        );
        let (p, t) = dome(12, 0.0, 1000.0, None);
        assert!(
            !cover_of(p, &t, true).covers(MIDDLE, &ground, &memo()),
            "a keyed sheet covers nothing"
        );
        // A vertex at 9.5 m on the tile's edge reaches its whole strip; one
        // at 8.5 m inside clears the metre.
        let (p, t) = dome(12, 0.0, 1000.0, None);
        let cover = cover_of(p, &t, false);
        let mut raised = ground.clone();
        raised[TERRAIN_SIDE - 1] = 950.0;
        assert!(!cover.covers(MIDDLE, &raised, &memo()));
        let mut inner = ground;
        inner[8 * TERRAIN_SIDE + 8] = 850.0;
        assert!(
            cover.covers(MIDDLE, &inner, &memo()),
            "8.5 m under 10 m clears a metre"
        );
    }

    /// **An open border nearer the eye keeps a tile; a sealed one does
    /// not**: the same sheet with its border 5 m off the floor is seen
    /// under from outside (the eye beyond its border, the tile behind it),
    /// but not from above its middle, where no open border lies between.
    /// An eye under the sheet leaves nothing out.
    #[test]
    fn a_view_leaves_out_what_no_open_border_lets_it_see() {
        let ground = flat(0.0);
        let memo = || Cell::new(None);
        let (p, t) = dome(12, 500.0, 1000.0, None);
        let cover = cover_of(p, &t, false);
        assert_eq!(
            cover.grids[0].open.len(),
            48,
            "every border edge stands 5 m up"
        );
        let middle = 1.5 * f64::from(SIZE);
        let (p, t) = dome(12, 0.0, 1000.0, None);
        let sealed = cover_of(p, &t, false);
        // relief-cull: the hull's and L12e's table's verdicts alike here.
        for table in [false, true] {
            let above = cover.sight_by([middle, 3000.0, middle], table);
            assert!(
                above.hides(MIDDLE, &ground, &memo()),
                "from above the middle"
            );
            assert_eq!(
                above.counts(),
                (1, 1, u32::from(!table)),
                "the clearance alone, by the hull"
            );
            let outside = cover.sight_by([-20_000.0, 300.0, middle], table);
            assert!(
                !outside.hides(MIDDLE, &ground, &memo()),
                "from outside, past the open border"
            );
            let beyond = cover.sight_by([-20_000.0, 300.0, -20_000.0], table);
            let corner = TileId {
                level: 0,
                tx: 2,
                tz: 2,
            };
            assert!(!beyond.hides(corner, &ground, &memo()));
            // The same eye outside a sealed sheet: hidden.
            assert!(sealed.sight_by([-20_000.0, 300.0, middle], table).hides(
                MIDDLE,
                &ground,
                &memo()
            ));
            // An eye under the sheet, 5 m up under its 10 m.
            let under = sealed.sight_by([middle, 500.0, middle], table);
            assert!(!under.hides(MIDDLE, &ground, &memo()));
            assert_eq!(under.counts(), (0, 0, 0), "nothing judged");
        }
    }

    /// **Two parts meet with no border between them** once welded.
    #[test]
    fn two_parts_meet_with_no_border_between_them() {
        let (p, t) = dome(12, 0.0, 1000.0, None);
        let half = t.len() / 2;
        let parts = [
            Part {
                positions: p.clone(),
                levels: vec![Level {
                    triangles: &t[..half],
                    targets: None,
                }],
                keyed: false,
            },
            Part {
                positions: p,
                levels: vec![Level {
                    triangles: &t[half..],
                    targets: None,
                }],
                keyed: false,
            },
        ];
        let g = grid_of("two", &parts, &|_, _| 0.0).expect("a grid");
        assert_eq!(g.border_edges, 48, "only the outer border: 4 sides of 12");
        assert!(g.covers_with(MIDDLE, &flat(0.0), BORDER | OUTSIDE | KEYED));
    }

    /// **The morph is swept**: a border vertex that morphs inward marks the
    /// cells it sweeps, and its edges are open.
    #[test]
    fn a_morphing_border_marks_what_it_sweeps() {
        let p = vec![
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [0.0, 0.0, 4000.0],
            [2000.0, 0.0, 2000.0],
        ];
        let t = [[0u32, 2, 1]];
        let targets = [0u32, 1, 3, 3];
        let parts = [Part {
            positions: p,
            levels: vec![
                Level {
                    triangles: &t,
                    targets: Some(&targets),
                },
                Level {
                    triangles: &t,
                    targets: None,
                },
            ],
            keyed: false,
        }];
        let g = grid_of("morph", &parts, &|_, _| 0.0).expect("a grid");
        assert!(g.border_morphing > 0);
        assert_eq!(g.open.len(), 2, "the two edges at the moving vertex");
        let i = g.index(1, 8).expect("in the grid");
        assert!(g.flags[i] & BORDER != 0, "a cell the moving edge sweeps");
    }

    #[test]
    fn the_lever_draws_them_only_when_it_says_drawn() {
        assert!(requested(None));
        assert!(requested(Some("")));
        assert!(requested(Some("on")));
        assert!(!requested(Some("drawn")));
        assert!(!requested(Some(" OFF ")));
        assert!(!requested(Some("0")));
        // L12g: `views` keeps L12e's views and the cascades' old passes.
        assert!(requested(Some("views")));
        // relief-cull: `table` leaves them out, by L12e's table.
        assert!(requested(Some("table")) && in_shadows(Some("table")));
        assert!(table(Some(" Table ")) && !table(None) && !table(Some("on")));
        assert!(in_shadows(None));
        assert!(in_shadows(Some("on")));
        assert!(!in_shadows(Some(" Views ")));
        assert!(!in_shadows(Some("drawn")));
        assert!(in_shadows(Some("control")) && control(Some("control")));
        assert!(!control(None) && !control(Some("on")));
    }

    /// The light's travel down and towards `+x`, rising `rise` a unit of
    /// plan (from the tile towards the light, `-x`).
    fn light(rise: f64) -> [f64; 3] {
        let n = (1.0 + rise * rise).sqrt();
        [1.0 / n, -rise / n, 0.0]
    }

    /// **A cascade leaves out a tile the sheet over it shadows already,
    /// and keeps one a ray from the light can reach under a border**: the
    /// middle tile of a sheet 10 m over the floor, its border 5 m up (open)
    /// or on the floor (sealed), lit from `-x` across 64 m of sheet. A high
    /// light's rays from the tile cross the sheet before they reach the
    /// border's height; a low one's (a rise of 0.05) pass under the open
    /// border, and under the sealed one too where the floor beyond rises;
    /// overhead, the border is never towards the light. A tile whose way to
    /// the light leaves the cascade's box, a light below the horizon, and a
    /// tile the sheet does not cover stay.
    #[test]
    fn a_cascade_leaves_out_what_the_sheet_already_shadows() {
        let ground = flat(0.0);
        let memo = || Cell::new(None);
        let far = -1.0e9;
        let (p, t) = dome(12, 500.0, 1000.0, None);
        let open = cover_of(p, &t, false);
        assert_eq!(open.grids[0].borders.len(), 48);
        assert_eq!(open.grids[0].top, 1000.0);
        let high = open.shade(light(1.0)).expect("a light from above");
        assert!(high.hides(MIDDLE, &ground, &memo(), far), "a high light");
        drop(high);
        let low = open.shade(light(0.05)).expect("a low light");
        assert!(
            !low.hides(MIDDLE, &ground, &memo(), far),
            "the control: a low light passes under the open border"
        );
        drop(low);
        let overhead = open.shade([0.0, -1.0, 0.0]).expect("overhead");
        assert!(overhead.hides(MIDDLE, &ground, &memo(), far));
        drop(overhead);
        assert!(open.shade(light(0.001)).is_none(), "too low to bound");
        assert!(open.shade([0.0, 1.0, 0.0]).is_none(), "from below");
        // The cascade's box starts just short of the tile on the light's
        // side: its way to the light leaves it.
        let high = open.shade(light(1.0)).expect("a light from above");
        let travel = light(1.0);
        let at = travel[0] * 1.5 * f64::from(SIZE);
        assert!(!high.hides(MIDDLE, &ground, &memo(), at - 2_000.0));
        assert!(high.hides(MIDDLE, &ground, &memo(), at - 200_000.0));
        let edge = TileId {
            level: 0,
            tx: 0,
            tz: 1,
        };
        assert!(!high.hides(edge, &ground, &memo(), far), "not covered");
        drop(high);
        // Sealed on the floor: a low light still reaches no border higher
        // than the tile; with the tile sunk 4 m, its rays rise only 3.2 m
        // by the border 64 m on and pass under it.
        let (p, t) = dome(12, 0.0, 1000.0, None);
        let sealed = cover_of(p, &t, false);
        let low = sealed.shade(light(0.05)).expect("a low light");
        assert!(low.hides(MIDDLE, &ground, &memo(), far));
        assert!(!low.hides(MIDDLE, &flat(-400.0), &memo(), far));
        drop(low);
        // A keyed sheet covers nothing.
        let (p, t) = dome(12, 0.0, 1000.0, None);
        let keyed = cover_of(p, &t, true);
        assert_eq!(
            keyed.grids[0].borders.len(),
            49,
            "the 48 edges and the keyed part"
        );
        assert!(
            !keyed
                .shade(light(1.0))
                .expect("lit")
                .hides(MIDDLE, &ground, &memo(), far)
        );
    }

    /// **The gap is read where the relief turns**: an edge 1 m above a
    /// relief that dips to -1 m at one lattice vertex reads 2 m there; at
    /// a level whose lattice skips that vertex, 1 m.
    #[test]
    fn the_seal_reads_the_relief_at_each_level() {
        let dip = |x: f64, z: f64| if x == 800.0 && z == 0.0 { -100.0 } else { 0.0 };
        let mut held = HashMap::new();
        let gap = edge_gap([0.0, 100.0, 0.0], [1600.0, 100.0, 0.0], 0, &dip, &mut held);
        assert!((gap - 200.0).abs() < 1e-3, "{gap}");
        let gap = edge_gap([0.0, 100.0, 0.0], [1600.0, 100.0, 0.0], 2, &dip, &mut held);
        assert!((gap - 100.0).abs() < 1e-3, "{gap}");
    }

    #[test]
    fn an_edge_strip_takes_its_whole_edge() {
        let mut h = flat(0.0);
        h[10] = 500.0; // row 0, column 10
        let d = drawn_highest(&h);
        let cells = TERRAIN_SIDE - 1;
        assert_eq!(d[0], 500.0, "the strip's first cell");
        assert_eq!(d[cells - 1], 500.0);
        assert_eq!(d[5 * cells + 5], 0.0, "an inner cell keeps its own corners");
    }

    /// **The hull of an eye and a square**: the square alone with the eye
    /// in it; otherwise anticlockwise, the eye one of its corners, every
    /// corner of the square inside it, and its area the square's and the
    /// triangles the eye adds.
    #[test]
    fn the_hull_holds_the_eye_and_the_square() {
        let square = [0.0, 100.0, 0.0, 100.0];
        let (hull, n) = hull_of([50.0, 50.0], square);
        assert_eq!(n, 4, "the eye inside: the square");
        assert_eq!(
            &hull[..4],
            &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]
        );
        let area = |h: &[[f64; 2]]| {
            (0..h.len())
                .map(|k| {
                    let (a, b) = (h[k], h[(k + 1) % h.len()]);
                    a[0] * b[1] - b[0] * a[1]
                })
                .sum::<f64>()
                / 2.0
        };
        // Beside a side: one triangle on it, five corners.
        let (hull, n) = hull_of([50.0, -100.0], square);
        assert_eq!(n, 5, "{:?}", &hull[..n]);
        assert!((area(&hull[..n]) - (10_000.0 + 5_000.0)).abs() < 1e-6);
        // Off a corner: the corner itself falls inside, four corners.
        let (hull, n) = hull_of([-100.0, -100.0], square);
        assert_eq!(n, 4, "{:?}", &hull[..n]);
        assert!((area(&hull[..n]) - (10_000.0 + 2.0 * 5_000.0)).abs() < 1e-6);
        let (hull, n) = hull_of([-100.0, 50.0], square);
        assert!(hull[..n].contains(&[-100.0, 50.0]));
        assert!(area(&hull[..n]) > 0.0, "anticlockwise");
        for corner in [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]] {
            let b = [corner[0], corner[0], corner[1], corner[1]];
            assert!(box_meets(&b, &hull[..n]), "{corner:?}");
        }
        // A box beyond the square, behind it from the eye, and one off the
        // eye's side: neither meets it.
        assert!(!box_meets(&[150.0, 160.0, 40.0, 60.0], &hull[..n]));
        assert!(!box_meets(&[-100.0, -90.0, -10.0, 20.0], &hull[..n]));
        // One across the hull's slant edge from the eye to (0, 0).
        assert!(box_meets(&[-55.0, -45.0, 20.0, 30.0], &hull[..n]));
        assert!(!box_meets(&[-55.0, -45.0, 0.0, 20.0], &hull[..n]));
    }

    /// A small, repeatable random stream (xorshift64*).
    struct Stream(u64);

    impl Stream {
        fn next(&mut self) -> f64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// A grid holding only open border boxes (what the views read).
    fn grid_with_open(open: Vec<PlanBox>) -> Grid {
        Grid {
            name: "open".to_owned(),
            origin: [0, 0],
            across: 1,
            down: 1,
            low: vec![f32::INFINITY],
            high: vec![f32::NEG_INFINITY],
            flags: vec![0],
            open,
            borders: Vec::new(),
            top: 0.0,
            border_edges: 0,
            gaps: [0; 5],
            widest: 0.0,
            border_morphing: 0,
        }
    }

    /// **The grid asks what every box would**, and **the hull leaves out
    /// every square the table did**: random open borders (short edges in
    /// rings, as a crater's, and long ones), random eyes and squares, the
    /// grid's answer against every box's, and L12e's table's verdict
    /// against the hull's. The control: the hull keeps some squares (a
    /// border lies between) and leaves out some the table kept.
    #[test]
    fn the_grid_answers_as_every_box_and_the_hull_as_the_table_or_more() {
        let mut r = Stream(0x5eed_1234_abcd_0001);
        let across = 400_000.0; // 4 km
        let mut open: Vec<PlanBox> = Vec::new();
        for _ in 0..12 {
            // A ring of short edges round a centre, 50-150 m across.
            let (cx, cz) = (r.next() * across, r.next() * across);
            let radius = 5_000.0 + r.next() * 10_000.0;
            let edges = 24 + (r.next() * 40.0) as usize;
            for k in 0..edges {
                let a = std::f64::consts::TAU * k as f64 / edges as f64;
                let b = std::f64::consts::TAU * (k + 1) as f64 / edges as f64;
                let (x0, z0) = (cx + radius * a.cos(), cz + radius * a.sin());
                let (x1, z1) = (cx + radius * b.cos(), cz + radius * b.sin());
                open.push([
                    x0.min(x1) as f32,
                    x0.max(x1) as f32,
                    z0.min(z1) as f32,
                    z0.max(z1) as f32,
                ]);
            }
        }
        for _ in 0..30 {
            // Longer edges, up to 400 m.
            let (x, z) = (r.next() * across, r.next() * across);
            let (w, d) = (r.next() * 40_000.0, r.next() * 2_000.0);
            open.push([x as f32, (x + w) as f32, z as f32, (z + d) as f32]);
        }
        let cover = Cover::of_grids(vec![grid_with_open(open)]);
        let o = &cover.openings;
        assert!(o.across > 50 && o.down > 50, "{} by {}", o.across, o.down);
        let (mut kept, mut both, mut more) = (0, 0, 0);
        let (mut clear_exact, mut clear_capped, mut inside) = (0, 0, 0);
        for _ in 0..4_000 {
            let eye = [
                -50_000.0 + r.next() * (across + 100_000.0),
                1_000.0,
                -50_000.0 + r.next() * (across + 100_000.0),
            ];
            let sight = cover.sight_by(eye, true);
            let nearest = sight.table.as_ref().expect("the table");
            // The eye's clearance against every box's distance: exact
            // within the cap, at least the cap past it.
            let plan = [eye[0], eye[2]];
            let truth = o
                .boxes
                .iter()
                .map(|b| {
                    let dx = (b[0] - plan[0]).max(plan[0] - b[1]).max(0.0);
                    let dz = (b[2] - plan[1]).max(plan[1] - b[3]).max(0.0);
                    dx.hypot(dz)
                })
                .fold(f64::INFINITY, f64::min);
            for cap in [CLEARANCE_CAP, 20_000.0] {
                let c = o.clearance(plan, cap);
                if truth < cap {
                    assert!((c - truth).abs() < 1e-6, "eye {eye:?}: {c} against {truth}");
                    clear_exact += 1;
                } else {
                    assert!(
                        c >= cap && c <= truth + 1e-6,
                        "eye {eye:?}: {c} against {truth}"
                    );
                    clear_capped += 1;
                }
            }
            let clear = o.clearance(plan, CLEARANCE_CAP);
            for _ in 0..8 {
                let size = 6_400.0 * f64::from(1u32 << (r.next() * 4.0) as u32);
                let (x0, z0) = (r.next() * across, r.next() * across);
                let square = [x0, x0 + size, z0, z0 + size];
                let (hull, n) = hull_of(plan, square);
                let met = o.meet(&hull[..n]);
                let dx = (square[0] - plan[0]).abs().max((square[1] - plan[0]).abs());
                let dz = (square[2] - plan[1]).abs().max((square[3] - plan[1]).abs());
                if dx * dx + dz * dz < clear * clear {
                    assert!(
                        !met,
                        "inside the clear disc: eye {eye:?}, square {square:?}"
                    );
                    inside += 1;
                }
                assert_eq!(
                    met,
                    o.boxes.iter().any(|b| box_meets(b, &hull[..n])),
                    "the grid against every box: eye {eye:?}, square {square:?}"
                );
                let (runs, _, far) = spanned(sight.eye, square);
                let by_table = runs
                    .into_iter()
                    .all(|(a, b)| nearest[a..=b].iter().all(|v| f64::from(*v) > far));
                assert!(
                    !by_table || !met,
                    "the table left out what the hull keeps: eye {eye:?}, square {square:?}"
                );
                match (by_table, met) {
                    (_, true) => kept += 1,
                    (true, false) => both += 1,
                    (false, false) => more += 1,
                }
            }
        }
        println!(
            "kept {kept}, left out by both {both}, by the hull alone {more}; clearances exact {clear_exact}, capped {clear_capped}; squares in the clear disc {inside}"
        );
        assert!(
            kept > 1_000 && both > 1_000 && more > 100,
            "{kept} {both} {more}"
        );
        assert!(clear_exact > 1_000 && clear_capped > 100 && inside > 10);
    }

    /// The angular table wraps through `+x` (angle 0, bins 0 and the last).
    #[test]
    fn a_box_across_east_spans_both_ends() {
        let (runs, near, _) = spanned([0.0, 0.0], [100.0, 200.0, -50.0, 50.0]);
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert!((near - 100.0).abs() < 1e-9);
        let (runs, near, _) = spanned([0.0, 0.0], [-10.0, 10.0, -10.0, 10.0]);
        assert_eq!((runs, near), (vec![(0, BINS - 1)], 0.0));
    }
}
