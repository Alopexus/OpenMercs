//! **A remade terrain sheet drawn in parts** (L13, the owner's Q15 of stage
//! 7: "Are we also culling any triangles and objects not visible within the
//! frustum per-frame currently? if not, we should be.").
//!
//! The reach culls a sheet whole, by its bounding sphere, and a remade sheet
//! is one run of the device's list: so the whole package is handed to the
//! device whenever any of the sheet is in view. Measured by the reach census
//! (`crate::probe::reach_census`): lut4's two remade sheets, 1,032,716
//! triangles, are submitted in every view, of which 14 to 75 per cent lie in
//! the frustum; iva3's 805,105 at 24 to 77; gra4's 331,865 at 14 to 38.
//!
//! So each remade sheet's triangles are put in the device's list cell by
//! cell, a grid of [`GRID`] by [`GRID`] over the sheet's ground plan (by each
//! triangle's middle), and each cell's run keeps its own box; a frame records
//! only the cells whose box the view's frustum can see, adjacent kept cells
//! merged into one draw. The triangles are the package's, each drawn as
//! before; only their order in the list and which runs a frame asks for
//! change. A sheet with levels of detail (L8's sidecars, none flown yet) is
//! drawn whole, as before.
//!
//! `MERCS_SHEET_PARTS=whole` draws every remade sheet as one run, the
//! control. Presentation only, both presets (Classic draws no remade sheet).

use std::ops::Range;

use mercs_render::math::Vec3;

/// `MERCS_SHEET_PARTS=whole|parts`: whether a remade sheet is recorded cell
/// by cell (`parts`, the default) or whole (`whole`, the control).
pub const LEVER: &str = "MERCS_SHEET_PARTS";

/// The cells along each side of a sheet's ground plan.
pub const GRID: usize = 8;

/// Whether the lever asks for parts.
#[must_use]
pub fn requested_from(value: Option<&str>) -> bool {
    !value.is_some_and(|v| v.trim().eq_ignore_ascii_case("whole"))
}

/// Whether [`LEVER`] asks for parts.
#[must_use]
pub fn requested() -> bool {
    requested_from(std::env::var(LEVER).ok().as_deref())
}

/// A sheet's triangles put cell by cell.
#[derive(Debug, Clone, PartialEq)]
pub struct Parts {
    /// For each place in the device's run, the package's triangle there.
    pub order: Vec<u32>,
    /// Each non-empty cell's place in the run and its box, low then high.
    pub parts: Vec<(Range<usize>, [[f32; 3]; 2])>,
}

/// **The cells of `triangles`**: each triangle's middle sorted into a
/// [`GRID`]-square grid over their ground plan, stably (a cell keeps the
/// package's order), each cell's run boxed by its triangles' corners.
#[must_use]
pub fn of(triangles: &[[Vec3; 3]]) -> Parts {
    let middle = |t: &[Vec3; 3]| {
        [
            (t[0].x + t[1].x + t[2].x) / 3.0,
            (t[0].z + t[1].z + t[2].z) / 3.0,
        ]
    };
    let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    for t in triangles {
        let m = middle(t);
        for axis in 0..2 {
            low[axis] = low[axis].min(m[axis]);
            high[axis] = high[axis].max(m[axis]);
        }
    }
    let cell = |t: &[Vec3; 3]| {
        let m = middle(t);
        let index = |axis: usize| {
            let span = high[axis] - low[axis];
            if span > 0.0 {
                (((m[axis] - low[axis]) / span * GRID as f32) as usize).min(GRID - 1)
            } else {
                0
            }
        };
        index(1) * GRID + index(0)
    };
    let cells: Vec<usize> = triangles.iter().map(cell).collect();
    let mut order: Vec<u32> = (0..triangles.len() as u32).collect();
    order.sort_by_key(|&i| cells[i as usize]);
    let mut parts = Vec::new();
    let mut start = 0;
    while start < order.len() {
        let here = cells[order[start] as usize];
        let mut end = start;
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        while end < order.len() && cells[order[end] as usize] == here {
            for p in &triangles[order[end] as usize] {
                for (axis, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                    bounds[0][axis] = bounds[0][axis].min(v);
                    bounds[1][axis] = bounds[1][axis].max(v);
                }
            }
            end += 1;
        }
        parts.push((start..end, bounds));
        start = end;
    }
    Parts { order, parts }
}

/// **The runs a frame asks for**: of `parts` (device ranges and boxes), the
/// ones `seen` keeps, adjacent kept ones merged.
#[must_use]
pub fn seen_runs(
    parts: &[(Range<usize>, [[f32; 3]; 2])],
    seen: &dyn Fn([f32; 3], [f32; 3]) -> bool,
) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    for (range, bounds) in parts {
        if !seen(bounds[0], bounds[1]) {
            continue;
        }
        match runs.last_mut() {
            Some(last) if last.end == range.start => last.end = range.end,
            _ => runs.push(range.clone()),
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri(x: f32, z: f32) -> [Vec3; 3] {
        [
            Vec3::new(x, 0.0, z),
            Vec3::new(x + 1.0, 0.0, z),
            Vec3::new(x, 1.0, z + 1.0),
        ]
    }

    /// Every triangle placed once, cell by cell, each cell's box holding
    /// its triangles; the kept cells' runs merged where they touch.
    #[test]
    fn a_sheet_is_put_cell_by_cell_and_its_seen_cells_merged() {
        let triangles: Vec<[Vec3; 3]> = (0..100)
            .map(|i| tri((i % 10) as f32 * 100.0, (i / 10) as f32 * 100.0))
            .collect();
        let parts = of(&triangles);
        let mut sorted = parts.order.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..100).collect::<Vec<u32>>(), "each once");
        assert!(parts.parts.len() > 1 && parts.parts.len() <= GRID * GRID);
        assert_eq!(parts.parts.first().unwrap().0.start, 0);
        assert_eq!(parts.parts.last().unwrap().0.end, 100);
        for (range, [low, high]) in &parts.parts {
            for &i in &parts.order[range.clone()] {
                for p in &triangles[i as usize] {
                    assert!(p.x >= low[0] && p.x <= high[0] && p.z >= low[2] && p.z <= high[2]);
                }
            }
        }
        let all = seen_runs(&parts.parts, &|_, _| true);
        assert_eq!(all, vec![0..100], "all kept, one run");
        let west = seen_runs(&parts.parts, &|low, _| low[0] < 450.0);
        let kept: usize = west.iter().map(ExactSizeIterator::len).sum();
        assert!((50..100).contains(&kept), "{west:?}");
        assert!(seen_runs(&parts.parts, &|_, _| false).is_empty());
        assert!(requested_from(None) && requested_from(Some("parts")));
        assert!(!requested_from(Some(" Whole ")));
    }
}
