//! `river-preview`: candidate river courses over one scene's relief, as
//! pictures for the owner to choose from (item 11, rivers on green maps).
//!
//! Assembles the mission as `relief-preview` does, builds the relief at the
//! Enhanced strength, and routes a few rivers across the play area's square
//! of ground on a 10 m grid (Dijkstra, eight neighbours):
//!
//! - **never near what a mission placed**: structures, markers, spawns,
//!   sheets, each with recipe 5's clearance (`features::CLEARANCES`) plus
//!   `--keep` for the river's half width and a bank;
//! - **roads and vehicle routes are forded**, at a cost, so a course
//!   crosses as few as it can;
//! - **low ground is cheap and steep ground dear**, so a course follows the
//!   troughs and cuts as little as it can;
//! - **through the play area**: every course passes the free cell of the
//!   play area's box (its markers and spawns) that is lowest near its
//!   middle, entering by one side of the square and leaving by another.
//!
//! Each course's water level falls from its higher end and never rises
//! (a running minimum of the ground along it, less the bed's depth below
//! the banks), and the summary gives how deep the channel must cut. Each
//! takes one lake where its lower half has the most room.
//!
//! An instrument for a design sheet; nothing here is a rule. A course the
//! owner picks is committed as data later.
//!
//! ```text
//! mercs-tool river-preview <file.prj> <scene> <new-output-directory>
//!     [--scale S] [--size PX] [--half UNITS] [--keep UNITS] [--extend UNITS] [--census]
//!     [--lakes] [--widths [--recipe N]]
//! ```
//!
//! `--extend` carries each course on from both ends to the sides of a
//! larger square (the relief is drawn out to the floor's 6.4 km), the
//! first square's course kept as it was; the pictures are then of the
//! larger square. `--census` routes nothing: it measures the slopes the
//! scene's committed river (recipe 7) makes against recipe 6. `--lakes`
//! routes nothing either: along the committed course it scores the places
//! a lake of 60, 90 or 120 m would sit (clear of every clearing with a
//! 40 m bank, the water level across it, the least cut), and draws the
//! best that do not overlap, numbered, over recipe 7's shaded ground
//! (`lakes.png`). `--widths` routes nothing: it measures the committed
//! river for a width proposal ([`width_plan`]: `widths.json` and three
//! rasters over the whole course), as `--recipe N` builds it (the current
//! recipe unset; 10 for the rivers' broads, 11 for the rivers mended).
//!
//! ```text
//! ```

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use mercs_assets::{groups, mission_runtime};
use mercs_terrain::features::CLEARANCES;
use mercs_terrain::mask::Point;
use mercs_terrain::preview::{self, Region};
use mercs_terrain::{
    GroundClass, Mask, MaskInputs, MaskRules, Recipe, Relief, ReliefParams, parse_scale,
};
use serde_json::json;

type DynError = Box<dyn std::error::Error>;

const MARGIN: f64 = 60_000.0;
const LEAST_HALF: f64 = 150_000.0;
const FLOOR_HALF: f64 = 640_000.0;
/// The routing grid's cell: 10 m.
const CELL: f64 = 1_000.0;
/// The river's water, centre to edge, as drawn: 10 m.
const HALF_WIDTH: f64 = 1_000.0;
/// The bed's depth below the running minimum of the banks: 2.5 m.
const BED_DEPTH: f64 = 250.0;
/// Costs: per cell of length, times `1 + LOW × height share`; plus
/// `STEEP × |rise|` per metre of rise; plus `FORD` per road cell.
const LOW: f64 = 6.0;
const STEEP: f64 = 0.05;
const FORD: f64 = 40.0;
/// Running close to something placed costs up to `NEAR` more per cell,
/// falling to nothing at [`ROOM_REACH`] past its clearing.
const NEAR: f64 = 10.0;
const ROOM_REACH: f64 = 30_000.0;
/// A seeded noise in the cost, `1 + MEANDER × noise`, over
/// [`MEANDER_WAVE`]: flat ground's courses wind instead of running the
/// grid's straight lines.
const MEANDER: f64 = 0.9;
const MEANDER_WAVE: f64 = 25_000.0;
/// Fill and spill: a dip shallower than `LEVEE` (2 m) is filled under the
/// river; a deeper one the ground climbs back out of within `LAKE_SPAN`
/// (400 m along the course) holds a lake if its water stays within
/// `LAKE_REACH` (300 m) of the dip.
const LEVEE: f64 = 200.0;
const LAKE_SPAN: f64 = 40_000.0;
const LAKE_REACH: f64 = 30_000.0;
/// A course is kept as the fewest control points within 5 m of its cells.
const SIMPLIFY: f64 = 500.0;
/// A course's second half keeps `SPUR_CLEAR` (40 m) off its first, but
/// within `SPUR_FREE` (60 m) of the waypoint, so it never runs back along
/// itself.
const SPUR_CLEAR: f64 = 4_000.0;
const SPUR_FREE: f64 = 6_000.0;
/// Within `REUSE_REACH` (100 m) of an earlier candidate a cell costs
/// `1 + REUSE` times as much, so the candidates differ where they can.
const REUSE: f64 = 2.0;
const REUSE_REACH: f64 = 10_000.0;
/// The waypoint is sought in the middle `INNER` of the play area's box
/// first, so a crowded middle doesn't push it to the box's edge.
const INNER: f64 = 0.6;

/// Each candidate's sides of the square, as `(from, to)`: west, east,
/// north, south.
/// Each candidate's sides of the square, as `(from, to)`; a side's part
/// as the share `[from, to]` of its length, west to east or south to north.
type Part = (Side, [f64; 2]);
const WHOLE: [f64; 2] = [0.0, 1.0];
const LOWER: [f64; 2] = [0.0, 0.5];
const UPPER: [f64; 2] = [0.5, 1.0];
/// A candidate: its name, its sides from and to, its colour.
type Candidate = (&'static str, &'static [Part], &'static [Part], [u8; 3]);
const COURSES: [Candidate; 4] = [
    (
        "A",
        &[(Side::West, WHOLE)],
        &[(Side::East, WHOLE)],
        [40, 120, 255],
    ),
    (
        "B",
        &[(Side::North, WHOLE)],
        &[(Side::South, WHOLE)],
        [0, 200, 200],
    ),
    (
        "C",
        &[(Side::West, UPPER), (Side::North, LOWER)],
        &[(Side::East, LOWER), (Side::South, UPPER)],
        [150, 80, 255],
    ),
    (
        "D",
        &[(Side::West, LOWER), (Side::South, LOWER)],
        &[(Side::East, UPPER), (Side::North, UPPER)],
        [0, 230, 120],
    ),
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    West,
    East,
    North,
    South,
}

struct Options {
    prj: PathBuf,
    scene: String,
    out: PathBuf,
    scale: f64,
    size: u32,
    half: Option<f64>,
    keep: f64,
    extend: Option<f64>,
    census: bool,
    lakes: bool,
    widths: bool,
    recipe: Recipe,
}

fn parse(args: impl Iterator<Item = OsString>) -> Result<Options, DynError> {
    let mut positional = Vec::new();
    let mut scale = 20.0;
    let mut size = 1024;
    let mut half = None;
    let mut keep = 2_000.0;
    let mut extend = None;
    let mut census = false;
    let mut lakes = false;
    let mut widths = false;
    let mut recipe = Recipe::CURRENT;
    let mut args = args.map(|a| a.to_string_lossy().into_owned());
    let positive = |name: &str, text: &str| {
        text.parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
            .ok_or(format!("{name} {text}: a positive number"))
    };
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--scale" => {
                let text = value("--scale")?;
                scale = parse_scale(&text).ok_or(format!("--scale {text}: not a number >= 0"))?;
            }
            "--size" => {
                let text = value("--size")?;
                size = text
                    .parse::<u32>()
                    .ok()
                    .filter(|s| (16..=8192).contains(s))
                    .ok_or(format!("--size {text}: 16 to 8192 pixels"))?;
            }
            "--half" => half = Some(positive("--half", &value("--half")?)?),
            "--keep" => keep = positive("--keep", &value("--keep")?)?,
            "--census" => census = true,
            "--lakes" => lakes = true,
            "--widths" => widths = true,
            "--recipe" => {
                let text = value("--recipe")?;
                recipe = text
                    .parse::<u32>()
                    .ok()
                    .and_then(Recipe::from_version)
                    .filter(|recipe| recipe.cuts_rivers())
                    .ok_or(format!(
                        "--recipe {text}: a recipe that cuts rivers (7 or later)"
                    ))?;
            }
            "--extend" => extend = Some(positive("--extend", &value("--extend")?)?),
            other if other.starts_with("--") => {
                return Err(format!("unknown option {other}").into());
            }
            _ => positional.push(arg),
        }
    }
    let [prj, scene, out]: [String; 3] = positional
        .try_into()
        .map_err(|_| "river-preview needs <file.prj> <scene> <new-output-directory>")?;
    Ok(Options {
        prj: PathBuf::from(prj),
        scene,
        out: PathBuf::from(out),
        scale,
        size,
        half,
        keep,
        extend,
        census,
        lakes,
        widths,
        recipe,
    })
}

/// The routing grid over the preview's square.
struct Grid {
    origin: Point,
    n: usize,
    height: Vec<f64>,
    /// Too near something a mission placed.
    blocked: Vec<bool>,
    /// On a road's or a route's verge: forded.
    ford: Vec<bool>,
    /// Distance past the nearest clearing, up to the room mask's reach.
    room: Vec<f64>,
    meander: Vec<f64>,
    low: f64,
    high: f64,
}

/// What a grid is built from.
struct Fields<'a> {
    relief: &'a Relief,
    blocking: &'a Mask,
    fording: &'a Mask,
    roominess: &'a Mask,
    seed: u64,
}

impl Grid {
    /// The grid over the square `centre ± half`; with `hollow`, every cell
    /// within `centre ± hollow` blocked.
    fn build(fields: &Fields, centre: Point, half: f64, hollow: Option<f64>) -> Grid {
        let n = (2.0 * half / CELL).floor() as usize;
        let mut grid = Grid {
            origin: [centre[0] - half, centre[1] - half],
            n,
            height: vec![0.0; n * n],
            blocked: vec![false; n * n],
            ford: vec![false; n * n],
            room: vec![0.0; n * n],
            meander: vec![1.0; n * n],
            low: 0.0,
            high: 1.0,
        };
        for at in 0..n * n {
            let [x, z] = grid.centre(at);
            grid.height[at] = fields.relief.height(x, z);
            let inside =
                hollow.is_some_and(|h| (x - centre[0]).abs() < h && (z - centre[1]).abs() < h);
            grid.blocked[at] = inside || fields.blocking.value(x, z) < 1.0;
            grid.ford[at] = fields.fording.value(x, z) < 1.0;
            grid.room[at] = fields.roominess.value(x, z) * ROOM_REACH;
            grid.meander[at] = 1.0
                + MEANDER
                    * mercs_terrain::noise::value_noise(fields.seed, 0, MEANDER_WAVE, x, z).abs();
        }
        let mut sorted = grid.height.clone();
        sorted.sort_by(f64::total_cmp);
        grid.low = sorted[sorted.len() / 10];
        grid.high = sorted[sorted.len() * 9 / 10].max(grid.low + 100.0);
        grid
    }

    /// The free cell `p` stands in, or the nearest free one on its row.
    fn cell_of(&self, p: Point) -> Option<usize> {
        let i = ((p[0] - self.origin[0]) / CELL).floor();
        let j = ((p[1] - self.origin[1]) / CELL).floor();
        if i < 0.0 || j < 0.0 || i >= self.n as f64 || j >= self.n as f64 {
            return None;
        }
        let at = j as usize * self.n + i as usize;
        if !self.blocked[at] {
            return Some(at);
        }
        // An end on the hollow's edge: the nearest free cell outward.
        (1..self.n).find_map(|k| {
            [
                at.checked_sub(k),
                Some(at + k),
                at.checked_sub(k * self.n),
                Some(at + k * self.n),
            ]
            .into_iter()
            .flatten()
            .find(|&c| c < self.n * self.n && !self.blocked[c])
        })
    }

    fn centre(&self, at: usize) -> Point {
        let (i, j) = (at % self.n, at / self.n);
        [
            self.origin[0] + (i as f64 + 0.5) * CELL,
            self.origin[1] + (j as f64 + 0.5) * CELL,
        ]
    }

    fn side(&self, (side, part): Part) -> Vec<usize> {
        let n = self.n;
        let range = (part[0] * n as f64) as usize..(part[1] * n as f64) as usize;
        range
            .map(|k| match side {
                Side::West => k * n,
                Side::East => k * n + n - 1,
                Side::South => k,
                Side::North => (n - 1) * n + k,
            })
            .filter(|&at| !self.blocked[at])
            .collect()
    }

    fn step_cost(&self, from: usize, to: usize, length: f64) -> f64 {
        let share = ((self.height[to] - self.low) / (self.high - self.low)).max(0.0);
        let rise = (self.height[to] - self.height[from]).abs() / 100.0;
        let near = NEAR * (1.0 - self.room[to] / ROOM_REACH);
        let mut cost = length * (1.0 + LOW * share + near) * self.meander[to] + STEEP * rise;
        if self.ford[to] {
            cost += FORD;
        }
        cost
    }

    /// Every cell within `radius` of any of `cells`.
    fn around(&self, cells: &[usize], radius: f64, mut visit: impl FnMut(usize)) {
        let n = self.n as i64;
        let r = (radius / CELL).ceil() as i64;
        let r2 = (radius / CELL) * (radius / CELL);
        for &at in cells {
            let (i, j) = ((at % self.n) as i64, (at / self.n) as i64);
            for dj in -r..=r {
                for di in -r..=r {
                    let (ni, nj) = (i + di, j + dj);
                    if (di * di + dj * dj) as f64 <= r2 && ni >= 0 && nj >= 0 && ni < n && nj < n {
                        visit((nj * n + ni) as usize);
                    }
                }
            }
        }
    }

    /// The cheapest course from any of `sources` to any of `targets`, as
    /// cells from source to target, never through a `shut` cell and with
    /// each step's cost times its cell's `dear`.
    fn route(
        &self,
        sources: &[usize],
        targets: &[usize],
        shut: &[bool],
        dear: &[f64],
    ) -> Option<Vec<usize>> {
        let n = self.n;
        let mut best = vec![f64::INFINITY; n * n];
        let mut from = vec![usize::MAX; n * n];
        let mut is_target = vec![false; n * n];
        for &t in targets {
            is_target[t] = true;
        }
        let mut heap = BinaryHeap::new();
        for &s in sources {
            best[s] = 0.0;
            heap.push(Reverse((0_u64, s)));
        }
        while let Some(Reverse((bits, at))) = heap.pop() {
            let cost = f64::from_bits(bits);
            if cost > best[at] {
                continue;
            }
            if is_target[at] {
                let mut path = vec![at];
                let mut cur = at;
                while from[cur] != usize::MAX {
                    cur = from[cur];
                    path.push(cur);
                }
                path.reverse();
                return Some(path);
            }
            let (i, j) = ((at % n) as i64, (at / n) as i64);
            for (di, dj) in [
                (-1, 0),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (-1, 1),
                (1, -1),
                (1, 1),
            ] {
                let (ni, nj) = (i + di, j + dj);
                if ni < 0 || nj < 0 || ni >= n as i64 || nj >= n as i64 {
                    continue;
                }
                let to = nj as usize * n + ni as usize;
                if self.blocked[to] || shut[to] {
                    continue;
                }
                let length = if di != 0 && dj != 0 {
                    2_f64.sqrt()
                } else {
                    1.0
                };
                let next = cost + self.step_cost(at, to, length) * dear[to];
                if next < best[to] {
                    best[to] = next;
                    from[to] = at;
                    heap.push(Reverse((next.to_bits(), to)));
                }
            }
        }
        None
    }
}

/// Douglas-Peucker: the fewest of `points` within `tolerance` of them all.
fn simplify(points: &[Point], tolerance: f64) -> Vec<Point> {
    fn keep(points: &[Point], tolerance: f64, out: &mut Vec<Point>) {
        let (a, b) = (points[0], points[points.len() - 1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let length = (dx * dx + dz * dz).sqrt().max(1e-9);
        let (far, at) = points[1..points.len() - 1]
            .iter()
            .enumerate()
            .map(|(k, p)| {
                (
                    ((p[0] - a[0]) * dz - (p[1] - a[1]) * dx).abs() / length,
                    k + 1,
                )
            })
            .fold((0.0, 0), |m, d| if d.0 > m.0 { d } else { m });
        if far > tolerance {
            keep(&points[..=at], tolerance, out);
            keep(&points[at..], tolerance, out);
        } else {
            out.push(a);
        }
    }
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut out = Vec::new();
    keep(points, tolerance, &mut out);
    out.push(points[points.len() - 1]);
    out.iter().map(|p| [p[0].round(), p[1].round()]).collect()
}

/// Chaikin's corner cutting, `rounds` times, ends kept.
fn smooth(points: &[Point], rounds: usize) -> Vec<Point> {
    let mut line = points.to_vec();
    for _ in 0..rounds {
        if line.len() < 3 {
            break;
        }
        let mut next = vec![line[0]];
        for pair in line.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            next.push([0.75 * a[0] + 0.25 * b[0], 0.75 * a[1] + 0.25 * b[1]]);
            next.push([0.25 * a[0] + 0.75 * b[0], 0.25 * a[1] + 0.75 * b[1]]);
        }
        next.push(*line.last().unwrap());
        line = next;
    }
    line
}

/// Points every `step` along a polyline.
fn resample(line: &[Point], step: f64) -> Vec<Point> {
    let mut out = vec![line[0]];
    let mut carry = 0.0;
    for pair in line.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let mut t = step - carry;
        while t <= length {
            let f = t / length;
            out.push([a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1])]);
            t += step;
        }
        carry = length - (t - step);
    }
    out
}

struct Picture {
    region: Region,
    pixels: Vec<[u8; 4]>,
}

impl Picture {
    /// A circle's outline, `width` pixels thick.
    fn ring(&mut self, p: Point, radius: f64, width: f64, colour: [u8; 3]) {
        let steps = 360;
        for k in 0..steps {
            let a = f64::from(k) / f64::from(steps) * std::f64::consts::TAU;
            let q = [p[0] + radius * a.cos(), p[1] + radius * a.sin()];
            self.disc(q, width, colour, 1.0);
        }
    }

    /// `number` in a blocky 3 by 5 figure, `cell` pixels a block, its top
    /// left at `p`'s pixel.
    fn number(&mut self, p: Point, number: usize, cell: f64, colour: [u8; 3]) {
        const FIGURES: [u16; 10] = [
            0b111_101_101_101_111,
            0b010_110_010_010_111,
            0b111_001_111_100_111,
            0b111_001_111_001_111,
            0b101_101_111_001_001,
            0b111_100_111_001_111,
            0b111_100_111_101_111,
            0b111_001_010_010_010,
            0b111_101_111_101_111,
            0b111_101_111_001_111,
        ];
        let [x0, y0] = self.pixel_of(p);
        let size = self.region.size as i64;
        for (n, figure) in number.to_string().bytes().enumerate() {
            let bits = FIGURES[usize::from(figure - b'0')];
            for row in 0..5 {
                for column in 0..3 {
                    if bits >> (14 - (row * 3 + column)) & 1 == 0 {
                        continue;
                    }
                    let left = x0 + (n as f64 * 4.0 + f64::from(column)) * cell;
                    let top = y0 + f64::from(row) * cell;
                    for y in top as i64..(top + cell) as i64 {
                        for x in left as i64..(left + cell) as i64 {
                            if x >= 0 && y >= 0 && x < size && y < size {
                                let pixel = &mut self.pixels[(y * size + x) as usize];
                                pixel[..3].copy_from_slice(&colour);
                            }
                        }
                    }
                }
            }
        }
    }

    fn pixel_of(&self, p: Point) -> [f64; 2] {
        let px = self.region.pixel();
        [
            (p[0] - (self.region.centre[0] - self.region.half)) / px,
            ((self.region.centre[1] + self.region.half) - p[1]) / px,
        ]
    }

    fn disc(&mut self, p: Point, radius_px: f64, colour: [u8; 3], alpha: f64) {
        let [cx, cy] = self.pixel_of(p);
        let size = self.region.size as i64;
        let r = radius_px.max(0.5);
        for y in (cy - r).floor() as i64..=(cy + r).ceil() as i64 {
            for x in (cx - r).floor() as i64..=(cx + r).ceil() as i64 {
                if x < 0 || y < 0 || x >= size || y >= size {
                    continue;
                }
                let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                let pixel = &mut self.pixels[(y * size + x) as usize];
                for c in 0..3 {
                    pixel[c] = (f64::from(pixel[c]) * (1.0 - alpha) + f64::from(colour[c]) * alpha)
                        .round() as u8;
                }
            }
        }
    }

    fn line(&mut self, points: &[Point], radius_px: f64, colour: [u8; 3]) {
        let step = self.region.pixel() * 0.5;
        for p in resample(points, step) {
            self.disc(p, radius_px, colour, 1.0);
        }
    }
}

struct Course {
    name: &'static str,
    colour: [u8; 3],
    line: Vec<Point>,
    lakes: Vec<Lake>,
    summary: serde_json::Value,
}

/// A dip's water: the 10 m cells below its level, and its depth.
struct Lake {
    level: f64,
    cells: Vec<Point>,
    deepest: f64,
}

/// **The water `level` holds round `seeds`**: every 10 m cell joined to
/// them below the level, within `reach` of their box. `None` where it
/// reaches the box's edge (the water would run away: no lake) or comes
/// near anything placed.
fn flood(
    relief: &Relief,
    blocking: &Mask,
    seeds: &[Point],
    level: f64,
    reach: f64,
) -> Option<Lake> {
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for p in seeds {
        for axis in 0..2 {
            low[axis] = low[axis].min(p[axis] - reach);
            high[axis] = high[axis].max(p[axis] + reach);
        }
    }
    let ni = ((high[0] - low[0]) / CELL).ceil() as usize;
    let nj = ((high[1] - low[1]) / CELL).ceil() as usize;
    let centre = |i: usize, j: usize| {
        [
            low[0] + (i as f64 + 0.5) * CELL,
            low[1] + (j as f64 + 0.5) * CELL,
        ]
    };
    let mut seen = vec![false; ni * nj];
    let mut stack: Vec<(usize, usize)> = seeds
        .iter()
        .map(|p| {
            (
                (((p[0] - low[0]) / CELL) as usize).min(ni - 1),
                (((p[1] - low[1]) / CELL) as usize).min(nj - 1),
            )
        })
        .collect();
    let mut cells = Vec::new();
    let mut deepest: f64 = 0.0;
    while let Some((i, j)) = stack.pop() {
        if seen[j * ni + i] {
            continue;
        }
        seen[j * ni + i] = true;
        let p = centre(i, j);
        let depth = level - relief.height(p[0], p[1]);
        if depth <= 0.0 {
            continue;
        }
        if i == 0 || j == 0 || i == ni - 1 || j == nj - 1 || blocking.value(p[0], p[1]) < 1.0 {
            return None;
        }
        deepest = deepest.max(depth);
        cells.push(p);
        stack.extend([(i - 1, j), (i + 1, j), (i, j - 1), (i, j + 1)]);
    }
    (!cells.is_empty()).then_some(Lake {
        level,
        cells,
        deepest,
    })
}

pub fn run(args: impl Iterator<Item = OsString>) -> Result<(), DynError> {
    let options = parse(args)?;
    let bytes =
        fs::read(&options.prj).map_err(|error| format!("{}: {error}", options.prj.display()))?;
    let resources = mission_runtime::bwd_resources(&bytes);
    let closure = mission_runtime::closure_of(&resources, &options.scene);
    if closure.is_empty() {
        return Err(format!("{}: no such scene in the archive", options.scene).into());
    }
    let assembly = groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (runtime, _report) = mission_runtime::assemble(
        &bytes,
        &closure,
        &assembly,
        &catalog,
        crate::relief_preview::stand_ins(),
    )
    .ok_or_else(|| format!("{}: the mission does not assemble", options.scene))?;
    let world = mercs_app::world::assemble(&bytes, &closure);
    let census = mercs_app::relief_masks::mask_inputs_under(&world, &runtime, options.recipe);
    let inputs = &census.inputs;

    let scene = options.scene.to_ascii_lowercase();
    // Courses are routed over recipe 6's ground, before any river is cut.
    let params = ReliefParams {
        class: mercs_terrain::floor_class(&scene).unwrap_or(GroundClass::Grass),
        scale: options.scale,
        recipe: Recipe::V6,
        ..ReliefParams::default()
    };
    let relief = Relief::new(&scene, &params, inputs);
    if options.census {
        let cut = Relief::new(
            &scene,
            &ReliefParams {
                recipe: Recipe::V7,
                ..params
            },
            inputs,
        );
        let census = valley_census(&relief, &cut).ok_or(format!("{scene}: no river to census"))?;
        println!("{}", serde_json::to_string_pretty(&census)?);
        // Round the steepest off the cliffs: recipe 6's and 7's heights in
        // metres on the 4 m lattice, nine by nine, north up.
        let at = &census["steepest_off_cliffs_at"];
        let (x, z) = (at[0].as_f64().unwrap_or(0.0), at[1].as_f64().unwrap_or(0.0));
        let step = mercs_terrain::relief::TILE_STEP as f64;
        for which in [&relief, &cut] {
            for j in (-4..=4).rev() {
                let row: Vec<String> = (-4..=4)
                    .map(|i| {
                        let h = which.height(x + f64::from(i) * step, z + f64::from(j) * step);
                        format!("{:7.1}", h / 100.0)
                    })
                    .collect();
                println!("{}", row.join(""));
            }
            println!();
        }
        return Ok(());
    }

    // The play area and the square, as relief-preview takes them.
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for p in inputs.markers.iter().chain(&inputs.spawns) {
        for axis in 0..2 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    if !low[0].is_finite() {
        return Err(format!("{scene}: no markers or spawns, no play area").into());
    }
    if options.widths {
        let cut = Relief::new(
            &scene,
            &ReliefParams {
                recipe: options.recipe,
                ..params
            },
            inputs,
        );
        return width_plan(
            &relief,
            &cut,
            options.recipe,
            inputs,
            (low, high),
            options.size,
            &options.out,
        );
    }
    let centre = [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5];
    let extent = ((high[0] - low[0]).max(high[1] - low[1])) * 0.5;
    let half = options
        .half
        .unwrap_or_else(|| (extent + MARGIN).max(LEAST_HALF))
        .min(FLOOR_HALF);
    let region = Region {
        centre,
        half: options.extend.map_or(half, |e| e.min(FLOOR_HALF)),
        size: options.size,
    };

    // What blocks a course, what it fords, and its room.
    let placed = MaskInputs {
        roads: Vec::new(),
        routes: Vec::new(),
        ..inputs.clone()
    };
    let crossings = MaskInputs {
        roads: inputs.roads.clone(),
        routes: inputs.routes.clone(),
        ..MaskInputs::default()
    };
    let blocking = Mask::new(
        &placed,
        &MaskRules {
            falloff: options.keep,
            ..CLEARANCES
        },
    );
    let room_reach = ROOM_REACH;
    let roominess = Mask::new(
        &placed,
        &MaskRules {
            falloff: room_reach,
            ..CLEARANCES
        },
    );
    let fording = Mask::new(
        &crossings,
        &MaskRules {
            falloff: HALF_WIDTH,
            ..CLEARANCES
        },
    );
    if options.lakes {
        let cut = Relief::new(
            &scene,
            &ReliefParams {
                recipe: Recipe::V7,
                ..params
            },
            inputs,
        );
        let region = Region {
            centre,
            half,
            size: options.size,
        };
        let play = (low, high);
        return lake_candidates(&relief, &cut, &roominess, &region, play, &options.out);
    }

    let fields = Fields {
        relief: &relief,
        blocking: &blocking,
        fording: &fording,
        roominess: &roominess,
        seed: mercs_terrain::features::seed(&scene) ^ 0x0072_6976_6572,
    };
    let grid = Grid::build(&fields, centre, half, None);
    // The square courses are extended out to, its middle (the first
    // square, less a cell) blocked so an extension runs outward.
    let outer = options
        .extend
        .map(|outer| Grid::build(&fields, centre, outer.min(FLOOR_HALF), Some(half - CELL)));

    // The waypoint: the free cell in the play area's box lowest near its
    // middle.
    let box_half = [
        ((high[0] - low[0]) * 0.5).max(CELL),
        ((high[1] - low[1]) * 0.5).max(CELL),
    ];
    let n = grid.n;
    let lowest_within = |reach: f64| {
        (0..n * n)
            .filter(|&at| !grid.blocked[at] && !grid.ford[at])
            .filter_map(|at| {
                let p = grid.centre(at);
                let u = [
                    (p[0] - centre[0]) / box_half[0],
                    (p[1] - centre[1]) / box_half[1],
                ];
                if u[0].abs() > reach || u[1].abs() > reach {
                    return None;
                }
                let share = (grid.height[at] - grid.low) / (grid.high - grid.low);
                let crowded = 1.0 - grid.room[at] / ROOM_REACH;
                Some((
                    share + 0.5 * (u[0] * u[0] + u[1] * u[1]).sqrt() + 4.0 * crowded,
                    at,
                ))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, at)| at)
    };
    let waypoint = lowest_within(INNER)
        .or_else(|| lowest_within(1.0))
        .ok_or("no free cell in the play area")?;

    let mut courses = Vec::new();
    let mut profiles = Vec::new();
    // Each cell's cost factor, raised near every course routed so far.
    let mut dear = vec![1.0; n * n];
    let open = vec![false; n * n];
    for (name, from, to, colour) in COURSES {
        let sources: Vec<usize> = from.iter().flat_map(|s| grid.side(*s)).collect();
        let targets: Vec<usize> = to.iter().flat_map(|s| grid.side(*s)).collect();
        let Some(first) = grid.route(&sources, &[waypoint], &open, &dear) else {
            println!("river-preview: course {name} finds no way");
            continue;
        };
        // The second half is shut out of a band round the first.
        let mut shut = vec![false; n * n];
        grid.around(&first, SPUR_CLEAR, |at| shut[at] = true);
        grid.around(&[waypoint], SPUR_FREE, |at| shut[at] = false);
        let Some(second) = grid.route(&[waypoint], &targets, &shut, &dear) else {
            println!(
                "river-preview: course {name} finds no way that does not run back along itself"
            );
            continue;
        };
        let cells: Vec<usize> = first.iter().chain(&second[1..]).copied().collect();
        let mut near_earlier = vec![false; n * n];
        grid.around(&cells, REUSE_REACH, |at| near_earlier[at] = true);
        for (factor, near) in dear.iter_mut().zip(near_earlier) {
            if near {
                *factor = 1.0 + REUSE;
            }
        }
        let fords = cells
            .windows(2)
            .filter(|w| !grid.ford[w[0]] && grid.ford[w[1]])
            .count()
            + usize::from(grid.ford[cells[0]]);
        // Every third cell, so the grid's steps don't show.
        let mut coarse: Vec<Point> = cells.iter().step_by(3).map(|&c| grid.centre(c)).collect();
        coarse.push(grid.centre(*cells.last().unwrap()));
        // Each end carried on outward, the head reversed to run in; the
        // tail shut out of a band round the head's way, so the two never
        // leave by one way and close the course into a loop.
        if let Some(outer) = &outer {
            let edges: Vec<usize> = [Side::West, Side::East, Side::North, Side::South]
                .into_iter()
                .flat_map(|s| outer.side((s, WHOLE)))
                .collect();
            let plain = vec![1.0; outer.n * outer.n];
            let outward = |end: Point, shut: &[bool]| {
                let start = outer.cell_of(end)?;
                outer.route(&[start], &edges, shut, &plain)
            };
            let head = outward(coarse[0], &vec![false; outer.n * outer.n]);
            let tail = head.as_ref().and_then(|head| {
                let mut shut = vec![false; outer.n * outer.n];
                outer.around(head, SPUR_CLEAR, |at| shut[at] = true);
                outward(*coarse.last().unwrap(), &shut)
            });
            let points = |path: Vec<usize>| {
                let mut points: Vec<Point> =
                    path.iter().step_by(3).map(|&c| outer.centre(c)).collect();
                points.push(outer.centre(*path.last().unwrap()));
                points
            };
            if let (Some(head), Some(tail)) = (head.map(points), tail.map(points)) {
                let mut full: Vec<Point> = head.into_iter().skip(1).rev().collect();
                full.extend(&coarse);
                full.extend(tail.into_iter().skip(1));
                coarse = full;
            } else {
                println!("river-preview: course {name} finds no way out to the outer square");
            }
        }
        // The control points a course is kept by, then rounded.
        let points = simplify(&coarse, SIMPLIFY);
        let line = smooth(&points, 4);

        // The profile, from the higher end: a running minimum of the
        // ground, the water that much below it, the bed below that.
        let samples = resample(&line, 500.0);
        let ground: Vec<f64> = samples.iter().map(|p| relief.height(p[0], p[1])).collect();
        let tenth = (ground.len() / 10).max(1);
        let head: f64 = ground[..tenth].iter().sum::<f64>() / tenth as f64;
        let tail: f64 = ground[ground.len() - tenth..].iter().sum::<f64>() / tenth as f64;
        let downstream: Vec<usize> = if head >= tail {
            (0..ground.len()).collect()
        } else {
            (0..ground.len()).rev().collect()
        };
        // Fill and spill: the level holds through what rises above it (a
        // cut), fills a dip the ground climbs back out of within
        // `LAKE_SPAN` when the water it holds is enclosed and clear of
        // anything placed (a lake), fills a dip shallower than `LEVEE`,
        // and otherwise follows the ground down.
        let mut level = vec![0.0; ground.len()];
        let mut in_lake = vec![false; ground.len()];
        let mut lakes: Vec<Lake> = Vec::new();
        let mut current = ground[downstream[0]];
        let mut i = 0;
        while i < downstream.len() {
            let k = downstream[i];
            if ground[k] >= current - LEVEE {
                level[k] = current;
                i += 1;
                continue;
            }
            let span = (LAKE_SPAN / 500.0) as usize;
            let back =
                (i..downstream.len().min(i + span)).find(|&m| ground[downstream[m]] >= current);
            let lake = back.and_then(|j| {
                let seeds: Vec<Point> = downstream[i..j].iter().map(|&m| samples[m]).collect();
                flood(&relief, &blocking, &seeds, current, LAKE_REACH).map(|lake| (j, lake))
            });
            if let Some((j, lake)) = lake {
                for &m in &downstream[i..j] {
                    level[m] = current;
                    in_lake[m] = true;
                }
                lakes.push(lake);
                i = j;
                continue;
            }
            current = ground[k];
            level[k] = current;
            i += 1;
        }
        // The steepest fall over 50 m, for rapids.
        let steepest_fall = (10..downstream.len())
            .map(|m| (level[downstream[m - 10]] - level[downstream[m]]) / 5_000.0)
            .fold(0.0_f64, f64::max);
        let cuts: Vec<f64> = ground
            .iter()
            .zip(&level)
            .zip(&in_lake)
            .filter(|(_, lake)| !**lake)
            .map(|((g, l), _)| g - l + BED_DEPTH)
            .collect();
        let deepest = cuts.iter().copied().fold(0.0_f64, f64::max);
        let mean_cut = cuts.iter().sum::<f64>() / cuts.len() as f64;
        let over_5m = cuts.iter().filter(|c| **c > 500.0).count() as f64 / cuts.len() as f64;
        let in_play = samples
            .iter()
            .filter(|p| {
                (p[0] - centre[0]).abs() <= box_half[0] && (p[1] - centre[1]).abs() <= box_half[1]
            })
            .count() as f64
            * 500.0;
        let length = (samples.len() - 1) as f64 * 500.0;

        let mut csv = String::from("s_m,x,z,ground_m,level_m,room_m\n");
        for (k, p) in samples.iter().enumerate() {
            csv.push_str(&format!(
                "{},{:.0},{:.0},{:.2},{:.2},{:.1}\n",
                k * 5,
                p[0],
                p[1],
                ground[k] / 100.0,
                level[k] / 100.0,
                roominess.value(p[0], p[1]) * room_reach / 100.0
            ));
        }
        profiles.push((name, csv));

        let in_play_level: Vec<f64> = samples
            .iter()
            .zip(&level)
            .filter(|(p, _)| {
                (p[0] - centre[0]).abs() <= box_half[0] && (p[1] - centre[1]).abs() <= box_half[1]
            })
            .map(|(_, l)| *l)
            .collect();
        let lakes_summary: Vec<serde_json::Value> = lakes
            .iter()
            .map(|lake| {
                json!({
                    "level_m": (lake.level / 10.0).round() / 10.0,
                    "area_m2": lake.cells.len() as f64 * (CELL / 100.0) * (CELL / 100.0),
                    "deepest_m": (lake.deepest / 10.0).round() / 10.0,
                    "near": lake.cells[0],
                })
            })
            .collect();

        courses.push(Course {
            name,
            colour,
            line: line.clone(),
            lakes,
            summary: json!({
                "play_area_level_m": [
                    in_play_level.iter().copied().fold(f64::INFINITY, f64::min) / 100.0,
                    in_play_level.iter().copied().fold(f64::NEG_INFINITY, f64::max) / 100.0,
                ],
                "steepest_fall_per_50m": (steepest_fall * 1000.0).round() / 1000.0,
                "lakes": lakes_summary,
                "name": name,
                "points": points.iter().map(|p| [p[0] as i64, p[1] as i64]).collect::<Vec<_>>(),
                "length_m": (length / 100.0).round(),
                "in_play_area_m": (in_play / 100.0).round(),
                "fords": fords,
                "flows": if head >= tail { "from its first end" } else { "from its last end" },
                "fall_m": ((head - tail).abs() / 100.0 * 10.0).round() / 10.0,
                "cut_m": {
                    "deepest": (deepest / 10.0).round() / 10.0,
                    "mean": (mean_cut / 10.0).round() / 10.0,
                    "share_over_5m": (over_5m * 100.0).round() / 100.0,
                },
            }),
        });
    }

    // The pictures: the shaded relief, greyed; what blocks in red, the
    // fords' verges in yellow; the play area's box; each course in its
    // colour at the river's width, its lake round.
    let shaded = preview::render(&relief, &region);
    let mut base = Picture {
        region,
        pixels: shaded
            .shade
            .iter()
            .map(|p| {
                let grey = (u16::from(p[0]) + u16::from(p[1]) + u16::from(p[2])) / 3;
                let g = (grey as f64 * 0.85 + 20.0) as u8;
                [g, g, g, 255]
            })
            .collect(),
    };
    for row in 0..region.size {
        for column in 0..region.size {
            let [x, z] = region.world(column, row);
            let pixel = &mut base.pixels[(row * region.size + column) as usize];
            let tint = if blocking.value(x, z) < 1.0 {
                Some(([220, 60, 50], 0.45))
            } else if fording.value(x, z) < 1.0 {
                Some(([235, 200, 40], 0.6))
            } else {
                None
            };
            if let Some((colour, alpha)) = tint {
                for c in 0..3 {
                    pixel[c] =
                        (f64::from(pixel[c]) * (1.0 - alpha) + f64::from(colour[c]) * alpha) as u8;
                }
            }
        }
    }
    let outline = [
        [low[0], low[1]],
        [high[0], low[1]],
        [high[0], high[1]],
        [low[0], high[1]],
        [low[0], low[1]],
    ];
    base.line(&outline, 1.0, [255, 255, 255]);
    for p in inputs.markers.iter() {
        base.disc(*p, 3.0, [255, 255, 255], 1.0);
    }
    base.disc(grid.centre(waypoint), 5.0, [255, 0, 255], 1.0);

    create_new_dir(&options.out)?;
    let width_px = HALF_WIDTH / region.pixel();
    let mut all = Picture {
        region,
        pixels: base.pixels.clone(),
    };
    for course in &courses {
        let mut one = Picture {
            region,
            pixels: base.pixels.clone(),
        };
        for picture in [&mut one, &mut all] {
            picture.line(&course.line, width_px, course.colour);
            for lake in &course.lakes {
                for cell in &lake.cells {
                    picture.disc(*cell, 0.75 * CELL / region.pixel(), course.colour, 0.85);
                }
            }
        }
        write_png(
            &options.out.join(format!("course-{}.png", course.name)),
            region.size,
            &one.pixels,
        )?;
    }
    write_png(&options.out.join("courses.png"), region.size, &all.pixels)?;
    for (name, csv) in &profiles {
        fs::write(options.out.join(format!("profile-{name}.csv")), csv)?;
    }
    let summary = json!({
        "schema": "mercs-river-preview/1",
        "scene": scene,
        "scale": options.scale,
        "recipe": relief.recipe().version(),
        "region": { "centre": centre, "half_units": half, "pixels": region.size,
                    "metres_per_pixel": region.pixel() / 100.0 },
        "grid_cell_m": CELL / 100.0,
        "keep_m": options.keep / 100.0,
        "river_width_m": 2.0 * HALF_WIDTH / 100.0,
        "bed_depth_m": BED_DEPTH / 100.0,
        "height_p10_p90_m": [grid.low / 100.0, grid.high / 100.0],
        "mask_inputs": inputs.counts().iter().map(|(k, c)| json!([k, c])).collect::<Vec<_>>(),
        "blocking_at_centre": blocking_kinds(inputs, centre, options.keep),
        "blocked_share": grid.blocked.iter().filter(|b| **b).count() as f64 / (n * n) as f64,
        "waypoint": grid.centre(waypoint),
        "courses": courses.iter().map(|c| c.summary.clone()).collect::<Vec<_>>(),
        "legend": "red: too near something placed; yellow: a road's or route's verge (forded); white box: the play area; white dots: markers; magenta: the waypoint every course passes",
    });
    fs::write(
        options.out.join("summary.json"),
        serde_json::to_string_pretty(&summary)?,
    )?;
    println!("{}", serde_json::to_string_pretty(&summary["courses"])?);
    Ok(())
}

/// **The slopes the river makes** (`--census`): on the simulation's 4 m
/// lattice over its course's box, every cell whose corners recipe 7 moves
/// from recipe 6, split at its diagonal as the simulation splits it; the
/// steepest triangle under each, and the same where recipe 6's own is
/// under the AI's walkable 40° and its corners share one cliff height (off
/// the cliffs' risers, which the river eases but keeps where it reaches
/// them only in part).
fn valley_census(uncut: &Relief, cut: &Relief) -> Option<serde_json::Value> {
    let rivers = cut.rivers()?;
    let step = mercs_terrain::relief::TILE_STEP as f64;
    let reach = mercs_terrain::rivers::WIDEST + mercs_terrain::rivers::VALLEY_MAX;
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for p in rivers.points() {
        for axis in 0..2 {
            low[axis] = low[axis].min(p[axis] - reach);
            high[axis] = high[axis].max(p[axis] + reach);
        }
    }
    let walkable = mercs_terrain::relief::AI_WALKABLE_DEGREES
        .to_radians()
        .tan();
    let triangle_tan = |h: [f64; 3], legs: [[f64; 2]; 2]| {
        // Corners (0,0), legs[0], legs[1] from it; the plane's gradient.
        let [a, b] = legs;
        let (ha, hb) = (h[1] - h[0], h[2] - h[0]);
        let det = a[0] * b[1] - a[1] * b[0];
        let gx = (ha * b[1] - hb * a[1]) / det;
        let gz = (hb * a[0] - ha * b[0]) / det;
        (gx * gx + gz * gz).sqrt()
    };
    let (i0, i1) = (
        (low[0] / step).floor() as i64,
        (high[0] / step).ceil() as i64,
    );
    let (j0, j1) = (
        (low[1] / step).floor() as i64,
        (high[1] / step).ceil() as i64,
    );
    let mut moved = 0_u64;
    let mut steepest = (0.0_f64, [0.0; 2]);
    let mut steepest_off_cliffs = (0.0_f64, [0.0; 2]);
    let mut over = [0_u64; 3];
    let mut deepest_cut = 0.0_f64;
    let mut highest_fill = 0.0_f64;
    for j in j0..j1 {
        let mut previous: Option<[[f64; 3]; 2]> = None;
        for i in i0..i1 {
            let (x, z) = (i as f64 * step, j as f64 * step);
            let column = |z: f64| {
                let [height, cliff] = uncut.height_parts(x, z);
                [height, cut.height(x, z), cliff]
            };
            let [here, up] = [column(z), column(z + step)];
            let Some([left, left_up]) = previous.replace([here, up]) else {
                continue;
            };
            let corners = [left, here, left_up, up];
            if corners.iter().all(|c| c[0] == c[1]) {
                continue;
            }
            moved += 1;
            deepest_cut = deepest_cut.max(left[0] - left[1]);
            highest_fill = highest_fill.max(left[1] - left[0]);
            // The cell's two triangles, from (x - step, z) and from
            // (x, z + step), under recipe `which`.
            let cell_tan = |which: usize| {
                triangle_tan(
                    [left[which], here[which], left_up[which]],
                    [[step, 0.0], [0.0, step]],
                )
                .max(triangle_tan(
                    [up[which], left_up[which], here[which]],
                    [[-step, 0.0], [0.0, -step]],
                ))
            };
            let tan = cell_tan(1);
            if tan > steepest.0 {
                steepest = (tan, [x, z]);
            }
            let cliffs = corners.map(|c| c[2]);
            let on_riser = cliffs.iter().any(|c| (c - cliffs[0]).abs() > 10.0);
            if !on_riser && cell_tan(0) < walkable && tan > steepest_off_cliffs.0 {
                steepest_off_cliffs = (tan, [x, z]);
            }
            for (k, degrees) in [20.0_f64, 30.0, 40.0].iter().enumerate() {
                if tan > degrees.to_radians().tan() {
                    over[k] += 1;
                }
            }
        }
    }
    let deg = |t: f64| (t.atan().to_degrees() * 100.0).round() / 100.0;
    Some(json!({
        "cells_moved": moved,
        "steepest_degrees": deg(steepest.0),
        "steepest_at": steepest.1,
        "steepest_off_cliffs_degrees": deg(steepest_off_cliffs.0),
        "steepest_off_cliffs_at": steepest_off_cliffs.1,
        "share_over": {
            "20": over[0] as f64 / moved.max(1) as f64,
            "30": over[1] as f64 / moved.max(1) as f64,
            "40": over[2] as f64 / moved.max(1) as f64,
        },
        "deepest_cut_m": deepest_cut / 100.0,
        "highest_fill_m": highest_fill / 100.0,
        "levels_m": [
            rivers.levels().iter().copied().fold(f64::INFINITY, f64::min) / 100.0,
            rivers.levels().iter().copied().fold(f64::NEG_INFINITY, f64::max) / 100.0,
        ],
        "valley_m": [
            rivers.valleys().iter().copied().fold(f64::INFINITY, f64::min) / 100.0,
            rivers.valleys().iter().copied().fold(f64::NEG_INFINITY, f64::max) / 100.0,
        ],
    }))
}

/// **Where a lake would sit on the committed course** (`--lakes`): every
/// step of recipe 7's course within the square, with the largest of 120,
/// 90 and 60 m whose disc and a 40 m bank stay clear of every clearing and
/// across whose span the water's level falls less than half a metre; each
/// scored by the recipe 6 ground the disc would have to cut (above the
/// level) and half what it would fill (below it), metres on average over
/// the disc. The best that do not come within 300 m of one another, up to
/// eight, drawn numbered over recipe 7's shaded ground.
fn lake_candidates(
    uncut: &Relief,
    cut: &Relief,
    roominess: &Mask,
    region: &Region,
    play: ([f64; 2], [f64; 2]),
    out: &Path,
) -> Result<(), DynError> {
    let rivers = cut.rivers().ok_or("no river on this scene (recipe 7)")?;
    let points = rivers.points();
    let levels = rivers.levels();
    let step = mercs_terrain::rivers::STEP;
    let inside = |p: Point| {
        (p[0] - region.centre[0]).abs() < region.half * 0.95
            && (p[1] - region.centre[1]).abs() < region.half * 0.95
    };
    let mut found: Vec<(f64, usize, f64, f64, f64)> = Vec::new();
    for k in 0..points.len() {
        let p = points[k];
        if !inside(p) {
            continue;
        }
        let room = roominess.value(p[0], p[1]) * ROOM_REACH;
        for radius in [12_000.0, 9_000.0, 6_000.0] {
            if room < radius + 4_000.0 {
                continue;
            }
            let span = (radius / step) as usize;
            let (a, b) = (k.saturating_sub(span), (k + span).min(points.len() - 1));
            if (levels[a] - levels[b]).abs() > 50.0 {
                continue;
            }
            let level = levels[k];
            let (mut cutting, mut filling, mut n) = (0.0, 0.0, 0.0);
            for ring in [0.3, 0.65, 1.0] {
                for d in 0..12 {
                    let angle = f64::from(d) / 12.0 * std::f64::consts::TAU;
                    let q = [
                        p[0] + ring * radius * angle.cos(),
                        p[1] + ring * radius * angle.sin(),
                    ];
                    let g = uncut.height(q[0], q[1]);
                    cutting += (g - level).max(0.0);
                    filling += (level - g).max(0.0);
                    n += 1.0;
                }
            }
            let (cutting, filling) = (cutting / n / 100.0, filling / n / 100.0);
            found.push((cutting + 0.5 * filling, k, radius, cutting, filling));
            break;
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut chosen: Vec<(usize, f64, f64, f64)> = Vec::new();
    for (_, k, radius, cutting, filling) in found {
        let p = points[k];
        let apart = chosen.iter().all(|(j, r, _, _)| {
            let q = points[*j];
            ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt() > radius + r + 30_000.0
        });
        if apart {
            chosen.push((k, radius, cutting, filling));
        }
        if chosen.len() == 8 {
            break;
        }
    }

    let shaded = preview::render(cut, region);
    let mut picture = Picture {
        region: *region,
        pixels: shaded.shade.clone(),
    };
    let (low, high) = play;
    picture.line(
        &[
            [low[0], low[1]],
            [high[0], low[1]],
            [high[0], high[1]],
            [low[0], high[1]],
            [low[0], low[1]],
        ],
        1.0,
        [255, 255, 255],
    );
    picture.line(points, HALF_WIDTH / region.pixel(), [40, 120, 255]);
    let mut listed = Vec::new();
    for (n, (k, radius, cutting, filling)) in chosen.iter().enumerate() {
        let p = points[*k];
        picture.ring(p, *radius, 2.0, [255, 230, 0]);
        let label = [p[0] + radius * 0.75, p[1] + radius * 1.1];
        picture.number(label, n + 1, 4.0, [255, 230, 0]);
        let in_play = p[0] >= low[0] && p[0] <= high[0] && p[1] >= low[1] && p[1] <= high[1];
        listed.push(json!({
            "number": n + 1,
            "centre": [p[0].round(), p[1].round()],
            "radius_m": radius / 100.0,
            "level_m": (levels[*k] / 10.0).round() / 10.0,
            "cut_m": (cutting * 10.0).round() / 10.0,
            "fill_m": (filling * 10.0).round() / 10.0,
            "in_play_area": in_play,
            "metres_along": (*k as f64 * step / 100.0).round(),
        }));
    }
    create_new_dir(out)?;
    write_png(&out.join("lakes.png"), region.size, &picture.pixels)?;
    let summary = json!({
        "schema": "mercs-river-preview-lakes/1",
        "candidates": listed,
        "legend": "yellow rings: candidate lakes, numbered; blue: the committed course; white box: the play area",
    });
    fs::write(
        out.join("summary.json"),
        serde_json::to_string_pretty(&summary)?,
    )?;
    println!("{}", serde_json::to_string_pretty(&summary["candidates"])?);
    Ok(())
}

/// **The committed river measured for a width proposal** (`--widths`):
/// routes nothing and changes no rule. Over the square that holds the whole
/// course and the play area's box with 600 m round them, it writes `widths.json` and three rasters:
///
/// - `shade.png`: the current recipe's shaded ground, `--size` pixels;
/// - `water.png`: where the simulation's rule says water stands
///   ([`mercs_terrain::rivers::RiverField::water`]), twice that size;
/// - `guard.png`: the river's guard (white on open ground, black on a
///   clearing, the 100 m ramp between).
///
/// `widths.json` holds, at each of the course's 20 m steps: the point, the
/// water's level, the bed's half width, the valley's width, the guard
/// there, how wide a half width keeps the guard at one on both banks
/// (`clear`, by 5 m to 80 m), and recipe 6's ground against the level at
/// 10 m steps across to 80 m either side (`across`, metres; the left bank
/// first); then the lakes, the play area's box and everything a mission
/// placed. A script draws the plans and the proposal from it
/// (the water lane's `plan.py`).
fn width_plan(
    uncut: &Relief,
    cut: &Relief,
    recipe: Recipe,
    inputs: &MaskInputs,
    play: ([f64; 2], [f64; 2]),
    size: u32,
    out: &Path,
) -> Result<(), DynError> {
    use mercs_terrain::rivers::{GUARD, GUARD_SHORT, STEP};
    let rivers = cut.rivers().ok_or("no river on this scene")?;
    let points = rivers.points();
    let (levels, widths, valleys) = (rivers.levels(), rivers.widths(), rivers.valleys());
    let bases = rivers.bases();
    let n = points.len();
    let (mut low, mut high) = play;
    for p in points {
        for axis in 0..2 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    let region = Region {
        centre: [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5],
        half: (high[0] - low[0]).max(high[1] - low[1]) * 0.5 + 60_000.0,
        size,
    };
    // The river's own guard: 100 m to recipe 10, 25 m from recipe 11.
    let guard = |x: f64, z: f64| rivers.guard(x, z);
    let round = |v: f64, places: f64| (v * places).round() / places;
    let mut steps = Vec::with_capacity(n);
    for k in 0..n {
        let p = points[k];
        let (a, b) = (points[k.saturating_sub(1)], points[(k + 1).min(n - 1)]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let length = (dx * dx + dz * dz).sqrt().max(1.0);
        // To the left of the way the steps run.
        let normal = [-dz / length, dx / length];
        let at = |offset: f64| [p[0] + offset * normal[0], p[1] + offset * normal[1]];
        let here = guard(p[0], p[1]);
        let mut clear = 0.0;
        if here == 1.0 {
            for i in 1..=16 {
                let reach = f64::from(i) * 500.0;
                let (left, right) = (at(reach), at(-reach));
                if guard(left[0], left[1]) != 1.0 || guard(right[0], right[1]) != 1.0 {
                    break;
                }
                clear = reach;
            }
        }
        let across: Vec<f64> = (-8..=8)
            .map(|i| {
                let q = at(f64::from(i) * 1_000.0);
                round((uncut.height(q[0], q[1]) - levels[k]) / 100.0, 100.0)
            })
            .collect();
        steps.push(json!({
            "p": [round(p[0], 10.0), round(p[1], 10.0)],
            "level_m": round(levels[k] / 100.0, 100.0),
            "half_m": round(widths[k] / 100.0, 1000.0),
            "own_half_m": round(bases[k] / 100.0, 1000.0),
            "valley_m": round(valleys[k] / 100.0, 10.0),
            "guard": round(here, 1000.0),
            "clear_m": clear / 100.0,
            "across": across,
        }));
    }

    create_new_dir(out)?;
    let shaded = preview::render(cut, &region);
    write_png(&out.join("shade.png"), region.size, &shaded.shade)?;
    let fine = Region {
        size: size * 2,
        ..region
    };
    let mut water = Vec::with_capacity((fine.size as usize).pow(2));
    for row in 0..fine.size {
        for column in 0..fine.size {
            let [x, z] = fine.world(column, row);
            water.push(if rivers.water(x, z).is_some() {
                [40, 120, 255, 255]
            } else {
                [0, 0, 0, 0]
            });
        }
    }
    write_png(&out.join("water.png"), fine.size, &water)?;
    let mut held = Vec::with_capacity((region.size as usize).pow(2));
    for row in 0..region.size {
        for column in 0..region.size {
            let [x, z] = region.world(column, row);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let v = (guard(x, z) * 255.0).round() as u8;
            held.push([v, v, v, 255]);
        }
    }
    write_png(&out.join("guard.png"), region.size, &held)?;

    let points_of = |list: &[Point]| -> Vec<[f64; 2]> {
        list.iter()
            .map(|p| [round(p[0], 1.0), round(p[1], 1.0)])
            .collect()
    };
    let summary = json!({
        "schema": "mercs-river-preview-widths/2",
        "recipe": recipe.version(),
        "units": "world units (100 to the metre) unless a name ends _m",
        "region": { "centre": region.centre, "half": region.half, "size": region.size },
        "play": { "low": play.0, "high": play.1 },
        "step": STEP,
        "guard": if recipe.mends_rivers() { GUARD_SHORT } else { GUARD },
        "steps": steps,
        "lakes": rivers.lakes().iter().map(|lake| json!({
            "centre": lake.centre,
            "radius": lake.radius,
            "level_m": round(lake.level / 100.0, 100.0),
        })).collect::<Vec<_>>(),
        "markers": points_of(&inputs.markers),
        "spawns": points_of(&inputs.spawns),
        "boxes": inputs.boxes.iter().map(|b| [b.min[0], b.min[1], b.max[0], b.max[1]]).collect::<Vec<_>>(),
        "spheres": inputs.spheres.iter().map(|c| [c.centre[0], c.centre[1], c.radius]).collect::<Vec<_>>(),
        "routes": inputs.routes.iter().map(|route| points_of(route)).collect::<Vec<_>>(),
        "roads": inputs.roads.iter().map(|t| points_of(t)).collect::<Vec<_>>(),
    });
    fs::write(out.join("widths.json"), serde_json::to_string(&summary)?)?;
    let wet = (0..n)
        .filter(|&k| rivers.water(points[k][0], points[k][1]).is_some())
        .count();
    println!(
        "river-preview: {n} steps of 20 m ({:.1} km), {wet} in water, {} lakes; the bed {:.1} to {:.1} m wide; the square {:.0} m a side at {:.2} m a pixel",
        n as f64 * STEP / 100_000.0,
        rivers.lakes().len(),
        widths.iter().copied().fold(f64::INFINITY, f64::min) / 50.0,
        widths.iter().copied().fold(f64::NEG_INFINITY, f64::max) / 50.0,
        region.half / 50.0,
        region.pixel() / 100.0,
    );
    Ok(())
}

/// Which kinds of placed shape block the play area's centre.
fn blocking_kinds(inputs: &MaskInputs, p: Point, keep: f64) -> Vec<&'static str> {
    let rules = MaskRules {
        falloff: keep,
        ..CLEARANCES
    };
    let one = |name: &'static str, only: MaskInputs| {
        (Mask::new(&only, &rules).value(p[0], p[1]) < 1.0).then_some(name)
    };
    [
        one(
            "boxes",
            MaskInputs {
                boxes: inputs.boxes.clone(),
                ..MaskInputs::default()
            },
        ),
        one(
            "spheres",
            MaskInputs {
                spheres: inputs.spheres.clone(),
                ..MaskInputs::default()
            },
        ),
        one(
            "markers",
            MaskInputs {
                markers: inputs.markers.clone(),
                ..MaskInputs::default()
            },
        ),
        one(
            "spawns",
            MaskInputs {
                spawns: inputs.spawns.clone(),
                ..MaskInputs::default()
            },
        ),
        one(
            "sheets",
            MaskInputs {
                sheets: inputs.sheets.clone(),
                ..MaskInputs::default()
            },
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn create_new_dir(path: &Path) -> Result<(), DynError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    fs::create_dir(path).map_err(|error| {
        format!(
            "{}: {error} (river-preview writes only into a new directory)",
            path.display()
        )
    })?;
    Ok(())
}

fn write_png(path: &Path, size: u32, pixels: &[[u8; 4]]) -> Result<(), DynError> {
    fs::write(path, mercs_render::png::encode_rgba(size, size, pixels))
        .map_err(|error| format!("{}: {error}", path.display()).into())
}
