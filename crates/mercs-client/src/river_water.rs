//! **The river's water, drawn** (item 11, rivers on green maps): recipe 7's
//! course as a flat sheet at the water's level, five corners across it
//! every step of the course, built once a mission from the relief and
//! handed to the device about the eye each view (`hardware/water.rs`).
//!
//! Each corner keeps its world place in `f64` and its depth over the
//! ground under it (the relief's own height there, the bed and the banks
//! cut), so the shader clears the water to nothing at the shore and
//! darkens it in the middle; the sheet's outer corners stand a little past
//! the bed, under the banks, which hide them. Presentation only: nothing
//! here reaches the simulation.
//!
//! `MERCS_WATER=off` leaves the water undrawn (the channel stays cut).

use mercs_app::relief_install::{RiverField, TerrainRelief};
use mercs_render::device::WaterVertex;

/// `MERCS_WATER=off`: the water undrawn.
pub const LEVER: &str = "MERCS_WATER";

/// The corners across the course, in the bed's half widths from its middle:
/// the outer two a little past the bed's edge, under the bank.
const ACROSS: [f64; 5] = [-1.05, -0.5, 0.0, 0.5, 1.05];

/// How far from the eye the water is drawn: 3 km, past which the drawn
/// ground's coarser levels no longer hold the channel.
pub const REACH: f64 = 300_000.0;

/// One corner: its world place, its flow coordinates and the course's way
/// there, and the water's depth over the ground under it, metres.
#[derive(Debug, Clone, Copy)]
struct Corner {
    world: [f64; 3],
    flow: [f32; 2],
    tangent: [f32; 2],
    depth: f32,
}

/// **One mission's water**: rows of [`ACROSS`] corners, one a step of the
/// course, upstream first; and each lake's disc, as triangles of corners.
#[derive(Debug, Clone)]
pub struct RiverWater {
    rows: Vec<[Corner; ACROSS.len()]>,
    /// Whether each row stands within a lake, where its sheet is left out.
    in_lake: Vec<bool>,
    lakes: Vec<Vec<Corner>>,
}

/// A lake's disc: [`LAKE_SPOKES`] spokes, corners at these shares of the
/// shore's radius out to a little past it, within its lip, which hides it.
const LAKE_SPOKES: usize = 72;
const LAKE_RINGS: [f64; 6] = [0.0, 0.35, 0.65, 0.85, 0.97, 1.02];
/// How fast a lake's ripples drift against the river's.
const LAKE_DRIFT: f32 = 0.15;

/// Whether the lever leaves the water drawn.
#[must_use]
pub fn on() -> bool {
    !matches!(
        std::env::var(LEVER).ok().as_deref().map(str::trim),
        Some("off" | "0")
    )
}

impl RiverWater {
    /// The water of `relief`'s river, if it has one and the lever draws it.
    #[must_use]
    pub fn of(relief: &TerrainRelief) -> Option<RiverWater> {
        if !on() {
            return None;
        }
        let rivers: &RiverField = relief.relief.rivers()?;
        let points = rivers.points();
        let levels = rivers.levels();
        let n = points.len();
        if n < 2 {
            return None;
        }
        // Downstream: the way the level falls.
        let sign = if levels[0] >= levels[n - 1] {
            1.0
        } else {
            -1.0
        };
        let mut along = 0.0_f64;
        let mut rows = Vec::with_capacity(n);
        let mut in_lake = Vec::with_capacity(n);
        for k in 0..n {
            if k > 0 {
                let (dx, dz) = (
                    points[k][0] - points[k - 1][0],
                    points[k][1] - points[k - 1][1],
                );
                along += (dx * dx + dz * dz).sqrt() / 100.0;
            }
            let (a, b) = (points[k.saturating_sub(1)], points[(k + 1).min(n - 1)]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let length = (dx * dx + dz * dz).sqrt().max(1.0);
            let (tx, tz) = (sign * dx / length, sign * dz / length);
            let level = levels[k];
            let half = rivers.widths()[k];
            in_lake.push(
                rivers
                    .lakes()
                    .iter()
                    .any(|lake| lake.past_shore(points[k][0], points[k][1]) < -2.0 * half),
            );
            let row = ACROSS.map(|share| {
                // `share` to the left of the course as the points run.
                let side = share * half;
                let x = points[k][0] - side * dz / length;
                let z = points[k][1] + side * dx / length;
                let ground = relief.relief.height(x, z);
                Corner {
                    world: [x, level, z],
                    flow: [(sign * along) as f32, (sign * side / 100.0) as f32],
                    tangent: [tx as f32, tz as f32],
                    depth: ((level - ground) / 100.0) as f32,
                }
            });
            rows.push(row);
        }
        let lakes: Vec<Vec<Corner>> = rivers
            .lakes()
            .iter()
            .map(|lake| {
                let corner = |spoke: usize, ring: f64| {
                    let angle = spoke as f64 / LAKE_SPOKES as f64 * std::f64::consts::TAU;
                    let (dx, dz) = (angle.cos(), angle.sin());
                    let shore = lake.shore_radius(
                        lake.centre[0] + dx * lake.radius,
                        lake.centre[1] + dz * lake.radius,
                    );
                    let x = lake.centre[0] + dx * shore * ring;
                    let z = lake.centre[1] + dz * shore * ring;
                    Corner {
                        world: [x, lake.level, z],
                        flow: [
                            ((x - lake.centre[0]) / 100.0) as f32,
                            ((z - lake.centre[1]) / 100.0) as f32,
                        ],
                        tangent: [LAKE_DRIFT, 0.0],
                        depth: ((lake.level - relief.relief.height(x, z)) / 100.0) as f32,
                    }
                };
                let mut triangles = Vec::new();
                for spoke in 0..LAKE_SPOKES {
                    let next = (spoke + 1) % LAKE_SPOKES;
                    for pair in LAKE_RINGS.windows(2) {
                        let [a, b] = [pair[0], pair[1]];
                        let quad = [
                            corner(spoke, a),
                            corner(next, a),
                            corner(next, b),
                            corner(spoke, b),
                        ];
                        triangles.extend([quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]]);
                    }
                }
                triangles
            })
            .collect();
        println!(
            "river water: {} rows of {} corners along {:.1} km and {} lakes, drawn within {:.0} m of the eye ({LEVER}=off leaves it undrawn)",
            rows.len(),
            ACROSS.len(),
            along / 1_000.0,
            lakes.len(),
            REACH / 100.0
        );
        Some(RiverWater {
            rows,
            in_lake,
            lakes,
        })
    }

    /// **The triangles within [`REACH`] of `eye`**, about it: two a cell
    /// between neighbouring corners, three corners each.
    #[must_use]
    pub fn triangles_about(&self, eye: [f64; 3]) -> Vec<WaterVertex> {
        let near = |row: &[Corner; ACROSS.len()]| {
            let c = row[ACROSS.len() / 2].world;
            let (dx, dz) = (c[0] - eye[0], c[2] - eye[2]);
            dx * dx + dz * dz < REACH * REACH
        };
        let about = |corner: &Corner| WaterVertex {
            position: std::array::from_fn(|i| (corner.world[i] - eye[i]) as f32),
            flow: corner.flow,
            tangent: corner.tangent,
            depth: corner.depth,
        };
        let mut out = Vec::new();
        for (k, pair) in self.rows.windows(2).enumerate() {
            let [a, b] = [&pair[0], &pair[1]];
            if (!near(a) && !near(b)) || (self.in_lake[k] && self.in_lake[k + 1]) {
                continue;
            }
            for i in 0..ACROSS.len() - 1 {
                // Nothing to draw where all four stand under the banks.
                if [a[i], a[i + 1], b[i], b[i + 1]]
                    .iter()
                    .all(|c| c.depth <= 0.0)
                {
                    continue;
                }
                out.extend([&a[i], &a[i + 1], &b[i + 1], &a[i], &b[i + 1], &b[i]].map(about));
            }
        }
        for lake in &self.lakes {
            let middle = lake[0].world;
            let (dx, dz) = (middle[0] - eye[0], middle[2] - eye[2]);
            if dx * dx + dz * dz > REACH * REACH {
                continue;
            }
            for triangle in lake.chunks_exact(3) {
                if triangle.iter().all(|c| c.depth <= 0.0) {
                    continue;
                }
                out.extend(triangle.iter().map(about));
            }
        }
        out
    }
}
