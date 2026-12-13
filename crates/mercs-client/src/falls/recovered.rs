//! **The original's falls** (Classic's correction, W7), as both builds
//! spawn, move and draw them (`docs/reverse-engineering/weather.md`, *The
//! falls, read to the draw*; 16-bit `0x1006E1E0`, `0x1006E516`,
//! `0x1006EF1A`/`0x1006F053`, `0x1006F520`/`0x1006F659`; 8-bit
//! `0x10061F80`, `0x100621C0`, `0x100627C0`/`0x100628E0`,
//! `0x10062C50`/`0x10062D70`).
//!
//! Nine cells about the camera, each spawning `rate` falls a second at
//! 10,000 units above the world's zero, at most 45 alive; a fall moves by
//! its velocity and drift each tick and is freed at or below zero, with no
//! splash. **Rain** draws its first two points as streaks a sixteenth of its
//! velocity long, white at an eighth (the 16-bit build's sliver, mode
//! `0x11`). **Snow and ash** draw their first point as a dash a quarter of
//! their drift long, in the colour table's entry for its depth (the 8-bit
//! build's; the 16-bit build computes the entry and then draws a fixed
//! grey, a lost wire this client does not reproduce).
//!
//! **Host choices, labelled.** The draws come off this module's own stream,
//! not the simulation's (see [`super`]). The cells spawn and move once a
//! frame by the frame's ticks, as the original does, when the first view
//! draws. A streak's width is a pixel of the original's 480 lines, scaled
//! to the frame's height ([`line_width`]).
use super::{OnScreen, View, segment};
use mercs_render::device::DeviceVertex;
use mercs_render::math::Vec3;

/// The ticks in a second, which every per-second quantity is divided by.
const TICKS: f32 = 181.0;
/// The cells' offsets about the camera, on `x` and `z` (`0x1006E388`).
const CELL_OFFSET: f32 = 16_384.0;
/// Where a fall starts: the cell's height, with no camera term.
const CELL_HEIGHT: f32 = 10_000.0;
/// A cell's span on `x` and `z` (its `y` span is zero).
const CELL_SPAN: i32 = 20_000;
/// The most falls a cell keeps alive (`+0x750`).
const PER_CELL: usize = 45;
/// The original's frame height, which a line's pixel is scaled from.
const ORIGINAL_LINES: f32 = 480.0;
/// The most ticks one step moves: about one of the original's frames
/// (its captures average 2.3 to 2.7 ticks a frame).
const STEP_TICKS: u32 = 3;
/// The rain's colour word, `0x20FFFFFF`: white at an alpha of 32.
const RAIN_COLOUR: [u8; 4] = [255, 255, 255, 0x20];

/// Which of the two falls a record's kind spawns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Kind 1 (anything but 2): streaks.
    Rain,
    /// Kind 2: dashes, snow or ash by the palette.
    Snow,
}

/// One fall: its place, its velocity (the cell's, sideways speed on `x`
/// and `z`), its own drift, and its first two points.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fall {
    position: [f32; 3],
    drift: [f32; 3],
    points: [[f32; 3]; 2],
}

/// One cell.
#[derive(Debug, Clone, PartialEq)]
struct Cell {
    offset: [f32; 2],
    accumulator: f32,
    falls: Vec<Fall>,
}

/// **The nine cells** of one mission's record.
#[derive(Debug, Clone, PartialEq)]
pub struct Cells {
    pub kind: Kind,
    /// Falls a tick a cell: the record's rate over 181.
    per_tick: f32,
    /// The fall's velocity, units a second: `(vx, vy, vx)`.
    velocity: [f32; 3],
    /// The colour table, palette indices nearest first.
    pub table: [u8; 32],
    cells: Vec<Cell>,
    random: u32,
    last_tick: Option<u32>,
}

impl Cells {
    /// The cells a record asks for, seeded by the scene.
    #[must_use]
    pub fn new(record: &mercs_formats::bwd::WeatherRecord, seed: u32) -> Self {
        let kind = if record.kind == 2 {
            Kind::Snow
        } else {
            Kind::Rain
        };
        let [vx, vy, _] = record.velocity_or_default();
        let table = record
            .colours_or_default()
            .map(|index| u8::try_from(index.clamp(0, 255)).unwrap_or(0));
        let offsets = [-CELL_OFFSET, 0.0, CELL_OFFSET];
        let cells = (0..9)
            .map(|i| Cell {
                offset: [offsets[i % 3], offsets[i / 3]],
                accumulator: 0.0,
                falls: Vec::with_capacity(PER_CELL),
            })
            .collect();
        Self {
            kind,
            per_tick: record.rate_or_default() as f32 / TICKS,
            velocity: [vx as f32, vy as f32, vx as f32],
            table,
            cells,
            random: seed | 1,
            last_tick: None,
        }
    }

    /// A draw in `0..n` off this module's own stream (xorshift32), where
    /// the original draws `table[cursor++] % n` off the shared one.
    fn draw(&mut self, n: i32) -> i32 {
        let mut x = self.random;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.random = x;
        (x % n.max(1) as u32) as i32
    }

    /// How many falls are alive.
    #[must_use]
    pub fn alive(&self) -> usize {
        self.cells.iter().map(|c| c.falls.len()).sum()
    }

    /// **Advance to `tick`**, in steps of at most [`STEP_TICKS`], about as
    /// the original's frames step it: each step moves every fall and frees
    /// those at or below the world's zero, then spawns each cell's whole
    /// part about the camera. The first frame of a flight (or one whose
    /// tick goes back, a new flight in the same process) starts empty and
    /// fills over the last four seconds' ticks, as the frames before it
    /// would have; a long stall likewise steps at most four seconds.
    pub fn advance(&mut self, tick: u32, camera: Vec3, far: f32) {
        let warm = TICKS as u32 * 4;
        let mut at = match self.last_tick {
            Some(last) if tick >= last => last.max(tick.saturating_sub(warm)),
            _ => {
                for cell in &mut self.cells {
                    cell.falls.clear();
                    cell.accumulator = 0.0;
                }
                tick.saturating_sub(warm)
            }
        };
        self.last_tick = Some(tick);
        while at < tick {
            let step = (tick - at).min(STEP_TICKS);
            self.step(step as f32, camera, far);
            at += step;
        }
    }

    /// One step of `ticks`.
    fn step(&mut self, ticks: f32, camera: Vec3, far: f32) {
        let velocity = self.velocity;
        for index in 0..self.cells.len() {
            let mut falls = std::mem::take(&mut self.cells[index].falls);
            falls.retain(|fall| fall.position[1] > 0.0);
            for fall in &mut falls {
                let down = velocity[1] - self.draw(10) as f32;
                fall.position[0] += (velocity[0] + fall.drift[0]) * ticks / TICKS;
                fall.position[1] += (down + fall.drift[1]) * ticks / TICKS;
                fall.position[2] += (velocity[2] + fall.drift[2]) * ticks / TICKS;
            }
            self.cells[index].falls = falls;
        }
        for index in 0..self.cells.len() {
            let accumulator = self.cells[index].accumulator + ticks * self.per_tick;
            let whole = accumulator.trunc();
            self.cells[index].accumulator = accumulator - whole;
            for _ in 0..whole as u32 {
                let offset = self.cells[index].offset;
                let x = offset[0] + (self.draw(CELL_SPAN) - CELL_SPAN / 2) as f32 + camera.x;
                let z = offset[1] + (self.draw(CELL_SPAN) - CELL_SPAN / 2) as f32 + camera.z;
                let place = [x, CELL_HEIGHT, z];
                let away = Vec3::new(x - camera.x, CELL_HEIGHT - camera.y, z - camera.z);
                if away.length() > far || self.cells[index].falls.len() >= PER_CELL {
                    continue;
                }
                let drift = match self.kind {
                    Kind::Rain => [0.0; 3],
                    Kind::Snow => [
                        (self.draw(500) - 250) as f32,
                        0.0,
                        (self.draw(500) - 250) as f32,
                    ],
                };
                let step = velocity.map(|v| v / 16.0);
                let mut points = [[0.0; 3]; 2];
                for (k, point) in points.iter_mut().enumerate() {
                    let along = (k + 2) as f32;
                    *point = [
                        along * step[0] + (self.draw(10) - 5) as f32,
                        along * step[1] + (self.draw(50) - 25) as f32,
                        along * step[2] + (self.draw(10) - 5) as f32,
                    ];
                }
                self.cells[index].falls.push(Fall {
                    position: place,
                    drift,
                    points,
                });
            }
        }
    }

    /// **The falls' quads in one view**: rain's two streaks a fall, snow's
    /// one dash, each in front of the eye. `colour` turns a palette index
    /// into the mission's display colour.
    pub fn quads(
        &self,
        out: &mut Vec<[DeviceVertex; 4]>,
        view: &View,
        far: f32,
        colour: impl Fn(u8) -> [u8; 3],
    ) {
        let width = line_width(view.size.1);
        let at = |point: [f32; 3]| -> Option<OnScreen> {
            view.project(view.relative(point.map(f64::from)))
        };
        let plus = |a: [f32; 3], b: [f32; 3]| [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
        let step = self.velocity.map(|v| v / 16.0);
        for fall in self.cells.iter().flat_map(|c| &c.falls) {
            match self.kind {
                Kind::Rain => {
                    for point in fall.points {
                        let head = plus(fall.position, point);
                        let (Some(a), Some(b)) = (at(head), at(plus(head, step))) else {
                            continue;
                        };
                        // The sliver: nothing at its head, a pixel at its foot.
                        out.push(segment(a, b, 0.0, width, [RAIN_COLOUR; 2]));
                    }
                }
                Kind::Snow => {
                    let head = plus(fall.position, fall.points[0]);
                    let tail = plus(head, fall.drift.map(|d| d / 4.0));
                    let (Some(a), Some(b)) = (at(head), at(tail)) else {
                        continue;
                    };
                    let [r, g, b_] = colour(self.table[depth_entry(a.w, far)]);
                    out.push(segment(a, b, width, width, [[r, g, b_, 255]; 2]));
                }
            }
        }
    }
}

/// **The colour table's entry for a depth**, the 8-bit build's
/// (`0x10062E17`): `|depth| × 32 / far`, held to `0..=31`.
#[must_use]
pub fn depth_entry(depth: f32, far: f32) -> usize {
    if far <= 0.0 {
        return 0;
    }
    ((depth.abs() * 32.0 / far) as usize).min(31)
}

/// **A line's width in pixels**: one of the original's 480 lines, at this
/// frame's height. A host choice, labelled: the original drew one pixel at
/// its own resolution.
#[must_use]
pub fn line_width(height: f32) -> f32 {
    (height / ORIGINAL_LINES).max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_formats::bwd::WeatherRecord;

    fn record(kind: i32, rate: Option<i32>, velocity: Option<[i32; 3]>) -> WeatherRecord {
        WeatherRecord {
            kind,
            flags: 0,
            velocity,
            rate,
            first_colour: None,
            colours: None,
        }
    }

    /// **The default rain fills to about the original's count**: 14 a
    /// second in each of nine cells, a second's fall from 100 m, so about
    /// 126 alive, and none above the cap.
    #[test]
    fn the_default_rain_keeps_about_a_second_of_falls() {
        let mut cells = Cells::new(&record(1, None, None), 7);
        let camera = Vec3::new(0.0, 300.0, 0.0);
        for tick in 0..=(181 * 5) {
            cells.advance(tick, camera, 1.0e9);
        }
        let alive = cells.alive();
        assert!((100..=140).contains(&alive), "{alive} alive");
        for cell in &cells.cells {
            assert!(cell.falls.len() <= PER_CELL);
            for fall in &cell.falls {
                assert!(fall.position[1] <= CELL_HEIGHT && fall.position[1] > -1_000.0);
            }
        }
    }

    /// **The `MCC` ash** (20 a second, 50 m a second down): about two
    /// seconds of falls, which the cap of 45 a cell holds to 405.
    #[test]
    fn the_ash_keeps_two_seconds_and_drifts_sideways() {
        let mut cells = Cells::new(&record(2, Some(20), Some([10_000, -5_000, 0])), 9);
        let camera = Vec3::new(0.0, 300.0, 0.0);
        for tick in 0..=(181 * 6) {
            cells.advance(tick, camera, 1.0e9);
        }
        let alive = cells.alive();
        assert!((300..=405).contains(&alive), "{alive} alive");
        // The sideways speed is on x and z both.
        assert_eq!(cells.velocity, [10_000.0, -5_000.0, 10_000.0]);
    }

    /// A spawn farther than the far distance is dropped.
    #[test]
    fn nothing_spawns_beyond_the_far_distance() {
        let mut cells = Cells::new(&record(1, None, None), 3);
        for tick in 0..=181 {
            cells.advance(tick, Vec3::new(0.0, 0.0, 0.0), 5_000.0);
        }
        assert_eq!(cells.alive(), 0);
    }

    /// The entry by depth is the 8-bit build's: nearest first, the last
    /// at the far distance and beyond.
    #[test]
    fn the_colour_entry_runs_with_depth() {
        assert_eq!(depth_entry(0.0, 64_000.0), 0);
        assert_eq!(depth_entry(32_000.0, 64_000.0), 16);
        assert_eq!(depth_entry(64_000.0, 64_000.0), 31);
        assert_eq!(depth_entry(-2_000.0, 64_000.0), 1);
        assert_eq!(line_width(480.0), 1.0);
        assert_eq!(line_width(1_080.0), 2.25);
        assert_eq!(line_width(200.0), 1.0);
    }

    /// The same seed falls the same way: the stream is the module's own.
    #[test]
    fn the_same_seed_falls_the_same() {
        let run = || {
            let mut cells = Cells::new(&record(1, None, None), 11);
            for tick in (0..400).step_by(3) {
                cells.advance(tick, Vec3::new(100.0, 200.0, 300.0), 1.0e9);
            }
            cells
        };
        assert_eq!(run(), run());
    }
}
