//! **The far ground's tally, frame by frame** (L12c, the owner's Q2 of stage
//! 10: "it's possible that our LODs on the terrain aren't making a difference
//! yet or perhaps it's not working as expected?").
//!
//! `MERCS_GROUND_TALLY=<file>` writes one JSON line for every frame the
//! hardware device composes (a flight's window, a self-test, a replay, a
//! review probe's views): the mission tick and the view's eye; for the view
//! and for each shadow cascade, the resident world's draws and triangles
//! handed to the device, those of the remade terrain sheets apart, and of a
//! sheet with levels (L12, [`crate::resident_world::sheet_level_cells`]) the
//! cells drawn at each level, still or morphing, their triangles, and what
//! the same cells would have taken at the full level. Once, as the world goes
//! up, a line of the world's resident vertex and index bytes by kind and
//! level. With `MERCS_GROUND_TALLY_GPU=1` as well, the device's own counts of
//! the frame's work (`crate::hardware::gpu_counts`) join each line.
//!
//! **Counts, never times.** Nothing here changes a draw or a pixel: the
//! tally reads what the frame recorded. Off (the default) it costs one
//! cached check a call.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::OnceLock;

/// `MERCS_GROUND_TALLY=<file>`: the per-frame lines go there (UTF-8).
pub const LEVER: &str = "MERCS_GROUND_TALLY";

/// The cell buckets, in the order a line prints them: the full level still
/// (nearer than 500 m), the full level morphing toward the first (500-900 m),
/// the first level still, the first morphing toward the second
/// (1,400-2,200 m), the coarsest.
pub const BUCKETS: [&str; 5] = ["l0", "l0_morph", "l1", "l1_morph", "l2"];

/// What one context recorded in a frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Every resident world draw and its triangles.
    pub draws: u64,
    pub triangles: u64,
    /// Those of the remade terrain sheets.
    pub sheet_draws: u64,
    pub sheet_triangles: u64,
    /// A sheet with levels: its cells drawn in each of [`BUCKETS`], their
    /// triangles, and the same cells' triangles at the full level.
    pub cells: [u64; 5],
    pub cell_triangles: [u64; 5],
    pub cell_full_triangles: u64,
    /// L12d: the same cells' triangles at the level drawn, whole (what the
    /// cells hand over without `MERCS_SHEET_SUBCELLS`).
    pub cell_whole_triangles: [u64; 5],
    /// L12d: of [`Self::cell_triangles`], those whose own box (corners and
    /// morph targets) the view's frustum or the cascade's slab keeps.
    pub cell_seen_triangles: [u64; 5],
    /// L12d: the relief ground's triangles in the tiles the view keeps, and
    /// of them those with every corner at least [`UNDER`] below a remade
    /// sheet's surface ([`sheet_surface`]), drawn under the sheet.
    pub relief_triangles: u64,
    pub relief_under_sheet: u64,
    /// L12g: the relief tiles drawn (a cascade's as well as the view's).
    pub relief_tiles: u64,
    /// L12g, a cascade's: the remade sheets the gather's sphere test turned
    /// away, and of them those whose own box the cascade keeps.
    pub sheets_sphere_culled: u64,
    pub sheets_box_kept: u64,
    /// L12g: the relief tiles a remade sheet covers that this context left
    /// out (`crate::relief_under_sheets`: a view's sight, a cascade's shade).
    pub relief_tiles_left_out: u64,
    /// L12g, a cascade's: the tiles its shade judged, by verdict
    /// (`crate::relief_under_sheets::Judged`): uncovered, kept by the box,
    /// kept by a border, left out.
    pub relief_judged: [u64; 4],
    /// L12g, a cascade's: the tiles wholly in the floor's plane its box
    /// holds, which it never draws (N18), and of them those a sheet covers.
    pub relief_flat: [u64; 2],
}

impl Counts {
    fn json(&self) -> String {
        let list = |v: &[u64; 5]| v.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        format!(
            "{{\"draws\":{},\"triangles\":{},\"sheet_draws\":{},\"sheet_triangles\":{},\"cells\":[{}],\"cell_triangles\":[{}],\"cell_full_triangles\":{},\"cell_whole_triangles\":[{}],\"cell_seen_triangles\":[{}],\"relief_triangles\":{},\"relief_under_sheet\":{},\"relief_tiles\":{},\"sheets_sphere_culled\":{},\"sheets_box_kept\":{},\"relief_tiles_left_out\":{},\"relief_judged\":[{}],\"relief_flat\":[{},{}]}}",
            self.draws,
            self.triangles,
            self.sheet_draws,
            self.sheet_triangles,
            list(&self.cells),
            list(&self.cell_triangles),
            self.cell_full_triangles,
            list(&self.cell_whole_triangles),
            list(&self.cell_seen_triangles),
            self.relief_triangles,
            self.relief_under_sheet,
            self.relief_tiles,
            self.sheets_sphere_culled,
            self.sheets_box_kept,
            self.relief_tiles_left_out,
            self.relief_judged.map(|v| v.to_string()).join(","),
            self.relief_flat[0],
            self.relief_flat[1]
        )
    }
}

/// The bucket a cell drawn at `level` with `fraction` toward the next falls
/// in ([`BUCKETS`]).
#[must_use]
pub fn bucket(level: usize, fraction: f32) -> usize {
    match level {
        0 if fraction > 0.0 => 1,
        0 => 0,
        1 if fraction > 0.0 => 3,
        1 => 2,
        _ => 4,
    }
}

#[derive(Default)]
struct State {
    /// The shadow cascade recording, `None` for the view (both eyes of a
    /// headset share its gather).
    cascade: Option<usize>,
    view: Counts,
    cascades: Vec<Counts>,
    eye: Option<[f32; 3]>,
    frames: u64,
    tick: i32,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn file() -> Option<&'static std::sync::Mutex<std::fs::File>> {
    static FILE: OnceLock<Option<std::sync::Mutex<std::fs::File>>> = OnceLock::new();
    FILE.get_or_init(|| {
        let path = std::env::var(LEVER).ok().filter(|v| !v.trim().is_empty())?;
        match std::fs::File::create(path.trim()) {
            Ok(mut file) => {
                println!(
                    "ground tally: every composed frame's world draws, sheet cells by level and triangles to {} (L12c, {LEVER})",
                    path.trim()
                );
                let names: Vec<String> = BUCKETS.iter().map(|b| format!("\"{b}\"")).collect();
                let _ = writeln!(file, "{{\"buckets\":[{}]}}", names.join(","));
                Some(std::sync::Mutex::new(file))
            }
            Err(error) => {
                println!("ground tally: could not write {}: {error}", path.trim());
                None
            }
        }
    })
    .as_ref()
}

/// Whether the tally is on (the lever names a file it could open).
#[must_use]
pub fn on() -> bool {
    file().is_some()
}

fn write_line(line: &str) {
    if let Some(file) = file()
        && let Ok(mut file) = file.lock()
    {
        let _ = writeln!(file, "{line}");
    }
}

/// **Record a cascade's casters, not the view's**, until the guard drops.
#[must_use]
pub fn cascade(index: usize) -> ContextGuard {
    if on() {
        STATE.with(|s| s.borrow_mut().cascade = Some(index));
    }
    ContextGuard
}

/// Puts the context back to the view as it drops.
pub struct ContextGuard;

impl Drop for ContextGuard {
    fn drop(&mut self) {
        if on() {
            STATE.with(|s| s.borrow_mut().cascade = None);
        }
    }
}

fn with_counts(f: impl FnOnce(&mut Counts)) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        match s.cascade {
            None => f(&mut s.view),
            Some(i) => {
                if s.cascades.len() <= i {
                    s.cascades.resize(i + 1, Counts::default());
                }
                f(&mut s.cascades[i]);
            }
        }
    });
}

/// A resident world draw of `triangles`, a remade sheet's or not.
pub fn draw(sheet: bool, triangles: usize) {
    if !on() {
        return;
    }
    with_counts(|c| {
        c.draws += 1;
        c.triangles += triangles as u64;
        if sheet {
            c.sheet_draws += 1;
            c.sheet_triangles += triangles as u64;
        }
    });
}

/// A sheet's cell drawn at `level`, `fraction` toward the next, handing
/// over `triangles` of its `whole` at that level, which at the full level
/// would have been `full`; `seen` of them with their own box in view, where
/// the cells kept each triangle's box (L12d).
pub fn cell(
    level: usize,
    fraction: f32,
    triangles: usize,
    whole: usize,
    full: usize,
    seen: Option<usize>,
) {
    if !on() {
        return;
    }
    let b = bucket(level, fraction);
    with_counts(|c| {
        c.cells[b] += 1;
        c.cell_triangles[b] += triangles as u64;
        c.cell_full_triangles += full as u64;
        c.cell_whole_triangles[b] += whole as u64;
        c.cell_seen_triangles[b] += seen.unwrap_or(triangles) as u64;
    });
}

/// How far below a sheet's surface (world units, centimetres) every corner
/// of a relief triangle must lie to count as drawn under it (L12d): a metre,
/// over the sheet's height at the middle of a [`SURFACE_CELL`] square.
pub const UNDER: f32 = 100.0;

/// The squares a sheet's surface is sampled on (world units): 4 m.
pub const SURFACE_CELL: f32 = 400.0;

/// **A remade sheet's surface in plan** (L12d): over its box, the top
/// height of the sheet at each [`SURFACE_CELL`] square's middle, `NaN`
/// where no triangle of it covers the middle.
struct Surface {
    low: [f32; 2],
    high: [f32; 2],
    across: usize,
    heights: Vec<f32>,
}

impl Surface {
    fn height(&self, x: f32, z: f32) -> f32 {
        if x < self.low[0] || z < self.low[1] || x >= self.high[0] || z >= self.high[1] {
            return f32::NAN;
        }
        let i = ((x - self.low[0]) / SURFACE_CELL) as usize;
        let j = ((z - self.low[1]) / SURFACE_CELL) as usize;
        self.heights
            .get(j * self.across + i)
            .copied()
            .unwrap_or(f32::NAN)
    }
}

fn surfaces() -> &'static std::sync::Mutex<Vec<Surface>> {
    static SURFACES: OnceLock<std::sync::Mutex<Vec<Surface>>> = OnceLock::new();
    SURFACES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

/// **A remade sheet's full level, placed** (L12d), for the relief census:
/// sampled in plan on [`SURFACE_CELL`] squares, the top surface kept.
pub fn sheet_surface(triangles: &[[mercs_render::math::Vec3; 3]]) {
    if !on() || triangles.is_empty() {
        return;
    }
    let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    for t in triangles {
        for p in t {
            low = [low[0].min(p.x), low[1].min(p.z)];
            high = [high[0].max(p.x), high[1].max(p.z)];
        }
    }
    let across = ((high[0] - low[0]) / SURFACE_CELL).ceil() as usize + 1;
    let down = ((high[1] - low[1]) / SURFACE_CELL).ceil() as usize + 1;
    let mut heights = vec![f32::NAN; across * down];
    for t in triangles {
        let (a, b, c) = (t[0], t[1], t[2]);
        let det = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
        if det.abs() < 1e-6 {
            continue;
        }
        let x0 = ((a.x.min(b.x).min(c.x) - low[0]) / SURFACE_CELL)
            .floor()
            .max(0.0) as usize;
        let x1 = ((a.x.max(b.x).max(c.x) - low[0]) / SURFACE_CELL).ceil() as usize;
        let z0 = ((a.z.min(b.z).min(c.z) - low[1]) / SURFACE_CELL)
            .floor()
            .max(0.0) as usize;
        let z1 = ((a.z.max(b.z).max(c.z) - low[1]) / SURFACE_CELL).ceil() as usize;
        for j in z0..z1.min(down) {
            for i in x0..x1.min(across) {
                let x = low[0] + (i as f32 + 0.5) * SURFACE_CELL;
                let z = low[1] + (j as f32 + 0.5) * SURFACE_CELL;
                let u = ((x - a.x) * (c.z - a.z) - (c.x - a.x) * (z - a.z)) / det;
                let v = ((b.x - a.x) * (z - a.z) - (x - a.x) * (b.z - a.z)) / det;
                if u < 0.0 || v < 0.0 || u + v > 1.0 {
                    continue;
                }
                let y = a.y + (b.y - a.y) * u + (c.y - a.y) * v;
                let h = &mut heights[j * across + i];
                if h.is_nan() || y > *h {
                    *h = y;
                }
            }
        }
    }
    if let Ok(mut s) = surfaces().lock() {
        s.push(Surface {
            low,
            high: [
                low[0] + across as f32 * SURFACE_CELL,
                low[1] + down as f32 * SURFACE_CELL,
            ],
            across,
            heights,
        });
    }
}

/// **A relief ground tile the view draws** (L12d): its corner `(x0, z0)`,
/// its vertex `step` and its `side` by `side` heights (row by row along
/// `z`), split as `relief_ground::drawn_height_in` splits a cell. Counts its
/// triangles and those drawn under a remade sheet.
pub fn relief_tile(corner: (f64, f64), step: f64, side: usize, heights: &[f32]) {
    if !on() || side < 2 || heights.len() < side * side {
        return;
    }
    let size = step * (side - 1) as f64;
    let mut triangles = 0u64;
    let mut under = 0u64;
    if let Ok(all) = surfaces().lock() {
        let near: Vec<&Surface> = all
            .iter()
            .filter(|s| {
                (corner.0 as f32) < s.high[0]
                    && ((corner.0 + size) as f32) > s.low[0]
                    && (corner.1 as f32) < s.high[1]
                    && ((corner.1 + size) as f32) > s.low[1]
            })
            .collect();
        let hidden = |i: usize, j: usize| {
            let x = (corner.0 + i as f64 * step) as f32;
            let z = (corner.1 + j as f64 * step) as f32;
            let h = heights[j * side + i];
            near.iter().any(|s| h + UNDER < s.height(x, z))
        };
        for j in 0..side - 1 {
            for i in 0..side - 1 {
                triangles += 2;
                if near.is_empty() {
                    continue;
                }
                let (a, b, c, d) = (
                    hidden(i, j),
                    hidden(i + 1, j),
                    hidden(i, j + 1),
                    hidden(i + 1, j + 1),
                );
                under += u64::from(a && b && c) + u64::from(b && c && d);
            }
        }
    }
    with_counts(|c| {
        c.relief_triangles += triangles;
        c.relief_under_sheet += under;
        c.relief_tiles += 1;
    });
}

/// **A relief tile a remade sheet covers, left out** (L12g).
pub fn relief_left_out() {
    if !on() {
        return;
    }
    with_counts(|c| c.relief_tiles_left_out += 1);
}

/// **A tile wholly in the floor's plane a cascade's box holds** (L12g),
/// `covered` whether a sheet covers it.
pub fn relief_flat(covered: bool) {
    if !on() {
        return;
    }
    with_counts(|c| {
        c.relief_flat[0] += 1;
        c.relief_flat[1] += u64::from(covered);
    });
}

/// **A cascade's verdict on a relief tile** (L12g), its index in
/// [`Counts::relief_judged`].
pub fn relief_judged(verdict: usize) {
    if !on() {
        return;
    }
    with_counts(|c| {
        if let Some(n) = c.relief_judged.get_mut(verdict) {
            *n += 1;
        }
    });
}

/// **A remade sheet a cascade's gather turned away by its sphere** (L12g),
/// `kept` whether the cascade's cull keeps its own box.
pub fn sheet_sphere_culled(kept: bool) {
    if !on() {
        return;
    }
    with_counts(|c| {
        c.sheets_sphere_culled += 1;
        c.sheets_box_kept += u64::from(kept);
    });
}

/// The view's eye, the first a frame records.
pub fn eye(at: [f32; 3]) {
    if !on() {
        return;
    }
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.cascade.is_none() && s.eye.is_none() {
            s.eye = Some(at);
        }
    });
}

/// **The world's resident bytes**, once as it goes up: `kinds` are a name
/// and a face count each; a face is three vertices of `stride` bytes and
/// three four-byte indices.
pub fn resident(kinds: &[(&str, usize)], stride: usize) {
    if !on() {
        return;
    }
    let mut line = String::from("{\"resident\":{");
    let mut total = 0usize;
    for (i, (name, faces)) in kinds.iter().enumerate() {
        let bytes = faces * 3 * (stride + 4);
        total += bytes;
        let _ = write!(
            line,
            "{}\"{name}\":{{\"faces\":{faces},\"bytes\":{bytes}}}",
            if i == 0 { "" } else { "," }
        );
    }
    let _ = write!(line, "}},\"resident_bytes\":{total},\"stride\":{stride}}}");
    write_line(&line);
}

/// **A frame begins at `tick`**: the frame before is written, with the
/// device's counts for it where they were asked for.
pub fn frame(tick: i32) {
    if !on() {
        return;
    }
    let gpu = crate::hardware::gpu_counts::take();
    if let Some(line) = crate::hardware::gpu_counts::take_memory() {
        write_line(&line);
    }
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let frames = s.frames;
        s.frames += 1;
        let previous = std::mem::replace(&mut s.tick, tick);
        if frames == 0 {
            s.eye = None;
            s.view = Counts::default();
            s.cascades.clear();
            return;
        }
        let eye = s
            .eye
            .take()
            .map_or_else(|| "null".to_owned(), |e| format!("[{},{},{}]", e[0], e[1], e[2]));
        let view = std::mem::take(&mut s.view);
        let cascades: Vec<String> = std::mem::take(&mut s.cascades)
            .iter()
            .map(Counts::json)
            .collect();
        let gpu: Vec<String> = gpu
            .iter()
            .map(|(name, v)| {
                format!(
                    "\"{name}\":{{\"vertices\":{},\"primitives_in\":{},\"primitives_out\":{},\"fragments\":{},\"samples\":{},\"stretches\":{}}}",
                    v[0], v[1], v[2], v[3], v[4], v[5]
                )
            })
            .collect();
        let notes: Vec<String> = crate::hardware::gpu_counts::take_notes()
            .iter()
            .map(|(name, v)| format!("\"{name}\":{v}"))
            .collect();
        write_line(&format!(
            "{{\"frame\":{},\"tick\":{previous},\"eye\":{eye},\"view\":{},\"cascades\":[{}],\"gpu\":{{{}}},\"notes\":{{{}}}}}",
            frames - 1,
            view.json(),
            cascades.join(","),
            gpu.join(","),
            notes.join(",")
        ));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The buckets follow W5b's bands: a fraction above zero is a morph.
    #[test]
    fn a_cell_falls_in_its_levels_bucket() {
        assert_eq!(bucket(0, 0.0), 0);
        assert_eq!(bucket(0, 0.3), 1);
        assert_eq!(bucket(1, 0.0), 2);
        assert_eq!(bucket(1, 1e-6), 3);
        assert_eq!(bucket(2, 0.0), 4);
        assert_eq!(BUCKETS[bucket(1, 0.5)], "l1_morph");
    }

    /// A line lists every bucket in order.
    #[test]
    fn counts_print_every_bucket() {
        let c = Counts {
            draws: 3,
            triangles: 30,
            sheet_draws: 2,
            sheet_triangles: 20,
            cells: [1, 2, 3, 4, 5],
            cell_triangles: [10, 0, 0, 0, 50],
            cell_full_triangles: 99,
            cell_whole_triangles: [12, 0, 0, 0, 50],
            cell_seen_triangles: [4, 0, 0, 0, 20],
            relief_triangles: 512,
            relief_under_sheet: 128,
            relief_tiles: 2,
            sheets_sphere_culled: 5,
            sheets_box_kept: 1,
            relief_tiles_left_out: 3,
            relief_judged: [4, 3, 2, 1],
            relief_flat: [6, 5],
        };
        let json = c.json();
        assert!(json.contains("\"relief_under_sheet\":128"), "{json}");
        assert!(json.contains("\"relief_tiles\":2"), "{json}");
        assert!(json.contains("\"sheets_box_kept\":1"), "{json}");
        assert!(json.contains("\"relief_tiles_left_out\":3"), "{json}");
        assert!(json.contains("\"relief_judged\":[4,3,2,1]"), "{json}");
        assert!(json.contains("\"relief_flat\":[6,5]"), "{json}");
        assert!(json.contains("\"cells\":[1,2,3,4,5]"), "{json}");
        assert!(json.contains("\"cell_full_triangles\":99"), "{json}");
        assert!(
            json.contains("\"cell_whole_triangles\":[12,0,0,0,50]"),
            "{json}"
        );
        assert!(
            json.contains("\"cell_seen_triangles\":[4,0,0,0,20]"),
            "{json}"
        );
    }
}
