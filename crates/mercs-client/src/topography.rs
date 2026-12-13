//! **The ground's heights for the radar's contours** (the Enhanced HUD's
//! E6, the owner's idea: a topographic map under the dash's radar).
//! Presentation only: built once from what the simulation stands actors on,
//! and nothing reads it back.
//!
//! **The game has no heightfield** (`mercs_sim::support`): the drawn ground
//! is a flat plane at `Y = 0`, and every rise is a placed object, a polygon
//! mesh (hills, dunes, mesas) or a box (a building's top). So the map is a
//! map of what a Mech can stand on: [`Heights::from_support`] lays every
//! support polygon and box over a grid of the scene once, the highest
//! surface a cell's middle is under; [`contours`] traces a level through a
//! grid of samples by marching squares. The moving surfaces (a path task's
//! dropship) are left out: they are not ground.
//!
//! **Over the ground relief** (ADR 0048; the owner's Q55 and his note "lets
//! also ensure that the MFD map shows the topology of our ground relief"),
//! [`Heights::of_ground`] starts each cell at the relief's height, then lays
//! the support over it, the highest surface winning as the simulation's
//! support takes the highest candidate; the grid reaches [`RELIEF_REACH`]
//! past where the mission's actors start, since the relief has no edge.
//! Troughs below the floor plane take levels under it.

use mercs_sim::support::SupportSurface;
use std::sync::Arc;

/// World units a metre.
const UNITS_PER_METRE: f32 = 100.0;
/// The grid's cell, 25 metres, which keeps a hill's shape and loses a
/// building's; coarser where the scene is too wide for [`MOST_CELLS`].
const CELL: f32 = 25.0 * UNITS_PER_METRE;
/// At most this many cells across either way (4 MB at the most).
const MOST_CELLS: usize = 1024;
/// How far past the support's extent the grid reaches, so a contour closes
/// round a hill at its edge.
const MARGIN: f32 = 4.0 * CELL;
/// **How far past where the mission's actors start the grid reaches over
/// the relief**, 2 km: the relief has no edge, and the map is drawn well
/// past what the radar shows about the player.
pub const RELIEF_REACH: f32 = 2_000.0 * UNITS_PER_METRE;

/// **The relief's height at a plan point**, world units, as
/// [`Heights::of_ground`] samples it.
pub type ReliefHeight<'a> = &'a (dyn Fn(f32, f32) -> f32 + Sync);

/// **The highest support surface over each cell of a grid on the scene**,
/// in world units; the relief's height, or `0` (the ground plane), where
/// there is none.
pub struct Heights {
    x0: f32,
    z0: f32,
    cell: f32,
    cols: usize,
    rows: usize,
    heights: Vec<f32>,
    disc: std::sync::Mutex<Option<DiscPatch>>,
    /// The highest ground on the grid.
    highest: f32,
    /// The lowest: `0` but where the relief's troughs dip under the plane.
    lowest: f32,
}

/// **The contours' interval, 10 metres on every map** (world units): the
/// owner's pick (2026-09-29) from 5, 10 and a per-mission choice (20 and
/// 25): the dunes' shapes read at it, and a plateau's sharp rise gathers
/// its levels into the band a cliff should be.
const INTERVAL: f32 = 10.0 * UNITS_PER_METRE;

impl std::fmt::Debug for Heights {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Heights")
            .field("cols", &self.cols)
            .field("rows", &self.rows)
            .field("cell", &self.cell)
            .finish_non_exhaustive()
    }
}

impl Heights {
    /// Lay the support's polygons and boxes over a grid; `None` where the
    /// mission stands everything on the plane.
    #[cfg(test)]
    #[must_use]
    pub fn from_support(support: &SupportSurface) -> Option<Heights> {
        Self::of_ground(support, None, &[])
    }

    /// **The support laid over the relief**, where the flight has one: each
    /// cell starts at `relief`'s height over its middle, then takes any
    /// higher support surface; the grid reaches [`RELIEF_REACH`] past each
    /// of `around` (where the mission's actors start) as well as the
    /// support. Without a relief, [`Heights::from_support`].
    #[must_use]
    pub fn of_ground(
        support: &SupportSurface,
        relief: Option<ReliefHeight<'_>>,
        around: &[[f32; 2]],
    ) -> Option<Heights> {
        let (polygons, boxes) = (support.polygons(), support.boxes());
        let mut extent = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut grow = |x: f32, z: f32| {
            extent = [
                extent[0].min(x),
                extent[1].min(z),
                extent[2].max(x),
                extent[3].max(z),
            ];
        };
        for p in polygons {
            for v in p {
                grow(v.x, v.z);
            }
        }
        for b in boxes {
            grow(b.min_x, b.min_z);
            grow(b.max_x, b.max_z);
        }
        if relief.is_some() {
            for [x, z] in around {
                grow(x - RELIEF_REACH, z - RELIEF_REACH);
                grow(x + RELIEF_REACH, z + RELIEF_REACH);
            }
        }
        if extent[0] > extent[2] {
            return None;
        }
        let (x0, z0) = (extent[0] - MARGIN, extent[1] - MARGIN);
        let (w, d) = (extent[2] + MARGIN - x0, extent[3] + MARGIN - z0);
        let cell = CELL.max(w.max(d) / MOST_CELLS as f32);
        let cols = (w / cell).ceil() as usize + 1;
        let rows = (d / cell).ceil() as usize + 1;
        // A cell's middle's place, and the cells a span covers.
        let middle = |i: usize, origin: f32| origin + (i as f32 + 0.5) * cell;
        let mut heights = vec![0.0f32; cols * rows];
        if let Some(relief) = relief {
            // The relief under every cell, a few rows a thread: about 5 us a
            // point where its mask is not zero.
            let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
            let rows_each = rows.div_ceil(threads).max(1);
            std::thread::scope(|scope| {
                for (band, chunk) in heights.chunks_mut(rows_each * cols).enumerate() {
                    scope.spawn(move || {
                        for (i, h) in chunk.iter_mut().enumerate() {
                            let (r, c) = (band * rows_each + i / cols, i % cols);
                            *h = relief(middle(c, x0), middle(r, z0));
                        }
                    });
                }
            });
        }
        let span = |lo: f32, hi: f32, origin: f32, n: usize| {
            let a = ((lo - origin) / cell - 0.5).ceil().max(0.0) as usize;
            let b = (((hi - origin) / cell - 0.5).floor().max(-1.0) + 1.0) as usize;
            a..b.min(n)
        };
        for b in boxes {
            for r in span(b.min_z, b.max_z, z0, rows) {
                for c in span(b.min_x, b.max_x, x0, cols) {
                    let h = &mut heights[r * cols + c];
                    *h = h.max(b.top);
                }
            }
        }
        for p in polygons {
            let (lo_x, hi_x) = (
                p.iter().map(|v| v.x).fold(f32::MAX, f32::min),
                p.iter().map(|v| v.x).fold(f32::MIN, f32::max),
            );
            let (lo_z, hi_z) = (
                p.iter().map(|v| v.z).fold(f32::MAX, f32::min),
                p.iter().map(|v| v.z).fold(f32::MIN, f32::max),
            );
            let [a, b, c] = p;
            let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
            if area.abs() < 1e-3 {
                continue;
            }
            for r in span(lo_z, hi_z, z0, rows) {
                let z = middle(r, z0);
                for col in span(lo_x, hi_x, x0, cols) {
                    let x = middle(col, x0);
                    // Barycentric in the plan; inside, the surface's height.
                    let u = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
                    let v = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
                    let w = 1.0 - u - v;
                    if u < -1e-4 || v < -1e-4 || w < -1e-4 {
                        continue;
                    }
                    let y = u * a.y + v * b.y + w * c.y;
                    let h = &mut heights[r * cols + col];
                    *h = h.max(y);
                }
            }
        }
        let highest = heights.iter().copied().fold(0.0, f32::max);
        let lowest = heights.iter().copied().fold(0.0, f32::min);
        Some(Heights {
            x0,
            z0,
            cell,
            cols,
            rows,
            heights,
            disc: Default::default(),
            highest,
            lowest,
        })
    }

    /// The highest ground on the grid, world units.
    #[must_use]
    pub fn highest(&self) -> f32 {
        self.highest
    }

    /// The lowest ground on the grid, world units: `0` but under the
    /// relief's troughs.
    #[must_use]
    pub fn lowest(&self) -> f32 {
        self.lowest
    }

    /// **The contours' interval**, [`INTERVAL`];
    /// `MERCS_CONTOUR_METRES` sets another, to compare.
    #[must_use]
    pub fn interval(&self) -> f32 {
        contour_lever().map_or(INTERVAL, |metres| metres * UNITS_PER_METRE)
    }

    /// The height at world `(x, z)`, between the cells' middles; the ground
    /// plane's off the grid.
    #[must_use]
    pub fn at(&self, x: f32, z: f32) -> f32 {
        let fx = (x - self.x0) / self.cell - 0.5;
        let fz = (z - self.z0) / self.cell - 0.5;
        if fx < 0.0 || fz < 0.0 {
            return 0.0;
        }
        let (c, r) = (fx.floor() as usize, fz.floor() as usize);
        if c + 1 >= self.cols || r + 1 >= self.rows {
            return 0.0;
        }
        let (tx, tz) = (fx - c as f32, fz - r as f32);
        let h = |c: usize, r: usize| self.heights[r * self.cols + c];
        let top = h(c, r) + (h(c + 1, r) - h(c, r)) * tx;
        let foot = h(c, r + 1) + (h(c + 1, r + 1) - h(c, r + 1)) * tx;
        top + (foot - top) * tz
    }
}

/// **The contours' levels over ground from `lowest` to `highest`**, as
/// multiples of `interval`: from the first over the plane, as before the
/// relief, or where the relief's troughs dip under it from the lowest
/// level they reach, the plane's own level included.
#[must_use]
pub fn levels(lowest: f32, highest: f32, interval: f32) -> std::ops::RangeInclusive<i32> {
    let first = if lowest < 0.0 {
        (lowest / interval).ceil() as i32
    } else {
        1
    };
    first..=(highest / interval).floor() as i32
}

/// **`MERCS_RADAR_RELIEF=off`**: the map of the support alone over the
/// plane, as before it showed the relief, to compare; anything else, or
/// unset, the relief under it.
#[must_use]
pub fn shows_relief() -> bool {
    !std::env::var("MERCS_RADAR_RELIEF").is_ok_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "support"
        )
    })
}

/// `MERCS_CONTOUR_METRES=<m>`: the contours every that many metres whatever
/// the mission's ground, to compare intervals.
fn contour_lever() -> Option<f32> {
    static LEVER: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *LEVER.get_or_init(|| {
        std::env::var("MERCS_CONTOUR_METRES")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|m| *m >= 1.0)
    })
}

/// **The ground about the player, as the radar turns it**: the heights,
/// where the player stands and which way the radar's up points (the legs'
/// forward in the plan, as the contacts are turned).
#[derive(Debug, Clone)]
pub struct Ground {
    pub heights: Arc<Heights>,
    /// The player's `x` and `z`.
    pub at: [f32; 2],
    /// The radar's up in the plan, `x` and `z`, of unit length.
    pub forward: [f32; 2],
}

type DiscLevel = (i32, Vec<[[f32; 2]; 2]>);

/// North-fixed contour segments for the HUD disc. Snap the centre every
/// quarter-reach, leaving space for the rim beyond the contact marks. Adjacent patches
/// sample the same lattice, so crossing a boundary leaves the lines in place.
/// This cache lives with the scene, independent of the MFD texture atlas.
struct DiscPatch {
    centre: [f32; 2],
    reach: f32,
    lines: Vec<DiscLevel>,
}

impl Ground {
    pub fn disc_lines(&self, reach: f32, mut draw: impl FnMut(i32, [[f32; 2]; 2])) {
        let centre = self
            .at
            .map(|x| (x / (reach * 0.25)).round() * (reach * 0.25));
        let mut cache = self.heights.disc.lock().expect("HUD contour cache");
        if cache
            .as_ref()
            .is_none_or(|p| p.centre != centre || p.reach != reach)
        {
            const SIDE: usize = 81;
            let step = reach / 32.0;
            let world =
                |[x, z]: [f32; 2]| [centre[0] + (x - 40.0) * step, centre[1] + (z - 40.0) * step];
            let mut samples = Vec::with_capacity(SIDE * SIDE);
            for row in 0..SIDE {
                for col in 0..SIDE {
                    let [x, z] = world([col as f32, row as f32]);
                    samples.push(self.heights.at(x, z));
                }
            }
            let interval = self.heights.interval();
            let indices = levels(self.heights.lowest(), self.heights.highest(), interval);
            let values: Vec<_> = indices.clone().map(|i| i as f32 * interval).collect();
            let mut traced = contours_at_levels(&samples, SIDE, SIDE, &values);
            for point in traced.iter_mut().flatten().flatten() {
                *point = world(*point);
            }
            *cache = Some(DiscPatch {
                centre,
                reach,
                lines: indices.zip(traced).collect(),
            });
        }
        if let Some(patch) = cache.as_ref() {
            for (level, segments) in &patch.lines {
                for &segment in segments {
                    draw(*level, segment);
                }
            }
        }
    }

    /// The height `east` and `north` of the player in the radar's frame
    /// (world units), the inverse of `mercs_app::hud::radar_frame`.
    #[must_use]
    pub fn at(&self, east: f32, north: f32) -> f32 {
        let [fx, fz] = self.forward;
        let dx = -east * fz + north * fx;
        let dz = east * fx + north * fz;
        self.heights.at(self.at[0] + dx, self.at[1] + dz)
    }
}

/// **A level's contour through a grid of samples**, by marching squares:
/// the segments, in the grid's own coordinates (a sample's column and row),
/// where the surface crosses `level`, each cell's crossings joined in pairs
/// (a saddle split by the cell's middle). The reference the radar's
/// [`contours_at_levels`] is held to; the radar draws with that.
#[cfg(test)]
#[must_use]
pub fn contours(samples: &[f32], cols: usize, rows: usize, level: f32) -> Vec<[[f32; 2]; 2]> {
    let mut segments = Vec::new();
    if cols < 2 || rows < 2 {
        return segments;
    }
    let at = |c: usize, r: usize| samples[r * cols + c];
    for r in 0..rows - 1 {
        for c in 0..cols - 1 {
            // Corners clockwise from the top left, and the edges between.
            let v = [at(c, r), at(c + 1, r), at(c + 1, r + 1), at(c, r + 1)];
            // **A cell wholly on one side of the level has no crossing**,
            // as most cells at most levels are: passed over before anything
            // else is worked out. This tracer was most of the dash's CPU
            // time (task B4), a crossing list allocated for every cell at
            // every level; the segments are the same, in the same order.
            let above = v.map(|corner| corner >= level);
            if above == [true; 4] || above == [false; 4] {
                continue;
            }
            cell_segments(v, c, r, level, &mut segments);
        }
    }
    segments
}

/// **Every level's contours in one pass over the grid** (2026-10-12): for
/// each of `levels`, ascending, exactly [`contours`]'s segments in its
/// order. [`contours`] walks every cell once a level, and the dash's radar
/// asks for 17-18 levels over 65 x 49 samples every frame (about 0.18 ms on
/// the owner's recorded fight); here each cell is visited once and handed
/// only the levels between its lowest corner and its highest, with the same
/// crossings worked out the same way, so the segments are the same bits.
#[must_use]
pub fn contours_at_levels(
    samples: &[f32],
    cols: usize,
    rows: usize,
    levels: &[f32],
) -> Vec<Vec<[[f32; 2]; 2]>> {
    let mut by_level = vec![Vec::new(); levels.len()];
    if cols < 2 || rows < 2 {
        return by_level;
    }
    let at = |c: usize, r: usize| samples[r * cols + c];
    for r in 0..rows - 1 {
        for c in 0..cols - 1 {
            let v = [at(c, r), at(c + 1, r), at(c + 1, r + 1), at(c, r + 1)];
            // A corner with no height is under every level in [`contours`]'
            // test and in no extreme here, so its cell takes that test.
            if v.iter().any(|corner| corner.is_nan()) {
                for (index, &level) in levels.iter().enumerate() {
                    let above = v.map(|corner| corner >= level);
                    if above != [true; 4] && above != [false; 4] {
                        cell_segments(v, c, r, level, &mut by_level[index]);
                    }
                }
                continue;
            }
            let low = v.iter().copied().fold(f32::INFINITY, f32::min);
            let high = v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            // A level crosses the cell when some corner is under it and some
            // at or over it: above the lowest corner, at or under the
            // highest ([`contours`]' own test, on the extremes).
            let first = levels.partition_point(|&level| level <= low);
            let last = levels.partition_point(|&level| level <= high);
            for (index, &level) in levels.iter().enumerate().take(last).skip(first) {
                cell_segments(v, c, r, level, &mut by_level[index]);
            }
        }
    }
    by_level
}

/// One cell's segments at `level`, its corners `v` clockwise from the top
/// left of cell (`c`, `r`), where the level crosses it.
fn cell_segments(v: [f32; 4], c: usize, r: usize, level: f32, segments: &mut Vec<[[f32; 2]; 2]>) {
    let p = [
        [c as f32, r as f32],
        [c as f32 + 1.0, r as f32],
        [c as f32 + 1.0, r as f32 + 1.0],
        [c as f32, r as f32 + 1.0],
    ];
    let mut crossings = [[0.0f32; 2]; 4];
    let mut found = 0;
    for e in 0..4 {
        let (a, b) = (v[e], v[(e + 1) % 4]);
        if (a >= level) != (b >= level) {
            let t = (level - a) / (b - a);
            let (pa, pb) = (p[e], p[(e + 1) % 4]);
            crossings[found] = [pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t];
            found += 1;
        }
    }
    match found {
        2 => segments.push([crossings[0], crossings[1]]),
        4 => {
            // A saddle: the cell's middle decides which pairs join.
            let high = (v.iter().sum::<f32>() / 4.0) >= level;
            if high == (v[0] >= level) {
                segments.push([crossings[0], crossings[3]]);
                segments.push([crossings[1], crossings[2]]);
            } else {
                segments.push([crossings[0], crossings[1]]);
                segments.push([crossings[2], crossings[3]]);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use mercs_sim::movement::Vector3;
    use mercs_sim::support::SupportBox;

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// A square hill 40 metres high, a pyramid of four triangles about the
    /// origin, 200 metres across its foot; and a box 30 metres high away
    /// from it.
    pub(crate) fn hill_and_building() -> SupportSurface {
        let (h, e) = (4_000.0, 10_000.0);
        let top = v(0.0, h, 0.0);
        let corners = [v(-e, 0.0, -e), v(e, 0.0, -e), v(e, 0.0, e), v(-e, 0.0, e)];
        let polygons = (0..4)
            .map(|k| [corners[k], corners[(k + 1) % 4], top])
            .collect();
        let building = SupportBox {
            min_x: 30_000.0,
            max_x: 34_000.0,
            min_z: -2_000.0,
            max_z: 2_000.0,
            top: 3_000.0,
        };
        SupportSurface::new(vec![building], polygons)
    }

    #[test]
    fn the_grid_holds_the_hill_and_the_building() {
        let heights = Heights::from_support(&hill_and_building()).expect("a grid");
        let peak = heights.at(0.0, 0.0);
        assert!((peak - 4_000.0).abs() < 600.0, "the peak reads {peak}");
        let half = heights.at(5_000.0, 0.0);
        assert!((half - 2_000.0).abs() < 600.0, "half way up reads {half}");
        assert!(heights.at(32_000.0, 0.0) > 2_000.0, "the building's top");
        assert_eq!(heights.at(20_000.0, 20_000.0), 0.0, "the plane between");
        assert_eq!(heights.at(1e7, 1e7), 0.0, "off the grid");
    }

    /// **Ten metres on every map**, whatever its ground.
    #[test]
    fn the_interval_is_ten_metres() {
        let heights = Heights::from_support(&hill_and_building()).expect("a grid");
        if contour_lever().is_none() {
            assert_eq!(heights.interval(), 1_000.0);
        }
    }

    #[test]
    fn an_empty_support_has_no_grid() {
        assert!(Heights::from_support(&SupportSurface::default()).is_none());
    }

    /// **Over the relief** (the owner: "ensure that the MFD map shows the
    /// topology of our ground relief"): a relief a trough below the plane to
    /// the west and a rise to the east; the grid reaches it about where the
    /// actors start though the support is empty, the higher of the relief
    /// and the support wins (the hill over a trough, the relief over the
    /// building's foot), and the levels take the trough's under the plane.
    #[test]
    fn the_grid_holds_the_relief_under_the_support() {
        // 15 m down at x = -100 km, 25 m up at x = +100 km.
        let relief = |x: f32, _z: f32| {
            (x / 100_000.0).clamp(-1.0, 1.0) * if x < 0.0 { 1_500.0 } else { 2_500.0 }
        };
        let far = [[-150_000.0, 0.0], [150_000.0, 0.0]];
        let open = Heights::of_ground(&SupportSurface::default(), Some(&relief), &far)
            .expect("the relief makes a grid where the support is empty");
        assert!(
            (open.at(-150_000.0, 0.0) + 1_500.0).abs() < 50.0,
            "the trough"
        );
        assert!((open.at(150_000.0, 0.0) - 2_500.0).abs() < 50.0, "the rise");
        assert!(open.lowest() < -1_400.0 && open.highest() > 2_400.0);
        assert!(
            Heights::of_ground(&SupportSurface::default(), Some(&relief), &[]).is_none(),
            "nowhere to reach about, no grid"
        );
        let both = Heights::of_ground(&hill_and_building(), Some(&relief), &far).expect("a grid");
        let peak = both.at(0.0, 0.0);
        assert!(
            (peak - 4_000.0).abs() < 600.0,
            "the hill over the relief reads {peak}"
        );
        assert!(both.at(32_000.0, 0.0) > 2_000.0, "the building's top");
        // Without the relief, today's grid to the bit.
        let plain = Heights::from_support(&hill_and_building()).expect("a grid");
        let same = Heights::of_ground(&hill_and_building(), None, &far).expect("a grid");
        assert_eq!(plain.heights, same.heights);
        assert_eq!((plain.lowest(), same.lowest()), (0.0, 0.0));
    }

    /// **The levels**: from 10 m up over ground that never dips under the
    /// plane, as before the relief; from the trough's lowest level, the
    /// plane's included, where it does.
    #[test]
    fn the_levels_reach_under_the_plane_only_for_a_trough() {
        assert_eq!(levels(0.0, 4_500.0, 1_000.0), 1..=4);
        assert_eq!(levels(-1_500.0, 2_500.0, 1_000.0), -1..=2);
        assert_eq!(levels(-2_000.0, 0.0, 1_000.0), -2..=0);
    }

    /// **A contour closes round a peak**: every crossing on a level of a
    /// cone is at its radius, and each end is shared by two segments.
    #[test]
    fn a_contour_rings_a_peak() {
        let (cols, rows) = (21usize, 21usize);
        let samples: Vec<f32> = (0..rows)
            .flat_map(|r| {
                (0..cols).map(move |c| {
                    let (x, y) = (c as f32 - 10.0, r as f32 - 10.0);
                    10.0 - x.hypot(y)
                })
            })
            .collect();
        let ring = contours(&samples, cols, rows, 5.0);
        assert!(ring.len() > 16, "{} segments", ring.len());
        for [a, b] in &ring {
            for p in [a, b] {
                let r = (p[0] - 10.0).hypot(p[1] - 10.0);
                assert!((r - 5.0).abs() < 0.3, "a crossing at {r}");
            }
        }
        assert!(
            contours(&samples, cols, rows, 20.0).is_empty(),
            "above the peak"
        );
    }

    /// **Turned as the radar turns**: dead ahead of a player facing `+x`
    /// is `+x` in the world.
    #[test]
    fn the_ground_turns_with_the_radar() {
        let heights = Arc::new(Heights::from_support(&hill_and_building()).expect("a grid"));
        let ground = Ground {
            heights,
            at: [-20_000.0, 0.0],
            forward: [1.0, 0.0],
        };
        assert!(ground.at(0.0, 20_000.0) > 3_000.0, "the peak dead ahead");
        assert_eq!(ground.at(20_000.0, 0.0), 0.0, "nothing to the right");
    }

    /// The tracer as it stood before task B4, a crossing list allocated for
    /// every cell: the reference the faster one must equal.
    fn contours_as_before(
        samples: &[f32],
        cols: usize,
        rows: usize,
        level: f32,
    ) -> Vec<[[f32; 2]; 2]> {
        let mut segments = Vec::new();
        if cols < 2 || rows < 2 {
            return segments;
        }
        let at = |c: usize, r: usize| samples[r * cols + c];
        for r in 0..rows - 1 {
            for c in 0..cols - 1 {
                let v = [at(c, r), at(c + 1, r), at(c + 1, r + 1), at(c, r + 1)];
                let p = [
                    [c as f32, r as f32],
                    [c as f32 + 1.0, r as f32],
                    [c as f32 + 1.0, r as f32 + 1.0],
                    [c as f32, r as f32 + 1.0],
                ];
                let mut crossings: Vec<[f32; 2]> = Vec::with_capacity(4);
                for e in 0..4 {
                    let (a, b) = (v[e], v[(e + 1) % 4]);
                    if (a >= level) != (b >= level) {
                        let t = (level - a) / (b - a);
                        let (pa, pb) = (p[e], p[(e + 1) % 4]);
                        crossings.push([pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t]);
                    }
                }
                match crossings.len() {
                    2 => segments.push([crossings[0], crossings[1]]),
                    4 => {
                        let high = (v.iter().sum::<f32>() / 4.0) >= level;
                        if high == (v[0] >= level) {
                            segments.push([crossings[0], crossings[3]]);
                            segments.push([crossings[1], crossings[2]]);
                        } else {
                            segments.push([crossings[0], crossings[1]]);
                            segments.push([crossings[2], crossings[3]]);
                        }
                    }
                    _ => {}
                }
            }
        }
        segments
    }

    /// **The tracer traces what it always did, to the bit** (task B4): over
    /// grids of random heights on a few whole levels (so corners sit
    /// exactly on a level, and saddles come), with a NaN among them, every
    /// level's segments in the same order with the same coordinates.
    #[test]
    fn the_faster_tracer_traces_the_same_segments() {
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let (cols, rows) = (37usize, 29usize);
        let mut segments = 0;
        for grid in 0..40 {
            let samples: Vec<f32> = (0..cols * rows)
                .map(|i| {
                    let n = next();
                    if grid % 7 == 3 && i == 100 {
                        f32::NAN
                    } else if n % 3 == 0 {
                        (n % 5) as f32 * 10.0
                    } else {
                        (n % 50_000) as f32 / 1000.0
                    }
                })
                .collect();
            for level in [0.0, 5.0, 10.0, 12.5, 20.0, 30.0, 40.0, 49.0] {
                let new = contours(&samples, cols, rows, level);
                let old = contours_as_before(&samples, cols, rows, level);
                let bits = |s: &[[[f32; 2]; 2]]| {
                    s.iter()
                        .flat_map(|seg| seg.iter().flatten().map(|v| v.to_bits()))
                        .collect::<Vec<_>>()
                };
                let (new_bits, old_bits) = (bits(&new), bits(&old));
                assert!(
                    new_bits == old_bits,
                    "grid {grid}, level {level}: {} coordinates against {}, the first differing at {:?}",
                    new_bits.len(),
                    old_bits.len(),
                    new_bits.iter().zip(&old_bits).position(|(a, b)| a != b)
                );
                segments += new.len();
            }
        }
        // A control that the grids cross their levels at all.
        assert!(segments > 10_000, "{segments} segments");
    }

    /// **Every level at once traces what each level alone does, to the bit**
    /// (2026-10-12): the same grids, NaN and corners on a level among them,
    /// each level's segments in [`contours`]' order with its coordinates.
    #[test]
    fn all_levels_at_once_trace_each_levels_segments() {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let (cols, rows) = (37usize, 29usize);
        let levels = [0.0, 5.0, 10.0, 12.5, 20.0, 30.0, 40.0, 49.0];
        let bits = |s: &[[[f32; 2]; 2]]| {
            s.iter()
                .flat_map(|seg| seg.iter().flatten().map(|v| v.to_bits()))
                .collect::<Vec<_>>()
        };
        let mut segments = 0;
        for grid in 0..40 {
            let samples: Vec<f32> = (0..cols * rows)
                .map(|i| {
                    let n = next();
                    if grid % 7 == 3 && (i == 100 || i == 101) {
                        f32::NAN
                    } else if n % 3 == 0 {
                        (n % 5) as f32 * 10.0
                    } else {
                        (n % 50_000) as f32 / 1000.0
                    }
                })
                .collect();
            let all = contours_at_levels(&samples, cols, rows, &levels);
            assert_eq!(all.len(), levels.len());
            for (level, at_once) in levels.iter().zip(&all) {
                let alone = contours(&samples, cols, rows, *level);
                assert!(
                    bits(at_once) == bits(&alone),
                    "grid {grid}, level {level}: {} segments against {}",
                    at_once.len(),
                    alone.len()
                );
                segments += alone.len();
            }
        }
        assert!(segments > 10_000, "{segments} segments");
        assert!(
            contours_at_levels(&[1.0; 4], 1, 4, &levels)
                .iter()
                .all(Vec::is_empty)
        );
    }
}
