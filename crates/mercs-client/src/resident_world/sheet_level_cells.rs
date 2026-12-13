//! **A remade sheet with levels of detail drawn cell by cell** (L12, the
//! owner's Q15 of stage 7: "We'll certainly want to do this. I had noticed
//! my 3090 pulling about 250 Watts on that map in particular").
//!
//! L13 cut a sheet without levels into an 8x8 grid of cells
//! ([`super::sheet_parts`]) and records only the cells the frustum can see;
//! a sheet with levels (W5b's sidecars, [`crate::world_assets::sheet_lod`])
//! was still drawn whole, at one level chosen by the distance to the whole
//! sheet's box, which is nearly always the full level when the eye stands
//! over the sheet. Here **each level is cut into the same cells**, and each
//! cell the frustum can see draws **the level its own distance calls for**,
//! with W5b's morph between levels (500-900 m and 1,400-2,200 m from the
//! shared gather eye to the cell's box, smoothstep).
//!
//! **No seams or cracks: shared border vertices.** The cells are a grid
//! over the block's ground plan in its own space
//! ([`crate::world_assets::sheet_lod::model_cells`]); the sidecar's builder
//! (`tools/remake/world_sheet_lod.py`) pins every vertex two cells share, so
//! a collapse never touches a cell's border: at every level each cell's
//! border is the same edges between the same vertices, and their morph
//! targets are themselves. Two neighbouring cells at any two levels and any
//! two morph fractions therefore meet edge for edge, and the normals there
//! are the full level's at every level (`sheet_lod::border_normals`). A
//! coarser level's triangle keeps the cell of the finer triangle it was
//! collapsed from, so each cell's levels cover the same ground.
//!
//! **A sidecar built before L12** (sig2's canyon, W5b) did not pin the
//! cells' borders: it is cut into the same cells for the frustum, but every
//! cell takes the sheet's level and fraction, as W5b chose them, so its
//! geometry is the whole sheet's as before.
//!
//! The levers: `MERCS_WORLD_SHEET_LOD=off` draws the full level everywhere
//! (no sidecar read: L13's cells); `MERCS_SHEET_PARTS=whole` draws a sheet
//! with levels whole at the sheet's level, as before L13 and L12.
//! Presentation only: collision reads `model.glb` alone
//! ([`crate::sheet_collision::triangles_of`]).
//!
//! **L12d's two levers** (the owner, of L12c's options: "Both sound like
//! sensible levers to test"), each read once as the world goes up:
//! - [`STEPS_LEVER`], `MERCS_SHEET_MORPH_STEPS=<n>|smooth`: a cell's morph
//!   fraction rounded to `n` steps, so neighbouring cells at one level and
//!   one step merge into one draw (a still cell is step 0). **8, the
//!   default** since L12e (the owner flew mou1 in eighths and saw no
//!   difference; his Q16 of stage 11); `smooth` is W5b's continuous
//!   fraction, the default before.
//! - [`SUBCELLS_LEVER`], `MERCS_SHEET_SUBCELLS=<n>|off`: the full level of
//!   each cell put in the list in `n` by `n` sub-cells, each boxed over its
//!   corners and their morph targets, so a cell drawn at the full level (the
//!   near ground, within 900 m) hands the device only the sub-cells the view
//!   (or a cascade's slab) keeps. **4, the default** (L12d's counts on his
//!   flights: the vertex work 9% less on gra4, 16% on lut4, 2% on sig2, for
//!   6-22 more draws a frame, with the frames the same to the pixel); `off`
//!   puts each cell whole, in the order L12 put it.

use std::ops::Range;

use mercs_render::math::Vec3;

use super::sheet_parts::GRID;
use crate::world_assets::sheet_lod;
use crate::world_assets::{Substitute, place};

/// A box, low corner then high.
pub type Bounds = [[f32; 3]; 2];

/// `MERCS_SHEET_MORPH_STEPS=<n>|smooth` (L12d): a cell's morph fraction in
/// `n` steps (2-64, 8 the default), or W5b's continuous fraction (`smooth`).
pub const STEPS_LEVER: &str = "MERCS_SHEET_MORPH_STEPS";

/// `MERCS_SHEET_SUBCELLS=<n>|off` (L12d): a cell's full level culled in `n`
/// by `n` sub-cells (2-8, 4 the default), or whole (`off`).
pub const SUBCELLS_LEVER: &str = "MERCS_SHEET_SUBCELLS";

/// The morph steps when [`STEPS_LEVER`] is unset: 8 (L12e; the owner's
/// Q16 of stage 11, after a mou1 flight in eighths: "The morph steps sound
/// fine to me ... couldn't see any noticiable difference").
pub const DEFAULT_STEPS: Option<u32> = Some(8);

/// The sub-cells when [`SUBCELLS_LEVER`] is unset: 4 by 4 a cell.
pub const DEFAULT_SUBCELLS: Option<usize> = Some(4);

/// [`STEPS_LEVER`]'s value read: `Some(n)` for `n` steps, `None` for the
/// continuous fraction; anything else is the default.
#[must_use]
pub fn steps_from(value: Option<&str>) -> Option<u32> {
    match value.map(str::trim) {
        None | Some("") => DEFAULT_STEPS,
        Some(v) if v.eq_ignore_ascii_case("smooth") || v.eq_ignore_ascii_case("off") => None,
        Some(v) => v
            .parse::<u32>()
            .ok()
            .filter(|n| (2..=64).contains(n))
            .map_or(DEFAULT_STEPS, Some),
    }
}

/// [`SUBCELLS_LEVER`]'s value read: `Some(n)` for `n` by `n` sub-cells,
/// `None` for each cell whole; anything else is the default.
#[must_use]
pub fn subcells_from(value: Option<&str>) -> Option<usize> {
    match value.map(str::trim) {
        None | Some("") => DEFAULT_SUBCELLS,
        Some(v) if v.eq_ignore_ascii_case("off") || v == "1" => None,
        Some(v) => v
            .parse::<usize>()
            .ok()
            .filter(|n| (2..=8).contains(n))
            .map_or(DEFAULT_SUBCELLS, Some),
    }
}

/// **The morph fraction drawn**: `fraction` rounded to `steps` steps, or
/// as it is.
#[must_use]
pub fn stepped(fraction: f32, steps: Option<u32>) -> f32 {
    steps.map_or(fraction, |n| (fraction * n as f32).round() / n as f32)
}

const EMPTY: Bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];

/// The sub-cell, of `n` by `n` over `cell`'s ground plan, a box's middle
/// falls in.
fn sub_index(cell: &Bounds, b: &Bounds, n: usize) -> u16 {
    let at = |axis: usize| {
        let span = cell[1][axis] - cell[0][axis];
        let middle = 0.5 * (b[0][axis] + b[1][axis]);
        if span > 0.0 {
            (((middle - cell[0][axis]) / span * n as f32).max(0.0) as usize).min(n - 1)
        } else {
            0
        }
    };
    (at(2) * n + at(0)) as u16
}

fn union(into: &mut Bounds, b: &Bounds) {
    for axis in 0..3 {
        into[0][axis] = into[0][axis].min(b[0][axis]);
        into[1][axis] = into[1][axis].max(b[1][axis]);
    }
}

/// **A sheet with levels, put in the device's list level by level and
/// within each level cell by cell.**
#[derive(Debug, Clone, PartialEq)]
pub struct LevelCells {
    /// Each cell with any triangle: its box over every level's corners and
    /// their morph targets, placed, and its device range at each level.
    pub cells: Vec<(Bounds, Vec<Range<usize>>)>,
    /// For each level, for each place in its device range, the level's
    /// triangle there (its primitives' triangles in the package's order).
    pub orders: Vec<Vec<u32>>,
    /// Whether each cell takes the level its own distance calls for (a
    /// sidecar that pinned the cells' borders) or the sheet's.
    pub own_levels: bool,
    /// L12d ([`SUBCELLS_LEVER`]): for each of [`Self::cells`], its full
    /// level's sub-cells in list order, each a device range and its box;
    /// empty for a cell put whole.
    pub subs: Vec<Vec<(Range<usize>, Bounds)>>,
    /// L12d ([`STEPS_LEVER`]): the morph fraction's steps, `None` for the
    /// continuous fraction.
    pub steps: Option<u32>,
    /// L12d, the ground tally's only (`crate::ground_tally`): for each level,
    /// each device place's triangle's box over its corners and their morph
    /// targets, placed; empty with the tally off.
    pub boxes: Vec<Vec<Bounds>>,
    /// Each level's first device place.
    pub starts: Vec<usize>,
}

/// **The distance in metres from `at` to `bounds`**, as W5b measured it to
/// the whole sheet's box (archive units are centimetres).
#[must_use]
pub fn distance(bounds: &Bounds, at: [f32; 3]) -> f32 {
    (0..3)
        .map(|i| {
            let delta = (bounds[0][i] - at[i]).max(at[i] - bounds[1][i]).max(0.0);
            delta * delta
        })
        .sum::<f32>()
        .sqrt()
        * 0.01
}

fn extend(bounds: &mut Bounds, p: Vec3) {
    for (axis, v) in [p.x, p.y, p.z].into_iter().enumerate() {
        bounds[0][axis] = bounds[0][axis].min(v);
        bounds[1][axis] = bounds[1][axis].max(v);
    }
}

impl LevelCells {
    /// **`sub`'s levels cut into cells**, each level's device range in
    /// `levels` (the full mesh first); `None` when it has no levels or a
    /// level's count is not its range's.
    #[must_use]
    pub fn of(sub: &Substitute, levels: &[Range<usize>]) -> Option<Self> {
        let subcells = subcells_from(std::env::var(SUBCELLS_LEVER).ok().as_deref());
        let steps = steps_from(std::env::var(STEPS_LEVER).ok().as_deref());
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            println!(
                "sheet levels: morph {} ({STEPS_LEVER}), full level culled {} ({SUBCELLS_LEVER}) (L12d)",
                steps.map_or_else(|| "smooth".to_owned(), |n| format!("in {n} steps")),
                subcells.map_or_else(|| "by whole cells".to_owned(), |n| format!("in {n}x{n} sub-cells a cell")),
            );
        });
        Self::with(sub, levels, subcells, steps, crate::ground_tally::on())
    }

    /// [`Self::of`] with L12d's levers given: `subcells` sub-cells a side for
    /// the full level, `steps` for the morph, and whether to keep each
    /// triangle's box for the tally (`boxed`).
    #[must_use]
    pub fn with(
        sub: &Substitute,
        levels: &[Range<usize>],
        subcells: Option<usize>,
        steps: Option<u32>,
        boxed: bool,
    ) -> Option<Self> {
        let lods = sub.package.lods.as_ref()?.get(&sub.block)?;
        let primitives = sub.package.blocks.get(&sub.block)?;
        let placed: Vec<Vec<Vec3>> = primitives
            .iter()
            .map(|p| {
                p.positions
                    .iter()
                    .map(|q| place(&sub.world, sub.scale, *q))
                    .collect()
            })
            .collect();
        let own_levels = lods.iter().flatten().all(|l| l.own_cells);
        let mut boxes = vec![[[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]]; GRID * GRID];
        let mut ranges: Vec<Vec<Range<usize>>> = vec![Vec::new(); GRID * GRID];
        let mut subs: Vec<Vec<(Range<usize>, Bounds)>> = vec![Vec::new(); GRID * GRID];
        let mut orders = Vec::with_capacity(levels.len());
        let mut level_boxes = Vec::new();
        for (level, device) in levels.iter().enumerate() {
            let mut cells: Vec<u8> = Vec::with_capacity(device.len());
            // L12d: each triangle's own box, where the sub-cells or the
            // tally need it.
            let split = if level == 0 { subcells } else { None };
            let need = boxed || split.is_some();
            let mut own: Vec<Bounds> = Vec::new();
            for (pi, primitive) in lods.iter().enumerate() {
                let l = primitive.get(level)?;
                for (t, &cell) in l.triangles.iter().zip(&l.cells) {
                    let mut b = EMPTY;
                    for &v in t {
                        let at = placed[pi][v as usize];
                        let to = placed[pi][l.targets[v as usize] as usize];
                        extend(&mut boxes[usize::from(cell)], at);
                        extend(&mut boxes[usize::from(cell)], to);
                        if need {
                            extend(&mut b, at);
                            extend(&mut b, to);
                        }
                    }
                    if need {
                        own.push(b);
                    }
                }
                cells.extend_from_slice(&l.cells);
            }
            if cells.len() != device.len() {
                return None;
            }
            let mut order: Vec<u32> = (0..cells.len() as u32).collect();
            // L12d: the full level's triangles by sub-cell within each cell
            // (stably: a sub-cell keeps the package's order); off, the order
            // L12 gave.
            match split {
                Some(n) => {
                    let key: Vec<u16> = own
                        .iter()
                        .zip(&cells)
                        .map(|(b, &cell)| sub_index(&boxes[usize::from(cell)], b, n))
                        .collect();
                    order.sort_by_key(|&i| (cells[i as usize], key[i as usize]));
                    let mut place = device.start;
                    for run in order.chunk_by(|&a, &b| {
                        cells[a as usize] == cells[b as usize] && key[a as usize] == key[b as usize]
                    }) {
                        let mut b = EMPTY;
                        for &i in run {
                            union(&mut b, &own[i as usize]);
                        }
                        subs[usize::from(cells[run[0] as usize])]
                            .push((place..place + run.len(), b));
                        place += run.len();
                    }
                }
                None => order.sort_by_key(|&i| cells[i as usize]),
            }
            let mut counts = vec![0usize; GRID * GRID];
            for &cell in &cells {
                counts[usize::from(cell)] += 1;
            }
            let mut start = device.start;
            for (cell, count) in counts.into_iter().enumerate() {
                ranges[cell].push(start..start + count);
                start += count;
            }
            if boxed {
                level_boxes.push(order.iter().map(|&i| own[i as usize]).collect());
            }
            orders.push(order);
        }
        let (cells, subs) = boxes
            .into_iter()
            .zip(ranges)
            .zip(subs)
            .filter(|((_, r), _)| r.iter().any(|r| !r.is_empty()))
            .unzip();
        Some(Self {
            cells,
            orders,
            own_levels,
            subs,
            steps,
            boxes: level_boxes,
            starts: levels.iter().map(|r| r.start).collect(),
        })
    }

    /// **A frame's draws of the sheet**: each cell `keep` keeps (the view's
    /// frustum, a cascade's slab), at the level and morph its distance from
    /// `eye` calls for (or the sheet's, `sheet` its box, for a sidecar that
    /// did not pin the cells' borders); neighbouring cells at one level and
    /// one morph merged into one draw. Each is a device range and the morph
    /// the shader reads (`1 +` the fraction toward the next level). Every
    /// cell and sub-cell asked: what [`Self::draws_held`] is measured
    /// against (the client calls that one).
    #[cfg(test)]
    #[must_use]
    pub fn draws(
        &self,
        sheet: &Bounds,
        eye: [f32; 3],
        keep: &dyn Fn([f32; 3], [f32; 3]) -> bool,
    ) -> Vec<(Range<usize>, f32)> {
        self.draws_held(sheet, eye, keep, false, None)
    }

    /// **[`Self::draws`] for a gather that knows what `keep` holds whole**
    /// (lane sheet-batch, `super::BATCH_LEVER`): the same draws, fewer
    /// boxes asked. `whole` says `keep` keeps every box within `sheet`
    /// (every cell's box and every sub-cell's lies within it: they are
    /// boxes over the same placed corners), so no cell is asked; `holds`
    /// says the same of any box handed to it, and is asked of a cell at
    /// the full level before its sub-cells are. A sheet held whole whose
    /// box lies in one level's still distances ([`Self::one_level`]) is
    /// one run, that level's whole range, which is what its cells merge
    /// into. With the ground tally on every box is asked, as it counts
    /// them.
    #[must_use]
    pub fn draws_held(
        &self,
        sheet: &Bounds,
        eye: [f32; 3],
        keep: &dyn Fn([f32; 3], [f32; 3]) -> bool,
        whole: bool,
        holds: Option<&dyn Fn([f32; 3], [f32; 3]) -> bool>,
    ) -> Vec<(Range<usize>, f32)> {
        let tally = crate::ground_tally::on();
        let (whole, holds) = if tally { (false, None) } else { (whole, holds) };
        let sheet_level = (!self.own_levels).then(|| sheet_lod::for_draw(distance(sheet, eye)));
        let last = self.orders.len().saturating_sub(1);
        if whole && let Some((level, morph)) = self.one_level(sheet, eye, sheet_level, last) {
            count([1, 1, 1, 0]);
            let start = self.starts.get(level).copied().unwrap_or(0);
            let len = self.orders.get(level).map_or(0, Vec::len);
            return if len == 0 {
                Vec::new()
            } else {
                vec![(start..start + len, morph)]
            };
        }
        let mut tests = 0u32;
        let mut out: Vec<(Range<usize>, f32)> = Vec::new();
        let mut runs: Vec<Range<usize>> = Vec::new();
        for (index, (bounds, ranges)) in self.cells.iter().enumerate() {
            if !whole {
                tests += 1;
                if !keep(bounds[0], bounds[1]) {
                    continue;
                }
            }
            let (level, fraction) =
                sheet_level.unwrap_or_else(|| sheet_lod::for_draw(distance(bounds, eye)));
            let level = level.min(last);
            // L12d: the fraction in steps where the lever asks for them.
            let fraction = if level < last {
                stepped(fraction, self.steps)
            } else {
                0.0
            };
            let morph = if level < last { 1.0 + fraction } else { 1.0 };
            let Some(range) = ranges.get(level).filter(|r| !r.is_empty()).cloned() else {
                continue;
            };
            // L12d: the full level in the sub-cells `keep` keeps, where the
            // lever put it in them; otherwise the cell whole.
            runs.clear();
            match self.subs.get(index).filter(|s| level == 0 && !s.is_empty()) {
                // The cell held whole: each sub-cell kept, none asked.
                Some(subs) if whole || holds.is_some_and(|holds| holds(bounds[0], bounds[1])) => {
                    runs.extend(subs.iter().map(|(run, _)| run.clone()));
                }
                Some(subs) => {
                    tests += subs.len() as u32;
                    runs.extend(
                        subs.iter()
                            .filter(|(_, b)| keep(b[0], b[1]))
                            .map(|(run, _)| run.clone()),
                    );
                }
                None => runs.push(range.clone()),
            }
            // L12c: the ground tally's cell by level (`crate::ground_tally`);
            // L12d: what the cell whole would take, and of what is handed
            // over, the triangles whose own box `keep` keeps.
            if tally {
                let submitted: usize = runs.iter().map(Range::len).sum();
                let seen = self.boxes.get(level).map(|boxes| {
                    let start = self.starts[level];
                    runs.iter()
                        .flat_map(Clone::clone)
                        .filter(|&place| boxes.get(place - start).is_some_and(|b| keep(b[0], b[1])))
                        .count()
                });
                crate::ground_tally::cell(
                    level,
                    fraction,
                    submitted,
                    range.len(),
                    ranges.first().map_or(0, Range::len),
                    seen,
                );
            }
            for run in runs.drain(..) {
                match out.last_mut() {
                    Some((previous, m)) if previous.end == run.start && *m == morph => {
                        previous.end = run.end;
                    }
                    _ => out.push((run, morph)),
                }
            }
        }
        count([1, u32::from(whole), 0, tests]);
        out
    }

    /// **The one level and morph every cell of a sheet takes**, where its
    /// box says so without asking each: the sheet's own, for a sidecar
    /// whose cells take the sheet's level; otherwise where the box's
    /// nearest and farthest points from `eye` choose the same level with
    /// no morph. A cell's distance is to its own box, within the sheet's,
    /// so it lies between the two ([`distance`] and [`farthest`] round the
    /// same way, axis by axis), and the selection between two equal still
    /// answers is that answer: the level never falls with distance, and a
    /// fraction of nothing at both ends leaves no morph's span between
    /// them. `None` where the box crosses a morph's distances: each cell
    /// then takes its own.
    fn one_level(
        &self,
        sheet: &Bounds,
        eye: [f32; 3],
        sheet_level: Option<(usize, f32)>,
        last: usize,
    ) -> Option<(usize, f32)> {
        let (level, fraction) = match sheet_level {
            Some(chosen) => chosen,
            None => {
                let near = sheet_lod::for_draw(distance(sheet, eye));
                let far = sheet_lod::for_draw(farthest(sheet, eye));
                if near != far || near.1 != 0.0 {
                    return None;
                }
                near
            }
        };
        let level = level.min(last);
        let fraction = if level < last {
            stepped(fraction, self.steps)
        } else {
            0.0
        };
        Some((level, if level < last { 1.0 + fraction } else { 1.0 }))
    }
}

/// **The distance in metres from `at` to the farthest point of `bounds`**:
/// no box within `bounds` is farther by [`distance`].
#[must_use]
pub fn farthest(bounds: &Bounds, at: [f32; 3]) -> f32 {
    (0..3)
        .map(|i| {
            let delta = (bounds[0][i] - at[i])
                .abs()
                .max((bounds[1][i] - at[i]).abs());
            delta * delta
        })
        .sum::<f32>()
        .sqrt()
        * 0.01
}

thread_local! {
    /// A frame's gathers' counts (`super::tally_gather`): placements asked,
    /// held whole, one run, boxes tested.
    static COUNTS: std::cell::Cell<[u32; 4]> = const { std::cell::Cell::new([0; 4]) };
}

fn count(more: [u32; 4]) {
    COUNTS.with(|c| {
        let held = c.get();
        c.set(std::array::from_fn(|i| held[i].wrapping_add(more[i])));
    });
}

/// The counts since the last call, which this clears.
#[must_use]
pub fn take_counts() -> [u32; 4] {
    COUNTS.with(|c| c.replace([0; 4]))
}

#[cfg(test)]
mod seams;

#[cfg(test)]
mod tests {
    use super::*;

    /// Four cells in a row along x, 1 km each, at three levels.
    fn row(own_levels: bool) -> LevelCells {
        let cell = |i: usize| -> (Bounds, Vec<Range<usize>>) {
            let x = i as f32 * 100_000.0;
            (
                [[x, 0.0, 0.0], [x + 100_000.0, 0.0, 100_000.0]],
                vec![
                    i * 10..i * 10 + 10,
                    40 + i * 5..40 + i * 5 + 5,
                    60 + i * 2..60 + i * 2 + 2,
                ],
            )
        };
        LevelCells {
            cells: (0..4).map(cell).collect(),
            orders: vec![(0..40).collect(), (0..20).collect(), (0..8).collect()],
            own_levels,
            subs: vec![Vec::new(); 4],
            steps: None,
            boxes: Vec::new(),
            starts: vec![0, 40, 60],
        }
    }

    /// Four cells 20 m wide in a row along x, the first 600 m east of the
    /// eye: all four morph from the full level toward the first (600, 620,
    /// 640 and 660 m), at four fractions.
    fn morphing(steps: Option<u32>) -> (LevelCells, Bounds, [f32; 3]) {
        let mut cells = row(true);
        for (i, (b, _)) in cells.cells.iter_mut().enumerate() {
            let x = 60_000.0 + i as f32 * 2_000.0;
            *b = [[x, 0.0, 0.0], [x + 2_000.0, 0.0, 2_000.0]];
        }
        cells.steps = steps;
        let sheet = [[60_000.0, 0.0, 0.0], [68_000.0, 0.0, 2_000.0]];
        (cells, sheet, [0.0, 0.0, 1_000.0])
    }

    /// **L12d, the morph in steps**: smooth, four morphing neighbours take
    /// four draws; in two steps the first two round to the still full level
    /// and the last two to half way, so they merge into two.
    #[test]
    fn morph_steps_merge_neighbouring_morphing_cells() {
        let all = |_: [f32; 3], _: [f32; 3]| true;
        let (smooth, sheet, eye) = morphing(None);
        let draws = smooth.draws(&sheet, eye, &all);
        assert_eq!(draws.len(), 4, "{draws:?}");
        assert!(draws.iter().all(|(_, m)| *m > 1.0 && *m < 2.0), "{draws:?}");
        let (stepped, sheet, eye) = morphing(Some(2));
        assert_eq!(
            stepped.draws(&sheet, eye, &all),
            vec![(0..20, 1.0), (20..40, 1.5)]
        );
        // Each drawn morph is a step's, and within half a step of smooth's.
        for ((r, m), (_, s)) in stepped
            .draws(&sheet, eye, &all)
            .iter()
            .zip([(0..20, draws[0].1), (20..40, draws[2].1)])
        {
            assert!((m - s).abs() <= 0.25 + 1e-6, "{r:?} {m} {s}");
        }
    }

    /// The steps lever reads a count or `smooth`; the sub-cells lever a
    /// count or `off`; anything else is the default.
    #[test]
    fn the_levers_read_counts() {
        assert_eq!(steps_from(None), DEFAULT_STEPS);
        assert_eq!(DEFAULT_STEPS, Some(8), "the owner's eighths (L12e)");
        assert_eq!(steps_from(Some("smooth")), None);
        assert_eq!(steps_from(Some(" 8 ")), Some(8));
        assert_eq!(steps_from(Some("1")), DEFAULT_STEPS);
        assert_eq!(steps_from(Some("many")), DEFAULT_STEPS);
        assert_eq!(subcells_from(None), DEFAULT_SUBCELLS);
        assert_eq!(subcells_from(Some("off")), None);
        assert_eq!(subcells_from(Some("4")), Some(4));
        assert_eq!(subcells_from(Some("9")), DEFAULT_SUBCELLS);
        assert_eq!(stepped(0.3, None), 0.3);
        assert_eq!(stepped(0.3, Some(4)), 0.25);
        assert_eq!(stepped(0.9, Some(4)), 1.0);
        assert_eq!(stepped(0.1, Some(4)), 0.0);
    }

    /// **L12d, sub-cells**: a cell drawn at the full level hands over only
    /// the sub-cells `keep` keeps, merged where they run on (into the next
    /// cell too); a cell at a coarser level is drawn whole.
    #[test]
    fn a_full_level_cell_draws_only_the_sub_cells_kept() {
        let mut cells = row(true);
        // Cell 0's full level, 0..10, in four sub-cells along x.
        cells.subs[0] = (0..4)
            .map(|k| {
                let x = k as f32 * 25_000.0;
                let run = [0..2, 2..5, 5..7, 7..10][k].clone();
                (run, [[x, 0.0, 0.0], [x + 25_000.0, 0.0, 100_000.0]])
            })
            .collect();
        // Cell 2 (level 1 from this eye) in sub-cells too, never used.
        cells.subs[2] = vec![(20..30, [[0.0; 3]; 2])];
        let sheet = [[0.0; 3], [400_000.0, 0.0, 100_000.0]];
        let eye = [50_000.0, 0.0, 50_000.0];
        // The view keeps x past 50 m: cell 0's last two sub-cells, the rest
        // whole.
        let east = |_: [f32; 3], high: [f32; 3]| high[0] > 50_000.0;
        let draws = cells.draws(&sheet, eye, &east);
        let (_, fraction) = sheet_lod::selection(1500.0);
        assert_eq!(
            draws,
            vec![(5..20, 1.0), (50..55, 1.0 + fraction), (66..68, 1.0)],
            "cell 0's kept sub-cells run on into cell 1"
        );
        // Keeping only the first sub-cell splits the full level's run.
        let west = |low: [f32; 3], _: [f32; 3]| low[0] < 1.0 || low[0] >= 100_000.0;
        assert_eq!(
            cells.draws(&sheet, eye, &west)[..2],
            [(0..2, 1.0), (10..20, 1.0)]
        );
    }

    /// **Lane sheet-batch: a sheet held whole draws what its cells draw.**
    /// Sheets of several sizes, with sub-cells and without, their cells'
    /// levels their own or the sheet's, the morph smooth or in steps, from
    /// eyes at every distance, through a view that is a box: the draws
    /// with the view's `holds` are the draws without it, range for range
    /// and morph for morph, and a share of them took each short way.
    #[test]
    fn a_sheet_held_whole_draws_what_its_cells_draw() {
        let _ = take_counts();
        let (mut compared, mut whole_seen, mut one_run, mut fewer) = (0u32, 0u32, 0u32, 0u32);
        for (size, own_levels, steps, subbed) in [
            (100_000.0f32, true, None, true),
            (100_000.0, true, Some(8), false),
            (3_000.0, true, Some(8), true),
            (3_000.0, true, None, true),
            (3_000.0, false, Some(8), true),
            (40_000.0, false, None, false),
            (800.0, true, Some(8), true),
        ] {
            // Four cells in a row along x, `size` each; with `subbed`, each
            // cell's full level in two sub-cells along z.
            let mut cells = row(own_levels);
            cells.steps = steps;
            for (i, (b, ranges)) in cells.cells.iter_mut().enumerate() {
                let x = i as f32 * size;
                *b = [[x, 0.0, 0.0], [x + size, 50.0, size]];
                if subbed {
                    let run = ranges[0].clone();
                    let middle = run.start + run.len() / 2;
                    cells.subs[i] = vec![
                        (
                            run.start..middle,
                            [[x, 0.0, 0.0], [x + size, 50.0, size * 0.5]],
                        ),
                        (
                            middle..run.end,
                            [[x, 0.0, size * 0.5], [x + size, 50.0, size]],
                        ),
                    ];
                }
            }
            let sheet: Bounds = [[0.0; 3], [4.0 * size, 50.0, size]];
            for step in 0..400 {
                // An eye walking east along the sheet and past it, to
                // beyond the last level's distance, off to one side.
                let t = step as f32 / 400.0;
                let eye = [
                    -260_000.0 + t * (520_000.0 + 4.0 * size),
                    170.0,
                    size * 0.5 + (step % 7) as f32 * 9_000.0,
                ];
                for (from, to, back) in [
                    (-1.0e9f32, 1.0e9f32, -1.0e9f32),
                    (eye[0] - 150_000.0, eye[0] + 150_000.0, -1.0e9),
                    (size * 0.5, size * 2.5, -1.0e9),
                    (-1.0e9, size * 1.25, size * 0.25),
                    (size * 3.9, 1.0e9, size * 0.75),
                ] {
                    // The view: a box from `from` to `to` along x, and
                    // `back` and beyond along z. It keeps a box that
                    // reaches it and holds a box inside it.
                    let keep = move |low: [f32; 3], high: [f32; 3]| {
                        high[0] >= from && low[0] <= to && high[2] >= back
                    };
                    let holds = move |low: [f32; 3], high: [f32; 3]| {
                        low[0] >= from && high[0] <= to && low[2] >= back
                    };
                    let asked = cells.draws(&sheet, eye, &keep);
                    let before = take_counts();
                    let whole = holds(sheet[0], sheet[1]);
                    let held = cells.draws_held(&sheet, eye, &keep, whole, Some(&holds));
                    let after = take_counts();
                    assert_eq!(
                        asked, held,
                        "size {size}, own levels {own_levels}, steps {steps:?}, eye {eye:?}, view {from}..{to} from {back}"
                    );
                    compared += 1;
                    whole_seen += after[1];
                    one_run += after[2];
                    fewer += u32::from(after[3] < before[3]);
                    assert!(after[3] <= before[3], "never more boxes asked");
                }
            }
        }
        assert!(
            whole_seen > 1_000 && one_run > 500 && one_run < whole_seen && fewer > 1_000,
            "{compared} compared: {whole_seen} held whole, {one_run} one run, {fewer} with fewer boxes asked"
        );
    }

    /// **No box within a box is farther than its farthest point or nearer
    /// than its nearest**, to the bit, which is what lets a sheet's two
    /// ends answer for its cells.
    #[test]
    fn a_cells_distance_lies_between_its_sheets_nearest_and_farthest() {
        let mut state = 0x243f_6a88_85a3_08d3u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f32 / (1u64 << 53) as f32
        };
        for _ in 0..20_000 {
            let low: [f32; 3] = std::array::from_fn(|_| (next() - 0.5) * 2.0e6);
            let high: [f32; 3] = std::array::from_fn(|i| low[i] + next() * 90_000.0);
            let sheet: Bounds = [low, high];
            let a: [f32; 3] = std::array::from_fn(|i| low[i] + next() * (high[i] - low[i]));
            let b: [f32; 3] = std::array::from_fn(|i| low[i] + next() * (high[i] - low[i]));
            let cell: Bounds = [
                std::array::from_fn(|i| a[i].min(b[i]).max(low[i])),
                std::array::from_fn(|i| a[i].max(b[i]).min(high[i])),
            ];
            let eye: [f32; 3] = std::array::from_fn(|i| low[i] + (next() - 0.5) * 600_000.0);
            let d = distance(&cell, eye);
            assert!(distance(&sheet, eye) <= d && d <= farthest(&sheet, eye));
        }
    }

    /// A box's middle falls in its sub-cell of the cell's plan, `x` along a
    /// row, `z` across; the far edges close the last.
    #[test]
    fn a_sub_cell_is_by_the_middle() {
        let cell = [[0.0, 0.0, 0.0], [400.0, 50.0, 800.0]];
        let at = |x: f32, z: f32| [[x - 1.0, 0.0, z - 1.0], [x + 1.0, 10.0, z + 1.0]];
        assert_eq!(sub_index(&cell, &at(10.0, 10.0), 4), 0);
        assert_eq!(sub_index(&cell, &at(390.0, 10.0), 4), 3);
        assert_eq!(sub_index(&cell, &at(10.0, 790.0), 4), 12);
        assert_eq!(sub_index(&cell, &at(400.0, 800.0), 4), 15);
        assert_eq!(sub_index(&cell, &at(-5.0, -5.0), 4), 0);
    }

    /// **Each cell draws its own distance's level**: from the first cell's
    /// middle the near cells take the full level and the far ones the
    /// coarsest; a cell the frustum leaves out is not drawn; neighbours at
    /// one level and morph merge.
    #[test]
    fn each_cell_takes_the_level_its_distance_calls_for() {
        let cells = row(true);
        let sheet = [[0.0; 3], [400_000.0, 0.0, 100_000.0]];
        let eye = [50_000.0, 0.0, 50_000.0];
        let all = |_: [f32; 3], _: [f32; 3]| true;
        // Cell 0 at 0 m, cell 1 at 500 m, cell 2 at 1.5 km, cell 3 at 2.5 km.
        let draws = cells.draws(&sheet, eye, &all);
        assert_eq!(draws.len(), 3, "{draws:?}");
        assert_eq!(
            draws[0],
            (0..20, 1.0),
            "cells 0 and 1 at the full level, merged"
        );
        let (level, fraction) = sheet_lod::selection(1500.0);
        assert_eq!(level, 1);
        assert_eq!(
            draws[1],
            (50..55, 1.0 + fraction),
            "cell 2 at level 1, morphing"
        );
        assert_eq!(draws[2], (66..68, 1.0), "cell 3 at the coarsest level");
        // The frustum keeps only cells 2 and 3.
        let east = |low: [f32; 3], _: [f32; 3]| low[0] >= 200_000.0;
        let draws = cells.draws(&sheet, eye, &east);
        assert_eq!(draws, vec![(50..55, 1.0 + fraction), (66..68, 1.0)]);
        assert!(cells.draws(&sheet, eye, &|_, _| false).is_empty());
    }

    /// **A sidecar that did not pin the borders takes the sheet's level in
    /// every cell**: from over the sheet that is the full level, as W5b
    /// drew it whole, now only the cells in view.
    #[test]
    fn an_unpinned_sidecar_takes_the_sheets_level_in_every_cell() {
        let cells = row(false);
        let sheet = [[0.0; 3], [400_000.0, 0.0, 100_000.0]];
        let eye = [50_000.0, 0.0, 50_000.0];
        let draws = cells.draws(&sheet, eye, &|_, _| true);
        assert_eq!(draws, vec![(0..40, 1.0)]);
        // From 3 km off the sheet, every cell at the coarsest level.
        let far = [-300_000.0, 0.0, 50_000.0];
        assert_eq!(cells.draws(&sheet, far, &|_, _| true), vec![(60..68, 1.0)]);
    }

    /// The distance is W5b's: to the box, zero inside it, in metres.
    #[test]
    fn the_distance_is_to_the_box_in_metres() {
        let b = [[0.0; 3], [100.0, 100.0, 100.0]];
        assert_eq!(distance(&b, [50.0, 50.0, 50.0]), 0.0);
        assert!((distance(&b, [100.0 + 30_000.0, 50.0, 100.0 + 40_000.0]) - 500.0).abs() < 1e-3);
    }
}
