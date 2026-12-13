//! **The gait bench** (`docs/PLAN_MECH_IK.md`, M0): a chassis driven through
//! walk, run, reverse, turn in place and stop, drawn from the side on flat
//! ground, a ramp, steps and a relief-steep hillside, with each foot's
//! foothold marked, so the owner can judge the Enhanced gait against the
//! recovered one.
//!
//! `--probe gait-review [--mech <chassis>] [<mission arguments>]` flies the
//! player's Mech through the program below in the real client (its throttle
//! ramp, its gait selector, its walk cycle on the mission tick), records each
//! tick's travel and pose, and draws them into `MERCS_RENDER_OUT`:
//!
//! - `<chassis>-sheet.png`: the grounds down, the program's moments across;
//! - `<chassis>-strip-<ground>.png`: one walk and one run cycle frame by
//!   frame on one ground;
//! - `<chassis>.mp4`: the whole program on all four grounds at once (when
//!   `ffmpeg` is on the path; `MERCS_GAIT_REVIEW_VIDEO=0` skips it);
//! - `<chassis>.txt`: the measurements, one line a phase and ground.
//!
//! **What the grounds are.** The travel and the pose are the client's own;
//! the grounds are the bench's, laid along the line the Mech walks, so every
//! chassis meets the same ramp and the same steps. Under today's gait the
//! drawn body stands where the simulation stands it, on the ground under its
//! centre, and the recovered contact lift
//! ([`mercs_assets::pose::foot_contact_lift`]) puts its lowest foot there: so
//! the bench draws the body at the ground under its root plus that lift,
//! which is what the client draws on a slope.
//!
//! **What is marked.** Each leg's foothold is the middle of its sole's
//! contact points ([`mercs_assets::gait::LegRig::sole_points`]), posed. A leg
//! is *down* when its sole is within [`CONTACT_BAND`] of the lowest sole,
//! which is the foot the lift stands on. A down foot is a filled dot, with a
//! red tick down to the ground when it is buried and a yellow one up when it
//! hangs; the bar along the ground under it runs from where it came down to
//! where it is now, so **a foot that slides draws a bar** and a planted one a
//! dot. The left leg is blue, the right orange.
//!
//! Not one of the probes `all` runs: it writes pictures.

use std::io::Write as _;

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_assets::chassis_animation::ChassisAnimation;
use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::gait::walk::{Gait, GaitInput, GaitRig};
use mercs_assets::gait::{self, LegRig};
use mercs_assets::pose::{self, Pose};
use mercs_render::overlay::{Overlay, Rect};
use mercs_render::raster::Framebuffer;

use crate::Client;

/// Ticks a second, the mission's.
const TICKS: f32 = crate::scene::TICKS_PER_SECOND;

/// A foot within this much of the lowest sole counts as down, model units.
pub const CONTACT_BAND: f32 = 6.0;

/// The band a sole's contact points are taken from, model units.
const SOLE_BAND: f32 = 3.0;

/// A foot further than this from its ground is marked buried or hanging.
const GAP_MARKED: f32 = 5.0;

/// One phase of the program: its name, seconds, throttle, reverse, turn.
struct Phase {
    name: &'static str,
    seconds: f32,
    throttle: f32,
    reverse: bool,
    turn: f32,
}

/// **The program**: every gait the selector has, a stop after each kind of
/// travel, and a turn on the spot. The throttle bands are the selector's:
/// slow below a quarter, walking to three quarters, running above
/// ([`mercs_sim::movement::classic_gait_throttle`]).
const PROGRAM: [Phase; 9] = [
    Phase {
        name: "stand",
        seconds: 1.0,
        throttle: 0.0,
        reverse: false,
        turn: 0.0,
    },
    Phase {
        name: "slow walk",
        seconds: 5.0,
        throttle: 0.15,
        reverse: false,
        turn: 0.0,
    },
    Phase {
        name: "walk",
        seconds: 5.0,
        throttle: 0.5,
        reverse: false,
        turn: 0.0,
    },
    Phase {
        name: "run",
        seconds: 6.0,
        throttle: 1.0,
        reverse: false,
        turn: 0.0,
    },
    Phase {
        name: "stop",
        seconds: 6.0,
        throttle: 0.0,
        reverse: false,
        turn: 0.0,
    },
    Phase {
        name: "reverse",
        seconds: 6.0,
        throttle: 0.5,
        reverse: true,
        turn: 0.0,
    },
    Phase {
        name: "stop after reverse",
        seconds: 5.0,
        throttle: 0.0,
        reverse: false,
        turn: 0.0,
    },
    Phase {
        name: "turn in place",
        seconds: 5.0,
        throttle: 0.0,
        reverse: false,
        turn: 1.0,
    },
    Phase {
        name: "settle",
        seconds: 4.0,
        throttle: 0.0,
        reverse: false,
        turn: 0.0,
    },
];

/// The bench's grounds, laid along the line of travel `s` (model units from
/// the start, forward positive); each repeats every 4,000 units so a Mech
/// meets it wherever the program has taken it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    Flat,
    /// Up at 1 in 3 (18°) for 1,200, level for 800, down at 1 in 3.
    Ramp,
    /// Five 80-unit risers 320 apart up, a landing, five down.
    Steps,
    /// A swell 700 high and 4,000 long: 29° at its steepest, the relief's
    /// cap (ADR 0048).
    Hill,
}

impl Ground {
    pub const ALL: [Ground; 4] = [Ground::Flat, Ground::Ramp, Ground::Steps, Ground::Hill];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Ground::Flat => "flat",
            Ground::Ramp => "ramp",
            Ground::Steps => "steps",
            Ground::Hill => "hill",
        }
    }

    /// The ground's height at `s`.
    #[must_use]
    pub fn height(self, s: f32) -> f32 {
        let p = s.rem_euclid(4_000.0);
        match self {
            Ground::Flat => 0.0,
            Ground::Ramp => {
                if p < 800.0 {
                    0.0
                } else if p < 2_000.0 {
                    (p - 800.0) / 3.0
                } else if p < 2_800.0 {
                    400.0
                } else {
                    (400.0 - (p - 2_800.0) / 3.0).max(0.0)
                }
            }
            Ground::Steps => {
                let up = (0..5).filter(|i| p >= 600.0 + 320.0 * *i as f32).count();
                let down = (0..5).filter(|i| p >= 2_600.0 + 320.0 * *i as f32).count();
                80.0 * (up as f32 - down as f32)
            }
            Ground::Hill => 350.0 * (1.0 - (std::f32::consts::TAU * p / 4_000.0).cos()),
        }
    }
}

/// One tick of the flight.
pub struct Sample {
    pub tick: i32,
    pub phase: usize,
    /// Travel along the start's heading, and across it, model units.
    pub s: f32,
    pub across: f32,
    /// Heading from the start's, degrees.
    pub turned: f32,
    pub pose: Pose,
    /// The throttle ramp, `0..=1`: what the selector reads.
    pub ramp: f32,
}

/// The flight's record.
pub struct Flight {
    pub chassis: String,
    pub samples: Vec<Sample>,
}

/// How far from the mission's other actors the bench stands the Mech,
/// model units: out of their reach for the program's 43 seconds, so nothing
/// but the drive moves it. `MERCS_GAIT_REVIEW_APART` overrides it.
const APART: f32 = 60_000.0;

/// **Stand the player away from everything**, facing on: the program is
/// about the gait, and a Mech the mission's actors shoot at or run into
/// travels by more than its drive.
fn stand_apart(client: &mut Client) {
    let apart = std::env::var("MERCS_GAIT_REVIEW_APART")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .unwrap_or(APART);
    let runtime = &mut client.runtime;
    let here = runtime.pilots[0].mech.position;
    // Away from the other actors' middle, or straight on when there are none.
    let (mut x, mut z, mut n) = (0.0_f32, 0.0_f32, 0.0_f32);
    for actor in &runtime.ai {
        x += actor.mech.position.x;
        z += actor.mech.position.z;
        n += 1.0;
    }
    let (sin, cos) = runtime.pilots[0]
        .mech
        .heading_degrees
        .to_radians()
        .sin_cos();
    let (mut dx, mut dz) = if n > 0.0 {
        (here.x - x / n, here.z - z / n)
    } else {
        (sin, cos)
    };
    let length = dx.hypot(dz);
    if length > 0.0 {
        dx /= length;
        dz /= length;
    } else {
        (dx, dz) = (sin, cos);
    }
    let (ax, az) = (here.x + dx * apart, here.z + dz * apart);
    let y = runtime.support.height_below(ax, az, 1.0e6);
    let at = mercs_sim::movement::Vector3 { x: ax, y, z: az };
    runtime.pilots[0].mech.position = at;
    runtime.pilots[0].mech.integrated_position = at;
    runtime.pilots[0].previous_position = at;
    runtime.pilots[0].mech.motion_x.velocity = 0.0;
    runtime.pilots[0].mech.motion_y.velocity = 0.0;
    runtime.pilots[0].mech.motion_z.velocity = 0.0;
    println!(
        "gait review: stood {apart:.0} apart at ({ax:.0}, {y:.0}, {az:.0}), facing {:.0}",
        runtime.pilots[0].mech.heading_degrees
    );
}

/// **Fly the program** in `client`, the player's Mech already running.
pub fn fly(client: &mut Client) -> Result<Flight, String> {
    let chassis = client.player_chassis.clone();
    if !client.animations.contains_key(&chassis) {
        return Err(format!("{chassis} has no walk cycle"));
    }
    if !client.models.contains_key(&chassis) {
        return Err(format!("{chassis} has no model"));
    }
    stand_apart(client);
    let start = client.runtime.pilots[0].mech.position;
    let heading = client.runtime.pilots[0].mech.heading_degrees;
    let (sin, cos) = heading.to_radians().sin_cos();
    let mut samples = Vec::new();
    for (index, phase) in PROGRAM.iter().enumerate() {
        let actions = ActionState {
            throttle: phase.throttle,
            reverse: phase.reverse,
            turn: phase.turn,
            ..ActionState::default()
        };
        #[allow(clippy::cast_possible_truncation)]
        let ticks = (phase.seconds * TICKS).round() as i32;
        for _ in 0..ticks {
            client.step(&actions);
            client.leave_cockpit_due();
            let mech = &client.runtime.pilots[0].mech;
            let (dx, dz) = (mech.position.x - start.x, mech.position.z - start.z);
            let pose = match (
                client.player_animation.as_ref(),
                client.animations.get(&chassis),
                client.models.get(&chassis),
            ) {
                (Some(actor), Some(animation), Some(model)) => actor.pose(model, animation),
                (_, _, Some(model)) => Pose::rest(model),
                _ => return Err("the model went away".to_owned()),
            };
            if samples.len() % 181 == 0 {
                println!(
                    "gait review: {:>5.1} s {:<18} s {:>7.0} across {:>6.0} y {:>6.0} turned {:>6.1} throttle ramp {:.2} reverse {} fall {} destroyed {} key {}",
                    samples.len() as f32 / TICKS,
                    phase.name,
                    dx * sin + dz * cos,
                    dx * cos - dz * sin,
                    mech.position.y - start.y,
                    mech.heading_degrees - heading,
                    mech.throttle_ramp.current,
                    mech.reverse_direction,
                    mech.fall.is_some(),
                    mech.destroyed,
                    client.player_animation.as_ref().map_or(
                        -1,
                        mercs_assets::chassis_animation::ActorAnimation::primary_key
                    ),
                );
            }
            samples.push(Sample {
                tick: client.runtime.tick,
                phase: index,
                s: dx * sin + dz * cos,
                across: dx * cos - dz * sin,
                turned: mech.heading_degrees - heading,
                pose,
                ramp: mech.throttle_ramp.current,
            });
        }
    }
    Ok(Flight { chassis, samples })
}

/// One leg's foothold in one tick.
#[derive(Debug, Clone, Copy)]
struct Foot {
    /// The posed foothold, model space.
    at: [f32; 3],
    /// Its sole's lowest point above the model's lowest sole.
    above_lowest: f32,
    /// Its sole's lowest point, model space: what touches the ground.
    low: f32,
}

/// The two legs' footholds and the lift, per tick.
struct Footing {
    feet: Vec<[Foot; 2]>,
    lifts: Vec<f32>,
}

fn footing(model: &ChassisModel, legs: &[LegRig; 2], samples: &[Sample]) -> Footing {
    let soles: Vec<Vec<(usize, [f32; 3])>> = legs
        .iter()
        .map(|leg| {
            // Each contact point with the part that carries it: the part
            // whose geometry reaches lowest at that point.
            let points = leg.sole_points(model, SOLE_BAND);
            points
                .into_iter()
                .filter_map(|p| {
                    leg.below_knee
                        .iter()
                        .copied()
                        .find(|&part| {
                            model.triangles[model.part_nodes[part].triangles.clone()]
                                .iter()
                                .flatten()
                                .any(|v| v.x == p[0] && v.y == p[1] && v.z == p[2])
                        })
                        .map(|part| (part, p))
                })
                .collect()
        })
        .collect();
    let mut feet = Vec::with_capacity(samples.len());
    let mut lifts = Vec::with_capacity(samples.len());
    for sample in samples {
        let lift = pose::foot_contact_lift(model, &sample.pose);
        let read = |leg: usize| -> Foot {
            let posed: Vec<[f32; 3]> = soles[leg]
                .iter()
                .map(|&(part, p)| gait::posed(&sample.pose, part, p))
                .collect();
            let n = posed.len().max(1) as f32;
            let at = posed.iter().fold([0.0; 3], |a, p| {
                [a[0] + p[0] / n, a[1] + p[1] / n, a[2] + p[2] / n]
            });
            let low = posed.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
            Foot {
                at,
                above_lowest: low + lift,
                low,
            }
        };
        feet.push([read(0), read(1)]);
        lifts.push(lift);
    }
    Footing { feet, lifts }
}

/// What a phase measured on one ground.
#[derive(Debug, Default, Clone)]
struct Measure {
    stances: usize,
    slide_sum: f32,
    slide_max: f32,
    buried: f32,
    hanging: f32,
    travel: f32,
    cycling_after_stop: Option<f32>,
    /// Of that, how long after the Mech itself stood still (the drive
    /// coasts for seconds after the throttle comes off).
    cycling_after_standing: Option<f32>,
}

/// The tick in `ticks` from which the Mech moves no more: its travel and
/// heading still to the end.
fn stood_at(flight: &Flight, ticks: &[usize]) -> usize {
    ticks
        .windows(2)
        .rev()
        .find(|pair| {
            let (a, b) = (&flight.samples[pair[0]], &flight.samples[pair[1]]);
            (a.s - b.s).abs() > 0.05
                || (a.across - b.across).abs() > 0.05
                || (a.turned - b.turned).abs() > 0.01
        })
        .map_or(ticks[0], |pair| pair[1])
}

fn measure(flight: &Flight, footing: &Footing, ground: Ground, phase: usize) -> Measure {
    let mut m = Measure::default();
    let ticks: Vec<usize> = (0..flight.samples.len())
        .filter(|&i| flight.samples[i].phase == phase)
        .collect();
    let (Some(&first), Some(&last)) = (ticks.first(), ticks.last()) else {
        return m;
    };
    m.travel = flight.samples[last].s - flight.samples[first].s;
    for leg in 0..2 {
        let mut down_since: Option<f32> = None;
        let mut moved = 0.0_f32;
        for &i in &ticks {
            let sample = &flight.samples[i];
            let foot = footing.feet[i][leg];
            let world_s = sample.s + foot.at[2];
            if foot.above_lowest <= CONTACT_BAND {
                let root_y = ground.height(sample.s);
                let foot_y = root_y + footing.lifts[i] + foot.low;
                let gap = foot_y - ground.height(world_s);
                m.buried = m.buried.max(-gap);
                m.hanging = m.hanging.max(gap);
                match down_since {
                    None => {
                        down_since = Some(world_s);
                        moved = 0.0;
                    }
                    Some(from) => moved = moved.max((world_s - from).abs()),
                }
            } else if down_since.take().is_some() {
                m.stances += 1;
                m.slide_sum += moved;
                m.slide_max = m.slide_max.max(moved);
            }
        }
        if down_since.is_some() && moved > 0.0 {
            m.stances += 1;
            m.slide_sum += moved;
            m.slide_max = m.slide_max.max(moved);
        }
    }
    if PROGRAM[phase].name.starts_with("stop") || PROGRAM[phase].name == "settle" {
        // How long the legs went on cycling: the last tick the pose moved.
        let moving = ticks.windows(2).rev().find(|pair| {
            let (a, b) = (&footing.feet[pair[0]], &footing.feet[pair[1]]);
            (0..2).any(|leg| {
                (a[leg].at[1] - b[leg].at[1]).abs() > 0.05
                    || (a[leg].at[2] - b[leg].at[2]).abs() > 0.05
            })
        });
        m.cycling_after_stop = Some(moving.map_or(0.0, |pair| (pair[1] - first) as f32 / TICKS));
        let stood = stood_at(flight, &ticks);
        m.cycling_after_standing =
            Some(moving.map_or(0.0, |pair| pair[1].saturating_sub(stood) as f32 / TICKS));
    }
    m
}

/// A side view's frame: where the camera looks and how big a unit is.
struct View {
    width: u32,
    height: u32,
    /// Pixels a model unit.
    scale: f32,
    /// The world point at the frame's horizontal middle and at its floor
    /// line.
    s: f32,
    y: f32,
}

impl View {
    fn to_screen(&self, s: f32, y: f32) -> (f32, f32) {
        (
            self.width as f32 * 0.5 + (s - self.s) * self.scale,
            self.height as f32 * 0.8 - (y - self.y) * self.scale,
        )
    }
}

const SKY: [u8; 4] = [228, 232, 236, 255];
const EARTH: [u8; 4] = [150, 136, 112, 255];
const EARTH_EDGE: [u8; 4] = [70, 60, 45, 255];
const LEFT: [u8; 4] = [40, 100, 220, 255];
const RIGHT: [u8; 4] = [235, 120, 20, 255];
const BURIED: [u8; 4] = [220, 20, 20, 255];
const HANGING: [u8; 4] = [230, 200, 0, 255];
const INK: [u8; 4] = [20, 20, 20, 255];

/// Which leg moves each part: 0 left, 1 right, 2 neither.
fn part_legs(model: &ChassisModel, legs: &[LegRig; 2]) -> Vec<u8> {
    let mut out = vec![2_u8; model.part_nodes.len()];
    for (index, leg) in legs.iter().enumerate() {
        let root = leg.hip_mount.as_ref().unwrap_or(&leg.joints[0]);
        for part in model.parts_moved_by_binding(root.node) {
            out[part] = index as u8;
        }
    }
    out
}

/// Fill one triangle into `frame`, depth-tested (nearer is smaller).
fn fill_triangle(frame: &mut Framebuffer, corners: [(f32, f32, f32); 3], colour: [u8; 4]) {
    let (w, h) = (frame.width as i32, frame.height as i32);
    let min_x = corners
        .iter()
        .map(|c| c.0)
        .fold(f32::MAX, f32::min)
        .floor()
        .max(0.0) as i32;
    let max_x = corners
        .iter()
        .map(|c| c.0)
        .fold(f32::MIN, f32::max)
        .ceil()
        .min((w - 1) as f32) as i32;
    let min_y = corners
        .iter()
        .map(|c| c.1)
        .fold(f32::MAX, f32::min)
        .floor()
        .max(0.0) as i32;
    let max_y = corners
        .iter()
        .map(|c| c.1)
        .fold(f32::MIN, f32::max)
        .ceil()
        .min((h - 1) as f32) as i32;
    let [a, b, c] = corners;
    let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    if area.abs() < 1e-6 {
        return;
    }
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let w0 = ((b.0 - px) * (c.1 - py) - (b.1 - py) * (c.0 - px)) / area;
            let w1 = ((c.0 - px) * (a.1 - py) - (c.1 - py) * (a.0 - px)) / area;
            let w2 = 1.0 - w0 - w1;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            let depth = w0 * a.2 + w1 * b.2 + w2 * c.2;
            let index = y as usize * frame.width as usize + x as usize;
            if depth < frame.depth[index] {
                frame.depth[index] = depth;
                frame.colour[index] = colour;
            }
        }
    }
}

/// Shade a base colour by a face's normal against a light from the front,
/// above and the viewer's side.
fn shade(base: [u8; 4], normal: [f32; 3]) -> [u8; 4] {
    let light = [0.35_f32, 0.8, 0.48];
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    let lit = if length > 0.0 {
        ((normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2]) / length).abs()
    } else {
        0.5
    };
    let k = 0.35 + 0.65 * lit;
    [
        (f32::from(base[0]) * k) as u8,
        (f32::from(base[1]) * k) as u8,
        (f32::from(base[2]) * k) as u8,
        255,
    ]
}

/// The posed model's triangles, each vertex placed by `place` into screen
/// `(x, y, depth)`.
fn draw_model(
    frame: &mut Framebuffer,
    model: &ChassisModel,
    pose: &Pose,
    leg_of: &[u8],
    place: impl Fn([f32; 3]) -> (f32, f32, f32),
) {
    for (index, part) in model.part_nodes.iter().enumerate() {
        let base = match leg_of[index] {
            0 => [150, 170, 215, 255],
            1 => [220, 175, 140, 255],
            _ => [175, 175, 175, 255],
        };
        let affine = pose.affine(index);
        let moved = |v: &mercs_assets::mesh::MeshVertex| -> [f32; 3] {
            let p = [f64::from(v.x), f64::from(v.y), f64::from(v.z)];
            match affine {
                Some(m) => {
                    let r = |row: [f64; 4]| {
                        (row[0] * p[0] + row[1] * p[1] + row[2] * p[2] + row[3]) as f32
                    };
                    [r(m[0]), r(m[1]), r(m[2])]
                }
                None => [v.x, v.y, v.z],
            }
        };
        for triangle in &model.triangles[part.triangles.clone()] {
            let p = [
                moved(&triangle[0]),
                moved(&triangle[1]),
                moved(&triangle[2]),
            ];
            let u = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
            let v = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
            let normal = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            fill_triangle(
                frame,
                [place(p[0]), place(p[1]), place(p[2])],
                shade(base, normal),
            );
        }
    }
}

fn dot(overlay: &mut Overlay<'_>, at: (f32, f32), radius: i32, colour: [u8; 4], filled: bool) {
    let (cx, cy) = (at.0 as i32, at.1 as i32);
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let d = dx * dx + dy * dy;
            if d <= radius * radius && (filled || d >= (radius - 1) * (radius - 1)) {
                overlay.blend(cx + dx, cy + dy, colour);
            }
        }
    }
}

fn thick_line(overlay: &mut Overlay<'_>, from: (f32, f32), to: (f32, f32), colour: [u8; 4]) {
    for offset in -1..=1 {
        overlay.line(
            (from.0 as i32, from.1 as i32 + offset),
            (to.0 as i32, to.1 as i32 + offset),
            colour,
        );
    }
}

/// Everything a frame needs besides its tick.
struct Bench<'a> {
    flight: &'a Flight,
    model: &'a ChassisModel,
    leg_of: Vec<u8>,
    footing: Footing,
    /// The planted gait (M1) on each ground, in [`Ground::ALL`]'s order.
    planted: Vec<Planted>,
}

/// Which gait a frame draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gaits {
    /// Today's recovered gait: the cycle on the tick, the contact lift.
    Today,
    /// The planted gait of `docs/PLAN_MECH_IK.md`, M1.
    Planted,
}

/// One leg's sole under the planted gait, one tick.
#[derive(Debug, Clone, Copy, Default)]
struct PlantedFoot {
    /// The sole's middle, world (`x` across, `z` along `s`).
    at: [f32; 3],
    /// The least gap from a contact point to the ground under it: negative
    /// buried, positive hanging.
    gap: f32,
    down: bool,
}

/// The planted gait flown over the bench's record on one ground.
struct Planted {
    /// Every third tick's pose, the body's height in it.
    poses: Vec<Pose>,
    feet: Vec<[PlantedFoot; 2]>,
}

/// The ticks a stored planted pose stands for.
const PLANTED_EVERY: usize = 3;

impl Planted {
    fn pose(&self, tick: usize) -> &Pose {
        &self.poses[(tick / PLANTED_EVERY).min(self.poses.len() - 1)]
    }
}

/// Each contact point of each leg with the part that carries it.
fn contacts(model: &ChassisModel, legs: &[LegRig; 2]) -> Vec<Vec<(usize, [f32; 3])>> {
    legs.iter()
        .map(|leg| {
            leg.sole_points(model, SOLE_BAND)
                .into_iter()
                .filter_map(|p| {
                    leg.below_knee
                        .iter()
                        .copied()
                        .find(|&part| {
                            model.triangles[model.part_nodes[part].triangles.clone()]
                                .iter()
                                .flatten()
                                .any(|v| v.x == p[0] && v.y == p[1] && v.z == p[2])
                        })
                        .map(|part| (part, p))
                })
                .collect()
        })
        .collect()
}

/// **Fly the planted gait** over the bench's record on `ground`: the
/// client's own travel, heading and throttle ramp each tick, the ground the
/// bench lays, the body and the feet the gait's.
fn plant(
    model: &ChassisModel,
    animation: &ChassisAnimation,
    rig: &GaitRig,
    soles: &[Vec<(usize, [f32; 3])>],
    flight: &Flight,
    ground: Ground,
) -> Planted {
    let tuning = crate::mech_gait::tuning_from_env();
    let height = |_x: f32, z: f32| ground.height(z);
    let mut gait = Gait::new();
    let mut out = Planted {
        poses: Vec::with_capacity(flight.samples.len() / PLANTED_EVERY + 1),
        feet: Vec::with_capacity(flight.samples.len()),
    };
    let dt = 1.0 / TICKS;
    let mut last: Option<([f32; 3], f32)> = None;
    for (tick, sample) in flight.samples.iter().enumerate() {
        let position = [sample.across, ground.height(sample.s), sample.s];
        let (sin, cos) = sample.turned.to_radians().sin_cos();
        let (speed, turn_rate, step) = match last {
            Some((p, turned)) => (
                ((position[0] - p[0]) * sin + (position[2] - p[2]) * cos) / dt,
                (sample.turned - turned) / dt,
                dt,
            ),
            None => (0.0, 0.0, 0.0),
        };
        last = Some((position, sample.turned));
        let input = GaitInput {
            dt: step,
            position,
            heading_degrees: sample.turned,
            speed,
            drift: 0.0,
            turn_rate,
            run_share: crate::mech_gait::run_share(sample.ramp),
            commanded: f32::NAN,
            jets: false,
            supported: true,
            climb: 0.0,
            torso: &[],
        };
        let (pose, frame) = gait.step(rig, model, animation, &input, &height, &tuning);
        let mut feet = [PlantedFoot::default(); 2];
        for (leg, foot) in feet.iter_mut().enumerate() {
            let n = soles[leg].len().max(1) as f32;
            let mut mid = [0.0_f32; 3];
            let mut gap = f32::MAX;
            for &(part, p) in &soles[leg] {
                let q = gait::posed(&pose, part, p);
                let w = [
                    position[0] + q[0] * cos + q[2] * sin,
                    position[1] + q[1],
                    position[2] - q[0] * sin + q[2] * cos,
                ];
                mid = [mid[0] + w[0] / n, mid[1] + w[1] / n, mid[2] + w[2] / n];
                gap = gap.min(w[1] - ground.height(w[2]));
            }
            *foot = PlantedFoot {
                at: mid,
                gap,
                down: frame.down[leg],
            };
        }
        out.feet.push(feet);
        if tick % PLANTED_EVERY == 0 {
            out.poses.push(pose);
        }
    }
    out
}

/// What a phase measured under the planted gait on one ground, as
/// [`measure`] does today's.
fn measure_planted(flight: &Flight, planted: &Planted, phase: usize) -> Measure {
    let mut m = Measure::default();
    let ticks: Vec<usize> = (0..flight.samples.len())
        .filter(|&i| flight.samples[i].phase == phase)
        .collect();
    let (Some(&first), Some(&last)) = (ticks.first(), ticks.last()) else {
        return m;
    };
    m.travel = flight.samples[last].s - flight.samples[first].s;
    for leg in 0..2 {
        let mut down_since: Option<[f32; 3]> = None;
        let mut moved = 0.0_f32;
        for &i in &ticks {
            let foot = planted.feet[i][leg];
            if foot.down {
                m.buried = m.buried.max(-foot.gap);
                m.hanging = m.hanging.max(foot.gap);
                match down_since {
                    None => {
                        down_since = Some(foot.at);
                        moved = 0.0;
                    }
                    Some(from) => {
                        moved = moved.max((foot.at[0] - from[0]).hypot(foot.at[2] - from[2]));
                    }
                }
            } else if down_since.take().is_some() {
                m.stances += 1;
                m.slide_sum += moved;
                m.slide_max = m.slide_max.max(moved);
            }
        }
        if down_since.is_some() && moved > 0.0 {
            m.stances += 1;
            m.slide_sum += moved;
            m.slide_max = m.slide_max.max(moved);
        }
    }
    if PROGRAM[phase].name.starts_with("stop") || PROGRAM[phase].name == "settle" {
        // How long the legs went on stepping: the last tick a sole moved in
        // the world.
        let moving = ticks.windows(2).rev().find(|pair| {
            let (a, b) = (&planted.feet[pair[0]], &planted.feet[pair[1]]);
            (0..2).any(|leg| (0..3).any(|axis| (a[leg].at[axis] - b[leg].at[axis]).abs() > 0.05))
        });
        m.cycling_after_stop = Some(moving.map_or(0.0, |pair| (pair[1] - first) as f32 / TICKS));
        let stood = stood_at(flight, &ticks);
        m.cycling_after_standing =
            Some(moving.map_or(0.0, |pair| pair[1].saturating_sub(stood) as f32 / TICKS));
    }
    m
}

impl Bench<'_> {
    /// Where leg `leg`'s current stance came down, in world `s`, or `None`
    /// when it is in the air.
    fn stance_start(&self, tick: usize, leg: usize) -> Option<f32> {
        if self.footing.feet[tick][leg].above_lowest > CONTACT_BAND {
            return None;
        }
        let mut first = tick;
        while first > 0
            && self.footing.feet[first - 1][leg].above_lowest <= CONTACT_BAND
            && self.flight.samples[first - 1].phase == self.flight.samples[tick].phase
        {
            first -= 1;
        }
        Some(self.flight.samples[first].s + self.footing.feet[first][leg].at[2])
    }

    /// Where a planted leg's current stance came down, in world `s`.
    fn planted_stance_start(&self, planted: &Planted, tick: usize, leg: usize) -> Option<f32> {
        if !planted.feet[tick][leg].down {
            return None;
        }
        let mut first = tick;
        while first > 0
            && planted.feet[first - 1][leg].down
            && self.flight.samples[first - 1].phase == self.flight.samples[tick].phase
        {
            first -= 1;
        }
        Some(planted.feet[first][leg].at[2])
    }

    /// One side view of tick `tick` on `ground`, `width` by `height`.
    fn side(
        &self,
        tick: usize,
        ground: Ground,
        width: u32,
        height: u32,
        gaits: Gaits,
    ) -> Framebuffer {
        let sample = &self.flight.samples[tick];
        let planted = match gaits {
            Gaits::Planted => Ground::ALL
                .iter()
                .position(|g| *g == ground)
                .and_then(|i| self.planted.get(i)),
            Gaits::Today => None,
        };
        // Under the planted gait the pose carries the body's height, and
        // there is no contact lift.
        let lift = if planted.is_some() {
            0.0
        } else {
            self.footing.lifts[tick]
        };
        let pose = planted.map_or(&sample.pose, |p| p.pose(tick));
        let root_y = ground.height(sample.s);
        let scale = height as f32 * 0.62 / self.model.height().max(1.0);
        let view = View {
            width,
            height,
            scale,
            s: sample.s,
            y: root_y,
        };
        let mut frame = Framebuffer::new(width, height);
        frame.clear(SKY);
        frame.clear_depth();
        // The ground, filled below its line.
        for x in 0..width {
            let s = view.s + (x as f32 + 0.5 - width as f32 * 0.5) / scale;
            let (_, top) = view.to_screen(s, ground.height(s));
            let top = top.max(0.0) as u32;
            for y in top.min(height)..height {
                frame.colour[(y * width + x) as usize] = if y == top { EARTH_EDGE } else { EARTH };
            }
        }
        // The Mech, forward to the right, so its right side (the model's
        // `-X`) is the one towards the viewer.
        let depth_span = self.model.bounds.half_extents()[0].max(1.0) * 2.0;
        draw_model(&mut frame, self.model, pose, &self.leg_of, |p| {
            let (x, y) = view.to_screen(sample.s + p[2], root_y + lift + p[1]);
            (x, y, 0.5 + p[0] / depth_span)
        });
        let mut overlay = Overlay::new(&mut frame);
        if let Some(planted) = planted {
            for leg in 0..2 {
                let foot = planted.feet[tick][leg];
                let colour = if leg == 0 { LEFT } else { RIGHT };
                let at = view.to_screen(foot.at[2], foot.at[1]);
                match self.planted_stance_start(planted, tick, leg) {
                    Some(from) => {
                        let ground_y = ground.height(foot.at[2]);
                        if foot.gap.abs() > GAP_MARKED {
                            let to = view.to_screen(foot.at[2], foot.at[1] - foot.gap);
                            thick_line(
                                &mut overlay,
                                at,
                                to,
                                if foot.gap < 0.0 { BURIED } else { HANGING },
                            );
                        }
                        let a = view.to_screen(from, ground.height(from));
                        let b = view.to_screen(foot.at[2], ground_y);
                        thick_line(&mut overlay, (a.0, a.1 + 4.0), (b.0, b.1 + 4.0), colour);
                        dot(&mut overlay, (a.0, a.1 + 4.0), 2, colour, true);
                        dot(&mut overlay, at, 4, colour, true);
                    }
                    None => dot(&mut overlay, at, 4, colour, false),
                }
            }
            return frame;
        }
        for leg in 0..2 {
            let foot = self.footing.feet[tick][leg];
            let colour = if leg == 0 { LEFT } else { RIGHT };
            let world_s = sample.s + foot.at[2];
            let foot_y = root_y + lift + foot.low;
            let at = view.to_screen(world_s, foot_y);
            match self.stance_start(tick, leg) {
                Some(from) => {
                    let ground_y = ground.height(world_s);
                    let gap = foot_y - ground_y;
                    if gap.abs() > GAP_MARKED {
                        let to = view.to_screen(world_s, ground_y);
                        thick_line(
                            &mut overlay,
                            at,
                            to,
                            if gap < 0.0 { BURIED } else { HANGING },
                        );
                    }
                    // The slide: from where it came down to where it is.
                    let a = view.to_screen(from, ground.height(from));
                    let b = view.to_screen(world_s, ground_y);
                    thick_line(&mut overlay, (a.0, a.1 + 4.0), (b.0, b.1 + 4.0), colour);
                    dot(&mut overlay, (a.0, a.1 + 4.0), 2, colour, true);
                    dot(&mut overlay, at, 4, colour, true);
                }
                None => dot(&mut overlay, at, 4, colour, false),
            }
        }
        frame
    }

    /// The turn seen from above, `size` square: the feet's paths over the
    /// phase so far, and the Mech at `tick`.
    fn top(&self, tick: usize, size: u32, gaits: Gaits) -> Framebuffer {
        let sample = &self.flight.samples[tick];
        let planted = match gaits {
            Gaits::Planted => self.planted.first(),
            Gaits::Today => None,
        };
        let pose = planted.map_or(&sample.pose, |p| p.pose(tick));
        let reach = self.model.sphere_radius.max(1.0) * 1.3;
        let scale = size as f32 * 0.5 / reach;
        let (cx, cz) = (sample.across, sample.s);
        // From above, forward up the page and the left to the left.
        let place = |left: f32, forward: f32| {
            (
                size as f32 * 0.5 - (left - cx) * scale,
                size as f32 * 0.5 - (forward - cz) * scale,
            )
        };
        let mut frame = Framebuffer::new(size, size);
        frame.clear(SKY);
        frame.clear_depth();
        let model_height = self.model.height().max(1.0);
        // A model point in the start's frame: across to the left, and
        // forward. The model's `+X` is its left, and a positive turn takes
        // its forward towards the start's left (`heading = atan2(x, z)`).
        let world = |s: &Sample, p: [f32; 3]| {
            let (sin, cos) = s.turned.to_radians().sin_cos();
            (
                s.across + p[0] * cos + p[2] * sin,
                s.s - p[0] * sin + p[2] * cos,
            )
        };
        draw_model(&mut frame, self.model, pose, &self.leg_of, |p| {
            let (x, z) = world(sample, p);
            let (sx, sy) = place(x, z);
            (sx, sy, 1.0 - p[1] / model_height)
        });
        let mut overlay = Overlay::new(&mut frame);
        let phase = sample.phase;
        for leg in 0..2 {
            let colour = if leg == 0 { LEFT } else { RIGHT };
            let mut last: Option<(f32, f32)> = None;
            for i in (0..=tick).filter(|&i| self.flight.samples[i].phase == phase) {
                let (x, z) = match planted {
                    Some(p) => (p.feet[i][leg].at[0], p.feet[i][leg].at[2]),
                    None => world(&self.flight.samples[i], self.footing.feet[i][leg].at),
                };
                let at = place(x, z);
                if let Some(prev) = last {
                    overlay.line(
                        (prev.0 as i32, prev.1 as i32),
                        (at.0 as i32, at.1 as i32),
                        colour,
                    );
                }
                last = Some(at);
            }
            if let Some(at) = last {
                dot(&mut overlay, at, 4, colour, true);
            }
        }
        frame
    }
}

/// `frame` pasted into `sheet` at `(x, y)`.
fn paste(sheet: &mut Framebuffer, frame: &Framebuffer, x: u32, y: u32) {
    for row in 0..frame.height {
        for column in 0..frame.width {
            let (tx, ty) = (x + column, y + row);
            if tx < sheet.width && ty < sheet.height {
                sheet.colour[(ty * sheet.width + tx) as usize] =
                    frame.colour[(row * frame.width + column) as usize];
            }
        }
    }
}

fn label(sheet: &mut Framebuffer, x: i32, y: i32, text: &str) {
    let mut overlay = Overlay::new(sheet);
    let width = Overlay::text_width(text, 2);
    overlay.fill_rect(Rect::new(x - 2, y - 2, width + 4, 18), [255, 255, 255, 200]);
    overlay.text(x, y, 2, text, INK);
}

fn write_png(path: &std::path::Path, frame: &Framebuffer) -> bool {
    let bytes: Vec<u8> = frame.colour.iter().flatten().copied().collect();
    image::RgbaImage::from_raw(frame.width, frame.height, bytes)
        .is_some_and(|image| image.save(path).is_ok())
}

/// The tick `seconds` into phase `name`, or its last.
fn tick_in(flight: &Flight, name: &str, seconds: f32) -> Option<usize> {
    let phase = PROGRAM.iter().position(|p| p.name == name)?;
    let first = flight.samples.iter().position(|s| s.phase == phase)?;
    let last = flight.samples.iter().rposition(|s| s.phase == phase)?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = first + (seconds * TICKS) as usize;
    Some(at.min(last))
}

/// What the review wrote.
#[derive(Debug, Default)]
pub struct Outcome {
    pub written: Vec<String>,
    pub lines: Vec<String>,
}

/// One line of measurements.
fn measure_line(name: &str, gait: &str, phase: &Phase, ground: Ground, m: &Measure) -> String {
    let mut line = format!(
        "{name} {gait:<7} {:<18} {:<5} travel {:>7.0}  stances {:>2}  slide mean {:>5.0} max {:>5.0}  buried {:>4.0}  hanging {:>4.0}",
        phase.name,
        ground.name(),
        m.travel,
        m.stances,
        if m.stances > 0 {
            m.slide_sum / m.stances as f32
        } else {
            0.0
        },
        m.slide_max,
        m.buried,
        m.hanging,
    );
    if let Some(cycling) = m.cycling_after_stop {
        line.push_str(&format!("  legs move for {cycling:.1} s"));
    }
    if let Some(after) = m.cycling_after_standing {
        line.push_str(&format!(", {after:.1} s after the Mech stood"));
    }
    line
}

/// The sheet's moments: a title, the program's phase and seconds into it.
const MOMENTS: [(&str, &str, f32); 6] = [
    ("walk", "walk", 3.0),
    ("run", "run", 4.0),
    ("stop +1 s", "stop", 1.0),
    ("stop +3 s", "stop", 3.0),
    ("reverse", "reverse", 4.0),
    ("turn", "turn in place", 3.0),
];

/// **The sheet**: the grounds down, the moments across, for `rows` (one
/// gait per ground, or both one under the other).
fn sheet(bench: &Bench<'_>, title: &str, rows: &[(Ground, Gaits)]) -> Framebuffer {
    let (cell_w, cell_h) = (420_u32, 300_u32);
    let header = 28_u32;
    let mut sheet = Framebuffer::new(
        cell_w * MOMENTS.len() as u32,
        header + cell_h * rows.len() as u32,
    );
    sheet.clear([255, 255, 255, 255]);
    label(&mut sheet, 6, 6, title);
    for (row, (ground, gaits)) in rows.iter().enumerate() {
        for (column, (moment, phase, seconds)) in MOMENTS.iter().enumerate() {
            let Some(tick) = tick_in(bench.flight, phase, *seconds) else {
                continue;
            };
            let first_of_gait = rows.iter().position(|(_, g)| g == gaits) == Some(row);
            let frame = if *phase == "turn in place" {
                if !first_of_gait {
                    continue;
                }
                bench.top(tick, cell_h, *gaits)
            } else {
                bench.side(tick, *ground, cell_w, cell_h, *gaits)
            };
            let (x, y) = (column as u32 * cell_w, header + row as u32 * cell_h);
            paste(&mut sheet, &frame, x, y);
            let who = match gaits {
                Gaits::Today => "today",
                Gaits::Planted => "planted",
            };
            let caption = if *phase == "turn in place" {
                format!("{moment} (from above), {who}")
            } else {
                format!("{moment}, {}, {who}", ground.name())
            };
            label(&mut sheet, x as i32 + 6, y as i32 + 6, &caption);
        }
    }
    sheet
}

/// **Draw the flight**: the sheets, the strips, the video and the
/// measurements, into `folder`, today's gait and the planted one (M1).
pub fn draw(client: &Client, flight: &Flight, folder: &std::path::Path) -> Result<Outcome, String> {
    let model = client
        .models
        .get(&flight.chassis)
        .ok_or_else(|| format!("{} has no model", flight.chassis))?;
    let animation = client
        .animations
        .get(&flight.chassis)
        .ok_or_else(|| format!("{} has no walk cycle", flight.chassis))?;
    let legs = gait::read_legs(model)
        .map_err(|why| format!("{}: legs unread: {why:?}", flight.chassis))?;
    let rig = GaitRig::new(model, animation)
        .map_err(|why| format!("{}: no planted gait: {why:?}", flight.chassis))?;
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let soles = contacts(model, &legs);
    let started = std::time::Instant::now();
    let planted: Vec<Planted> = Ground::ALL
        .iter()
        .map(|&ground| plant(model, animation, &rig, &soles, flight, ground))
        .collect();
    let per_tick = started.elapsed().as_secs_f64() * 1.0e6
        / (flight.samples.len() as f64 * Ground::ALL.len() as f64).max(1.0);
    let bench = Bench {
        flight,
        model,
        leg_of: part_legs(model, &legs),
        footing: footing(model, &legs, &flight.samples),
        planted,
    };
    let mut out = Outcome::default();
    let name = &flight.chassis;

    // The measurements, today's then the planted gait's.
    for (phase_index, phase) in PROGRAM.iter().enumerate() {
        for (g, ground) in Ground::ALL.iter().enumerate() {
            let m = measure(flight, &bench.footing, *ground, phase_index);
            out.lines
                .push(measure_line(name, "today", phase, *ground, &m));
            let m = measure_planted(flight, &bench.planted[g], phase_index);
            out.lines
                .push(measure_line(name, "planted", phase, *ground, &m));
        }
    }
    out.lines.push(format!(
        "{name} planted gait: {per_tick:.1} us a tick to step and solve (this machine, release); \
         walk stride {:.0}, creep cadence {:.2} Hz",
        rig.walk_stride(),
        rig.hz_floor
    ));
    for timing in rig.timings() {
        out.lines.push(format!(
            "{name} seed {:<7} duty {:.2} stride {:>5.0} step {:>4.0}/{:<4.0} hips carriage {:>5.0} bob {:>4.0} pitch {:>5.1}",
            timing.segment.name(),
            timing.duty,
            timing.stride,
            timing.feet[0].lift,
            timing.feet[1].lift,
            timing.hips_mean,
            timing.hips_bob,
            timing.hips_pitch,
        ));
    }
    let text = folder.join(format!("{name}.txt"));
    if std::fs::write(&text, out.lines.join("\n") + "\n").is_ok() {
        out.written.push(text.display().to_string());
    }

    // The sheets: the planted gait alone, laid as M0's; and the two gaits
    // one under the other on every ground.
    let planted_rows: Vec<(Ground, Gaits)> =
        Ground::ALL.iter().map(|&g| (g, Gaits::Planted)).collect();
    let both_rows: Vec<(Ground, Gaits)> = Ground::ALL
        .iter()
        .flat_map(|&g| [(g, Gaits::Today), (g, Gaits::Planted)])
        .collect();
    for (file, title, rows) in [
        (
            format!("{name}-sheet.png"),
            format!("{name}: the planted gait (M1 bench)"),
            &planted_rows,
        ),
        (
            format!("{name}-compare.png"),
            format!("{name}: today's recovered gait over the planted gait (M1)"),
            &both_rows,
        ),
    ] {
        let frame = sheet(&bench, &title, rows);
        let path = folder.join(file);
        if write_png(&path, &frame) {
            out.written.push(path.display().to_string());
        }
    }

    // The strips: a walk and a run cycle frame by frame, on each ground,
    // under the planted gait.
    let header = 28_u32;
    for ground in Ground::ALL {
        let frames = 10_u32;
        let (w, h) = (300_u32, 260_u32);
        let mut strip = Framebuffer::new(w * frames, h * 2 + header);
        strip.clear([255, 255, 255, 255]);
        label(
            &mut strip,
            6,
            6,
            &format!("{name}: walk (top) and run, {}, planted", ground.name()),
        );
        for (row, phase) in ["walk", "run"].iter().enumerate() {
            let Some(start) = tick_in(flight, phase, 2.0) else {
                continue;
            };
            // Two seconds of each, whatever the cadence.
            let span = (TICKS * 2.0) as usize;
            for frame_index in 0..frames {
                let tick = start + span * frame_index as usize / frames as usize;
                if tick >= flight.samples.len() {
                    break;
                }
                let frame = bench.side(tick, ground, w, h, Gaits::Planted);
                paste(&mut strip, &frame, frame_index * w, header + row as u32 * h);
            }
        }
        let path = folder.join(format!("{name}-strip-{}.png", ground.name()));
        if write_png(&path, &strip) {
            out.written.push(path.display().to_string());
        }
    }

    // The video: all four grounds, today's left and the planted gait right.
    let video = std::env::var("MERCS_GAIT_REVIEW_VIDEO").map_or(true, |v| v != "0");
    if video {
        match write_video(&bench, folder) {
            Ok(path) => out.written.push(path),
            Err(why) => out.lines.push(format!("{name}: no video: {why}")),
        }
    }
    Ok(out)
}

fn write_video(bench: &Bench<'_>, folder: &std::path::Path) -> Result<String, String> {
    let (w, h) = (480_u32, 240_u32);
    let header = 28_u32;
    let (width, height) = (w * 2, header + h * 4);
    let path = folder.join(format!("{}.mp4", bench.flight.chassis));
    let mut child = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
        ])
        .arg(format!("{width}x{height}"))
        .args([
            "-r", "60", "-i", "-", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "20",
        ])
        .arg(&path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("ffmpeg: no stdin")?;
    let samples = &bench.flight.samples;
    for tick in (0..samples.len()).step_by(PLANTED_EVERY) {
        let mut frame = Framebuffer::new(width, height);
        frame.clear([255, 255, 255, 255]);
        let sample = &samples[tick];
        label(
            &mut frame,
            6,
            6,
            &format!(
                "{}  {:.1} s  {}   left: today's gait   right: planted (M1)",
                bench.flight.chassis,
                (sample.tick - samples[0].tick) as f32 / TICKS,
                PROGRAM[sample.phase].name
            ),
        );
        for (row, ground) in Ground::ALL.iter().enumerate() {
            for (column, gaits) in [Gaits::Today, Gaits::Planted].iter().enumerate() {
                let panel = bench.side(tick, *ground, w, h, *gaits);
                paste(
                    &mut frame,
                    &panel,
                    column as u32 * w,
                    header + row as u32 * h,
                );
            }
            label(
                &mut frame,
                6,
                (header + row as u32 * h + 6) as i32,
                ground.name(),
            );
        }
        let bytes: Vec<u8> = frame.colour.iter().flatten().copied().collect();
        stdin
            .write_all(&bytes)
            .map_err(|e| format!("ffmpeg: {e}"))?;
    }
    drop(stdin);
    let status = child.wait().map_err(|e| format!("ffmpeg: {e}"))?;
    if !status.success() {
        return Err(format!("ffmpeg exited {status}"));
    }
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grounds_are_continuous_where_they_should_be_and_bounded() {
        for ground in [Ground::Flat, Ground::Ramp, Ground::Hill] {
            let mut last = ground.height(-8_000.0);
            for step in -7_999..8_000 {
                let h = ground.height(step as f32);
                assert!((h - last).abs() < 1.0, "{ground:?} jumps at {step}");
                assert!((0.0..=700.0).contains(&h));
                last = h;
            }
        }
        // The steps rise and fall by their risers and come back to zero.
        assert_eq!(Ground::Steps.height(0.0), 0.0);
        assert_eq!(Ground::Steps.height(2_400.0), 400.0);
        assert_eq!(Ground::Steps.height(3_990.0), 0.0);
        assert_eq!(Ground::Steps.height(4_700.0), 80.0);
    }

    #[test]
    fn the_hill_is_as_steep_as_the_relief_allows_and_no_steeper() {
        let steepest = (0..4_000)
            .map(|s| (Ground::Hill.height(s as f32 + 1.0) - Ground::Hill.height(s as f32)).abs())
            .fold(0.0_f32, f32::max);
        let degrees = steepest.atan().to_degrees();
        assert!((28.0..=30.0).contains(&degrees), "{degrees}");
    }
}
