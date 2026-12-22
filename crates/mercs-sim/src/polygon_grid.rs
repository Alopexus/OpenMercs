//! **An index inside a large scenery target's polygons**, so a segment tests
//! only the polygons near it rather than all of them.
//!
//! The remade terrain sheets reach the simulation as kind-5 targets of up to
//! 4,096 triangles each (`mercs_app::sheet_collision`'s chunks: their size is
//! part of the collision, since an AI's avoidance probe steers by a chunk's
//! box, and stays as it is). A segment that passes a chunk's sphere and box
//! was then tested against every triangle in it: by mcc2scn1's canyon wall,
//! about 0.9 ms of the GTX 960's simulation step (fixes-35, `batch35c`).
//!
//! **The cells are split by height too** (fixes-36). A grid in plan alone
//! left a 239 m cliff's triangles stacked over one plan strip, so a cell by
//! the face held most of the stack and the index saved only 0.57 of the
//! 0.9 ms. The cells are sized from the target's whole extent, about a cube
//! each; a flat sheet keeps one layer and the plan grid it had.
//!
//! **The answer is the brute-force scan's, exactly.** Each polygon is filed in
//! every cell its box (grown by [`MARGIN`]) touches; a segment gathers the
//! polygons of the cells (grown alike) it passes through, and they are handed
//! back **in their own order**, each once. Every polygon the segment meets is
//! among them (where the segment meets a triangle, that point lies in the
//! triangle's box, in a cell it is filed in), the others cannot be met, and
//! the caller tests the candidates with the same arithmetic in the same
//! order, so the nearest hit and the tie between two at one distance (the
//! first in order) are the scan's.
use mercs_maths::Maths;
use std::collections::BTreeMap;

use crate::movement::Vector3;

/// How far (archive units) a polygon's box and a cell are grown, so rounding
/// at a cell's edge cannot drop a polygon the segment meets.
pub const MARGIN: f32 = 2.0;

/// The fewest polygons a target needs for an index to be worth building.
pub const INDEX_FROM: usize = 64;

/// About how many polygons a cell is sized for.
const PER_CELL: usize = 8;

/// The most cells a side.
const MOST_A_SIDE: usize = 64;

/// One target's polygons filed in a grid over their extent.
#[derive(Debug, Clone, PartialEq)]
pub struct PolygonGrid {
    /// How many polygons the target has: an index is used only on the slice
    /// it was built from.
    pub count: usize,
    min_x: f32,
    min_y: f32,
    min_z: f32,
    cell_x: f32,
    cell_y: f32,
    cell_z: f32,
    columns: usize,
    layers: usize,
    rows: usize,
    /// Each cell's polygons, their offsets in the target's slice, ascending;
    /// a cell at `(row * columns + column) * layers + layer`.
    cells: Vec<Vec<u32>>,
}

impl PolygonGrid {
    /// File `polygons` (one target's) in a grid over their extent.
    #[must_use]
    pub fn new(polygons: &[[Vector3; 3]]) -> Self {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for corner in polygons.iter().flatten() {
            for (axis, value) in [corner.x, corner.y, corner.z].into_iter().enumerate() {
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
        }
        if min.iter().any(|m| !m.is_finite()) {
            (min, max) = ([0.0; 3], [1.0; 3]);
        }
        let width = (max[0] - min[0]).max(1.0);
        let height = (max[1] - min[1]).max(1.0);
        let depth = (max[2] - min[2]).max(1.0);
        let wanted = (polygons.len() / PER_CELL).max(1) as f32;
        // The layers first, from a cube cell's edge; the rest of the cells
        // shared over the plan as a grid in plan alone would share them all,
        // so a sheet less tall than one cell keeps exactly the plan grid.
        let edge = (width * height * depth / wanted).cube_root();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let layers = ((height / edge).round() as usize).clamp(1, MOST_A_SIDE);
        #[allow(clippy::cast_precision_loss)]
        let in_plan = (wanted / layers as f32).max(1.0);
        let across = (in_plan * width / depth).sqrt();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let columns = (across.round() as usize).clamp(1, MOST_A_SIDE);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rows = ((in_plan / columns as f32).round() as usize).clamp(1, MOST_A_SIDE);
        let mut grid = Self {
            count: polygons.len(),
            min_x: min[0],
            min_y: min[1],
            min_z: min[2],
            cell_x: width / columns as f32,
            cell_y: height / layers as f32,
            cell_z: depth / rows as f32,
            columns,
            layers,
            rows,
            cells: vec![Vec::new(); columns * layers * rows],
        };
        for (offset, polygon) in polygons.iter().enumerate() {
            let lo = |axis: fn(&Vector3) -> f32| {
                polygon.iter().map(axis).fold(f32::INFINITY, f32::min) - MARGIN
            };
            let hi = |axis: fn(&Vector3) -> f32| {
                polygon.iter().map(axis).fold(f32::NEG_INFINITY, f32::max) + MARGIN
            };
            let (c0, c1) = grid.columns_over(lo(|c| c.x), hi(|c| c.x));
            let (l0, l1) = grid.layers_over(lo(|c| c.y), hi(|c| c.y));
            let (r0, r1) = grid.rows_over(lo(|c| c.z), hi(|c| c.z));
            for row in r0..=r1 {
                for column in c0..=c1 {
                    let base = (row * grid.columns + column) * grid.layers;
                    for layer in l0..=l1 {
                        #[allow(clippy::cast_possible_truncation)]
                        grid.cells[base + layer].push(offset as u32);
                    }
                }
            }
        }
        grid
    }

    fn columns_over(&self, lo: f32, hi: f32) -> (usize, usize) {
        Self::span(lo, hi, self.min_x, self.cell_x, self.columns)
    }

    fn layers_over(&self, lo: f32, hi: f32) -> (usize, usize) {
        Self::span(lo, hi, self.min_y, self.cell_y, self.layers)
    }

    fn rows_over(&self, lo: f32, hi: f32) -> (usize, usize) {
        Self::span(lo, hi, self.min_z, self.cell_z, self.rows)
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn span(lo: f32, hi: f32, min: f32, cell: f32, count: usize) -> (usize, usize) {
        let last = (count - 1) as f32;
        let first = ((lo - min) / cell).floor().clamp(0.0, last) as usize;
        let end = ((hi - min) / cell).floor().clamp(0.0, last) as usize;
        (first, end.max(first))
    }

    /// The strip of cell `index` along one axis, grown by [`MARGIN`]; the
    /// first and last reach to every side, so a segment beyond the grid's
    /// edge still finds the polygons filed at it.
    #[allow(clippy::cast_precision_loss)]
    fn strip(index: usize, min: f32, cell: f32, count: usize) -> (f32, f32) {
        let lo = if index == 0 {
            f32::NEG_INFINITY
        } else {
            min + index as f32 * cell - MARGIN
        };
        let hi = if index + 1 == count {
            f32::INFINITY
        } else {
            min + (index + 1) as f32 * cell + MARGIN
        };
        (lo, hi)
    }

    /// The part `t0`..`t1` of a segment (starting at `start`, moving `delta`
    /// along one axis) inside the strip `lo`..`hi`, if any.
    fn clip(
        start: f32,
        delta: f32,
        (lo, hi): (f32, f32),
        (t0, t1): (f32, f32),
    ) -> Option<(f32, f32)> {
        if delta == 0.0 {
            return (start >= lo && start <= hi).then_some((t0, t1));
        }
        let (a, b) = ((lo - start) / delta, (hi - start) / delta);
        let (s0, s1) = (a.min(b).max(t0), a.max(b).min(t1));
        (s0 <= s1).then_some((s0, s1))
    }

    /// **The polygons the segment `from`..`to` could meet**: the offsets
    /// (into the target's slice) of every polygon filed in a cell, grown by
    /// [`MARGIN`], the segment passes through; ascending, each once.
    #[must_use]
    pub fn candidates(&self, from: Vector3, to: Vector3) -> Vec<u32> {
        let mut out = Vec::new();
        self.candidates_into(from, to, &mut out);
        out
    }

    /// [`Self::candidates`] into `out` (cleared first), so a caller can keep
    /// one buffer: the polygons of the cells [`Self::walk`] visits. One
    /// cell's list is already ascending, each once.
    pub fn candidates_into(&self, from: Vector3, to: Vector3, out: &mut Vec<u32>) {
        out.clear();
        let mut cells = 0usize;
        self.walk(from, to, |_, cell| {
            out.extend_from_slice(&self.cells[cell]);
            cells += 1;
        });
        if cells > 1 {
            out.sort_unstable();
            out.dedup();
        }
    }

    /// **The cells the segment `from`..`to` passes through, with where it
    /// enters each**: into `out` (cleared first), `(entry, cell)`, the entry
    /// a fraction of the segment (0 at `from`, 1 at `to`) where it enters the
    /// cell grown by [`MARGIN`], in no promised order. Where the segment
    /// meets a polygon, the point lies in a cell the polygon is filed in, and
    /// no nearer than where the segment enters that cell (where a strip's
    /// edge sets the entry, the margin nearer still, far beyond rounding): so
    /// a caller that visits the cells by entry may stop once it holds a hit
    /// nearer than the next cell's entry.
    pub fn cells_along(&self, from: Vector3, to: Vector3, out: &mut Vec<(f32, u32)>) {
        out.clear();
        #[allow(clippy::cast_possible_truncation)]
        self.walk(from, to, |entry, cell| out.push((entry, cell as u32)));
    }

    /// The polygons filed in `cell` (from [`Self::cells_along`]), their
    /// offsets in the target's slice, ascending.
    #[must_use]
    pub fn cell(&self, cell: u32) -> &[u32] {
        &self.cells[cell as usize]
    }

    /// Row by row: the part of the segment inside the row's strip in `z`;
    /// within it, column by column, the part inside the column's strip in
    /// `x`; within that, layer by layer over the layers it spans in `y`, the
    /// part inside the layer's strip; each strip grown by [`MARGIN`]. A long
    /// ray takes the cells along it, not every cell of its box. `visit` is
    /// handed each cell met and where the segment enters it.
    fn walk(&self, from: Vector3, to: Vector3, mut visit: impl FnMut(f32, usize)) {
        let (r0, r1) = self.rows_over(from.z.min(to.z) - MARGIN, from.z.max(to.z) + MARGIN);
        let (dx, dy, dz) = (to.x - from.x, to.y - from.y, to.z - from.z);
        for row in r0..=r1 {
            let strip = Self::strip(row, self.min_z, self.cell_z, self.rows);
            let Some((t0, t1)) = Self::clip(from.z, dz, strip, (0.0, 1.0)) else {
                continue;
            };
            let (xa, xb) = (from.x + dx * t0, from.x + dx * t1);
            let (c0, c1) = self.columns_over(xa.min(xb) - MARGIN, xa.max(xb) + MARGIN);
            for column in c0..=c1 {
                let strip = Self::strip(column, self.min_x, self.cell_x, self.columns);
                let Some((u0, u1)) = Self::clip(from.x, dx, strip, (t0, t1)) else {
                    continue;
                };
                let (ya, yb) = (from.y + dy * u0, from.y + dy * u1);
                let (l0, l1) = self.layers_over(ya.min(yb) - MARGIN, ya.max(yb) + MARGIN);
                let base = (row * self.columns + column) * self.layers;
                for layer in l0..=l1 {
                    let strip = Self::strip(layer, self.min_y, self.cell_y, self.layers);
                    if let Some((entry, _)) = Self::clip(from.y, dy, strip, (u0, u1)) {
                        visit(entry, base + layer);
                    }
                }
            }
        }
    }
}

/// Whether the segment touches the box (a slab clip; a segment with no
/// length is a point).
#[cfg(test)]
fn meets_box(from: Vector3, to: Vector3, lo: Vector3, hi: Vector3) -> bool {
    let (mut enter, mut leave) = (0.0f32, 1.0f32);
    for (start, delta, lo, hi) in [
        (from.x, to.x - from.x, lo.x, hi.x),
        (from.y, to.y - from.y, lo.y, hi.y),
        (from.z, to.z - from.z, lo.z, hi.z),
    ] {
        if delta == 0.0 {
            if start < lo || start > hi {
                return false;
            }
            continue;
        }
        let (a, b) = ((lo - start) / delta, (hi - start) / delta);
        let (near, far) = if a <= b { (a, b) } else { (b, a) };
        enter = enter.max(near);
        leave = leave.min(far);
        if enter > leave {
            return false;
        }
    }
    true
}

/// The indexes of a mission's large scenery targets, by where their
/// polygons start in the scenery's polygon array (`Target::polygons`).
pub type PolygonGrids = BTreeMap<u32, PolygonGrid>;

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// A rough sheet of triangles over 4,000 x 3,000 units, heights rolling,
    /// and a cliff standing across it, 2,500 units tall and finely cut, its
    /// face wavering: what a chunk of a remade sheet by a canyon wall is.
    fn sheet() -> Vec<[Vector3; 3]> {
        let mut out = Vec::new();
        let h = |i: f32, j: f32| {
            300.0 * (i * 0.37).sin() * (j * 0.23).cos() + 40.0 * (i * 1.7 + j).sin()
        };
        for j in 0..30 {
            for i in 0..40 {
                let (x, z) = (i as f32 * 100.0, j as f32 * 100.0);
                let (fi, fj) = (i as f32, j as f32);
                let a = v(x, h(fi, fj), z);
                let b = v(x + 100.0, h(fi + 1.0, fj), z);
                let c = v(x + 100.0, h(fi + 1.0, fj + 1.0), z + 100.0);
                let d = v(x, h(fi, fj + 1.0), z + 100.0);
                out.push([a, c, b]);
                out.push([a, d, c]);
            }
        }
        let face = |i: f32, k: f32| {
            v(
                i * 100.0,
                -500.0 + k * 125.0,
                1500.0 + 30.0 * (i * 0.9 + k * 0.6).sin(),
            )
        };
        for k in 0..20 {
            for i in 0..40 {
                let (fi, fk) = (i as f32, k as f32);
                let (a, b) = (face(fi, fk), face(fi + 1.0, fk));
                let (c, d) = (face(fi + 1.0, fk + 1.0), face(fi, fk + 1.0));
                out.push([a, b, c]);
                out.push([a, c, d]);
            }
        }
        out
    }

    /// The box of a polygon, as the grid files it before the margin.
    fn bounds(polygon: &[Vector3; 3]) -> (Vector3, Vector3) {
        let lo = |axis: fn(&Vector3) -> f32| polygon.iter().map(axis).fold(f32::INFINITY, f32::min);
        let hi =
            |axis: fn(&Vector3) -> f32| polygon.iter().map(axis).fold(f32::NEG_INFINITY, f32::max);
        (
            v(lo(|c| c.x), lo(|c| c.y), lo(|c| c.z)),
            v(hi(|c| c.x), hi(|c| c.y), hi(|c| c.z)),
        )
    }

    /// Every polygon whose box a segment touches (the most a segment meeting
    /// the polygon can need) is a candidate, for thousands of segments of
    /// every kind: across, along an edge, through a corner, straight up and
    /// down, level along the cliff, from far outside.
    #[test]
    fn every_polygon_a_segment_reaches_is_a_candidate() {
        let polygons = sheet();
        let grid = PolygonGrid::new(&polygons);
        assert!(
            grid.columns > 1 && grid.rows > 1 && grid.layers > 1,
            "{grid:?}"
        );
        let mut seed = 0x2545_f491_u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % 10_000) as f32 / 10_000.0
        };
        let mut segments = Vec::new();
        for _ in 0..4_000 {
            let from = v(
                -1_000.0 + 6_000.0 * next(),
                -1_000.0 + 4_000.0 * next(),
                -1_000.0 + 5_000.0 * next(),
            );
            let to = v(
                -1_000.0 + 6_000.0 * next(),
                -1_000.0 + 4_000.0 * next(),
                -1_000.0 + 5_000.0 * next(),
            );
            segments.push((from, to));
        }
        for i in 0..41 {
            let x = i as f32 * 100.0;
            // along a grid line of the sheet, straight down through a corner,
            // level along the cliff's foot and across its face
            segments.push((v(x, 1_000.0, -200.0), v(x, -500.0, 3_200.0)));
            segments.push((v(x, 1_000.0, 1_500.0), v(x, -1_000.0, 1_500.0)));
            segments.push((
                v(-200.0, -500.0 + x * 0.6, 1_510.0),
                v(4_200.0, -500.0 + x * 0.6, 1_490.0),
            ));
            segments.push((v(x, x * 0.5, 1_400.0), v(x + 3.0, x * 0.5, 1_600.0)));
        }
        for (from, to) in segments {
            let candidates = grid.candidates(from, to);
            assert!(
                candidates.windows(2).all(|w| w[0] < w[1]),
                "ascending and each once"
            );
            for (offset, polygon) in polygons.iter().enumerate() {
                let (lo, hi) = bounds(polygon);
                if meets_box(from, to, lo, hi) {
                    #[allow(clippy::cast_possible_truncation)]
                    let offset = offset as u32;
                    assert!(
                        candidates.binary_search(&offset).is_ok(),
                        "{from:?} {to:?} misses {offset}"
                    );
                }
            }
        }
    }

    /// **The point of the layers**: a short level segment across the cliff's
    /// face meets only the part of its stack near it, not the whole stack a
    /// cell in plan holds (what the same segment stretched over the cliff's
    /// whole height gathers: every layer of the same cells in plan).
    #[test]
    fn a_short_segment_across_a_cliff_takes_a_part_of_its_stack() {
        let polygons = sheet();
        let grid = PolygonGrid::new(&polygons);
        let short = grid.candidates(v(2_050.0, 700.0, 1_400.0), v(2_050.0, 700.0, 1_600.0));
        let stack = grid.candidates(v(2_050.0, -1_000.0, 1_400.0), v(2_050.0, 3_000.0, 1_600.0));
        assert!(grid.layers > 3, "{grid:?}");
        assert!(
            short.len() * 3 < stack.len(),
            "{} candidates of a stack of {}",
            short.len(),
            stack.len()
        );
    }

    /// **A flat sheet keeps one layer and the plan grid it had** before the
    /// layers (the columns and rows of a grid in plan alone).
    #[test]
    fn a_flat_sheet_keeps_one_layer_and_its_plan_grid() {
        let mut polygons = Vec::new();
        for j in 0..30 {
            for i in 0..40 {
                let (x, z) = (i as f32 * 100.0, j as f32 * 100.0);
                let y = 20.0 * (i as f32 * 0.7).sin();
                polygons.push([v(x, y, z), v(x, y, z + 100.0), v(x + 100.0, y, z + 100.0)]);
                polygons.push([v(x, y, z), v(x + 100.0, y, z + 100.0), v(x + 100.0, y, z)]);
            }
        }
        let grid = PolygonGrid::new(&polygons);
        let wanted = (polygons.len() / PER_CELL) as f32;
        let columns = ((wanted * 4_000.0 / 3_000.0).sqrt().round() as usize).clamp(1, MOST_A_SIDE);
        let rows = ((wanted / columns as f32).round() as usize).clamp(1, MOST_A_SIDE);
        assert_eq!((grid.layers, grid.columns, grid.rows), (1, columns, rows));
    }

    /// **The answer is the scan's**: for thousands of segments through a
    /// sheet's target (the polygons placed after others in the array, as a
    /// chunk's are), the indexed test gives the brute force's hit exactly:
    /// none where it has none, else the same distance and the same normal.
    #[test]
    fn the_indexed_test_gives_the_scans_answer() {
        use crate::projectiles::{PolygonRange, Target, segment_hit, segment_hit_indexed};
        let sheet = sheet();
        let mut polygons = vec![[v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 0.0, 1.0)]; 5];
        let start = polygons.len();
        polygons.extend_from_slice(&sheet);
        let mut target = Target::boxed(7, v(2_000.0, 700.0, 1_500.0), v(2_101.0, 1_600.0, 1_601.0));
        #[allow(clippy::cast_possible_truncation)]
        let range = PolygonRange {
            start: start as u32,
            count: sheet.len() as u32,
        };
        target.polygons = Some(range);
        let mut grids = PolygonGrids::new();
        grids.insert(range.start, PolygonGrid::new(&sheet));
        let mut seed = 0x9e37_79b9_u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % 100_000) as f32 / 100_000.0
        };
        let (mut met, mut tried, mut on_cliff) = (0, 0, 0);
        for k in 0..8_000 {
            let from = v(
                -500.0 + 5_000.0 * next(),
                -600.0 + 3_000.0 * next(),
                -500.0 + 4_000.0 * next(),
            );
            // short and long, steep and level, straight down onto a corner,
            // and level shots at the cliff from either side
            let to = match k % 4 {
                0 => v(
                    -500.0 + 5_000.0 * next(),
                    -600.0 + 3_000.0 * next(),
                    -500.0 + 4_000.0 * next(),
                ),
                1 => v(
                    from.x + 200.0 * (next() - 0.5),
                    from.y - 600.0 * next(),
                    from.z + 200.0 * (next() - 0.5),
                ),
                2 => v(
                    (from.x / 100.0).round() * 100.0,
                    -800.0,
                    (from.z / 100.0).round() * 100.0,
                ),
                _ => v(
                    from.x + 300.0 * (next() - 0.5),
                    from.y + 20.0 * (next() - 0.5),
                    3_000.0 - from.z,
                ),
            };
            let brute = segment_hit(from, to, &target, &polygons);
            let indexed = segment_hit_indexed(from, to, &target, &polygons, &grids);
            assert_eq!(brute, indexed, "{from:?} -> {to:?}");
            tried += 1;
            met += usize::from(brute.is_some());
            on_cliff += usize::from(brute.is_some_and(|hit| hit.normal.y.abs() < 0.5));
        }
        assert!(
            met > 1_000 && met < tried && on_cliff > 300,
            "{met} of {tried} met, {on_cliff} on the cliff: the test meets and misses"
        );
        // a grid built for another slice is not used
        let mut stale = PolygonGrids::new();
        stale.insert(range.start, PolygonGrid::new(&sheet[..10]));
        let (from, to) = (v(1_000.0, 2_000.0, 1_000.0), v(1_000.0, -800.0, 1_000.0));
        assert_eq!(
            segment_hit(from, to, &target, &polygons),
            segment_hit_indexed(from, to, &target, &polygons, &stale)
        );
    }

    #[test]
    fn a_small_or_empty_target_files_everything_in_one_cell() {
        let one = vec![[v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(0.0, 0.0, 10.0)]];
        let grid = PolygonGrid::new(&one);
        assert_eq!(
            (grid.columns, grid.layers, grid.rows, grid.count),
            (1, 1, 1, 1)
        );
        assert_eq!(
            grid.candidates(v(-5.0, 1.0, 5.0), v(-4.0, -1.0, 5.0)),
            vec![0]
        );
        let none = PolygonGrid::new(&[]);
        assert!(
            none.candidates(v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0))
                .is_empty()
        );
    }
}
