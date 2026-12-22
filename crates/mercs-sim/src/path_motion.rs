//! **An object moved along an authored path**: the type 5 task's handler,
//! `0x1000E89E`, and the rigid transform its pose puts a placement at.
//!
//! Read from `mercsw.dll`, SHA-256
//! `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`.
//! See `docs/formats/bwd-path-tasks.md`.
//!
//! The handler switches on its first argument: `0` creates the task
//! ([`PathMotion::new`]), `1` ticks it ([`PathMotion::tick`]) and `-1` re-arms
//! it ([`PathMotion::restart`]). The task runner `0x10068235` calls the tick once
//! a main-loop iteration with the mission clock `[0x100A663C]`, 181 ticks a
//! second, and removes the task when the tick returns zero. This project steps
//! that clock one tick at a time, so the task is ticked once a simulation step.
//!
//! The pose is the node's **local** position and rotation, as the handler hands
//! them to `0x1005A79B` and `0x1005AACC`. What it means in the world is
//! [`Rigid::placement`], composed with the space the placement sits in.

use crate::movement::ClassicRamp;
use mercs_maths::Maths;

/// The gain every filter of the task is built with, the double `0.3` pushed at
/// `0x1000ECA8` and its siblings.
pub const FILTER_GAIN: f64 = 0.3;
/// What the ramp initializers `0x10025396` and `0x100254B2` multiply a gain by
/// to make a duration in ticks, the double at `[0x100872C0]`.
pub const FILTER_GAIN_TICKS: f64 = 181.0;
/// The period of the three angle filters, the float `360.0` pushed at
/// `0x1000E9B4`.
pub const ANGLE_WRAP: f32 = 360.0;
/// The divisor of the climb the `rotate` term pitches by, `[0x1008713C]`.
pub const CLIMB_DIVISOR: f32 = 65_536.0;
/// Degrees in a radian, as `[0x10087140]` stores it.
pub const DEGREES_PER_RADIAN: f64 = 57.295_779_513_082_32;

/// **Which rules the path tasks run under** (wave 5's G8, `RULE` version 38,
/// a placeholder; the owner's aside under stage 6's Q11 on spa2's carrier,
/// its cages and the JumpShip's harpoons: "we will still need to fix these
/// issues as they are bugs regardless").
///
/// [`Self::Corrected`] is both presets' column: three corrections, each
/// stated where it is made.
/// - **A climb steeper than the divisor is pitched by `atan2`**
///   ([`aimed_angles_under`]): a correction of Titanium's data fault, which
///   leaves spa2's carrier unposed (not a number) for its last climb in both
///   builds.
/// - **The fly-on departure measures in the runtime frame**
///   ([`MovingPlacement::world_point`]): a fix to this project's own
///   departure, which compared the authored point (z not negated) with the
///   runtime position and flew spa2's JumpShip off its harpoons.
/// - **A cage that lifts away lets go of what stands on it**
///   ([`MovingPlacement::holds_up`]): a correction for this project's
///   one-tick step. The original drops a Mech off a rising plate only when
///   the plate climbs out of its support band in one update, which period
///   frame rates gave and a one-tick step never does.
///
/// [`Self::Before`] is every rule as it stood before, for a recording made
/// before version 38.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PathRepairs {
    /// The rules before `RULE` version 38.
    Before,
    /// The three corrections, both presets.
    #[default]
    Corrected,
}

impl PathRepairs {
    /// Whether the corrections apply.
    #[must_use]
    pub fn corrected(self) -> bool {
        self == Self::Corrected
    }
}

/// How a task repeats, from its first keyword (`+0x18`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathMode {
    /// `loop`, `0`: the last point runs back to the first, and time wraps.
    Loop,
    /// `repeat`, `1`: the path restarts from its first point, filters and all,
    /// once the last point is reached.
    Repeat,
    /// Anything else, `2`: the task ends once the last point is reached.
    OneShot,
}

/// One point of a path, as the loader converts it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathPoint {
    pub position: [f32; 3],
    /// Degrees, in the placement rotation's component order.
    pub angles: [f32; 3],
    /// Ticks from this point to the next.
    pub duration: i32,
}

/// Where a tick leaves the object: its local position and its rotation in
/// degrees, the three angles `0x1005AACC` takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathPose {
    pub position: [f32; 3],
    pub angles: [f32; 3],
}

/// A period-wrapped ramp, `0x100254B2` to build and `0x10025512` to step.
///
/// The linear ramp, [`ClassicRamp`], with three differences read from the
/// step: the difference is taken modulo the period and folded into
/// `(-period/2, period/2]`, there is **no** snap below the epsilon before the
/// step, and the result is taken modulo the period again.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WrappedRamp {
    pub last_tick: i32,
    pub target: f32,
    pub current: f32,
    pub duration_ticks: f32,
    pub period: f32,
}

impl WrappedRamp {
    /// Step to `absolute_ticks` and answer the current value.
    pub fn update(&mut self, absolute_ticks: i32) -> f32 {
        let half = self.period / 2.0;
        let mut difference =
            x87_float(f64::from(self.target - self.current) % f64::from(self.period));
        if difference > half {
            difference -= self.period;
        } else if -half > difference {
            difference += self.period;
        }
        let step = ((absolute_ticks - self.last_tick) as f32 * difference) / self.duration_ticks;
        // The clamp is `0x100253ED`'s, read at the instruction level: with the
        // sign bit set it snaps unless the step is strictly greater — an
        // unordered compare snaps too — and otherwise it snaps when the
        // difference is past the epsilon and the step reaches it. The sign
        // test reads the float's bit, so a NaN takes the first arm; see
        // [`x87_float`] for why that NaN is negative.
        let overshot = (difference.is_sign_negative()
            && step.partial_cmp(&difference) != Some(std::cmp::Ordering::Greater))
            || (difference > crate::movement::RAMP_SNAP_EPSILON && step >= difference);
        self.current = if overshot {
            self.target
        } else {
            self.current + step
        };
        self.current = x87_float(f64::from(self.current) % f64::from(self.period));
        self.last_tick = absolute_ticks;
        self.current
    }
}

/// A value the x87 produced, as the original stores it: a NaN is the FPU's
/// **indefinite**, whose sign bit is set, which is what makes the ramps'
/// sign tests take their snapping arm on one. Rust's own NaN carries no such
/// promise.
fn x87_float(value: f64) -> f32 {
    if value.is_nan() {
        f32::from_bits(0xFFC0_0000)
    } else {
        value as f32
    }
}

/// `0x10045FD8(dx, dz)`: the heading of a segment in degrees, `atan2(dx, dz)`
/// through a 513-entry table.
///
/// The table `0x101FF900` is built at `0x10045E50` as `atan(i / 512)` in
/// degrees for `i < 512`, with entry 512 set to `45`. The function answers the
/// axes exactly: `45` for a segment of no length, `0` or `180` along `z`, `90`
/// or `-90` along `x`, and `45` when `|dx|` and `|dz|` agree within `1e-7`.
/// Otherwise it indexes the table by the smaller ratio, `_ftol(r · 512 + 0.5)`,
/// and folds the octant back with `90 − h`, `180 − h` for negative `dz`, and a
/// negation for negative `dx`.
#[must_use]
pub fn heading(dx: f32, dz: f32) -> f32 {
    const EPSILON: f32 = crate::movement::RAMP_SNAP_EPSILON;
    if dx.abs() < EPSILON {
        if dz.abs() < EPSILON {
            return 45.0;
        }
        return if dz.is_sign_negative() { 180.0 } else { 0.0 };
    }
    if dz.abs() < EPSILON {
        return if dx.is_sign_negative() { -90.0 } else { 90.0 };
    }
    let negative_x = dx.is_sign_negative();
    let negative_z = dz.is_sign_negative();
    let (x, z) = (dx.abs(), dz.abs());
    let mut degrees = if (x - z).abs() < EPSILON {
        45.0
    } else if x < z {
        atan_table(f64::from(x) / f64::from(z))
    } else {
        90.0 - atan_table(f64::from(z) / f64::from(x))
    };
    if negative_z {
        degrees = 180.0 - degrees;
    }
    if negative_x {
        degrees = -degrees;
    }
    degrees
}

/// One entry of `0x101FF900`, chosen as `0x10045FD8` chooses it.
fn atan_table(ratio: f64) -> f32 {
    let index = (ratio * 512.0 + 0.5) as i32;
    if index >= 512 {
        return 45.0;
    }
    ((f64::from(index) / 512.0).arctangent() * 57.295_779_578_552_29) as f32
}

/// A type 5 task: the path, where it is in it and the six filters that ease
/// the object along.
#[derive(Debug, Clone, PartialEq)]
pub struct PathMotion {
    points: Vec<PathPoint>,
    mode: PathMode,
    rotate: bool,
    /// `+0x0C`: the clock the path's time is measured from.
    start: i32,
    /// `+0x10`: every point's duration summed, the last one's included.
    total: i32,
    /// `+0x1C`, `+0x2C`, `+0x3C`.
    position: [ClassicRamp; 3],
    /// `+0x4C`, `+0x60`, `+0x74`.
    angles: [WrappedRamp; 3],
    /// The last pose a tick produced, which is what the object keeps once the
    /// task ends.
    pose: Option<PathPose>,
    ended: bool,
    /// **This project's**: once [`Self::fly_on`] has been asked, the elapsed
    /// time a one-shot keeps extrapolating its last segment to. `Some` also
    /// marks that it has been asked, so it is asked once.
    fly_on_until: Option<i32>,
    /// **This project's correction** ([`PathRepairs::Corrected`]): a climb
    /// steeper than the divisor is pitched by `atan2` rather than left not
    /// a number. Off unless set; [`MovingPlacement::step`] sets it.
    pub steep_climbs_by_atan2: bool,
    /// **G9's correction** ([`crate::spa2_repairs::Spa2Repairs::Corrected`]):
    /// a climb steeper than the divisor is pitched by the `asin` of its
    /// sine clamped to one, ahead of [`Self::steep_climbs_by_atan2`]. Off
    /// unless set; [`MovingPlacement::step`] sets it.
    pub steep_climbs_clamped: bool,
    /// **G9's correction**: the segments after the path's last hold are
    /// flown no faster than its fastest leg before it
    /// ([`departure_plan`]). Off unless set; [`MovingPlacement::step`] sets
    /// it for a placement that [`MovingPlacement::leaves_at_cruise`].
    pub cruise_departure: bool,
    /// [`departure_plan`] of a one-shot's points, worked out once.
    departure: Option<(usize, f64)>,
    /// **Where the last tick was along the path**: the segment it
    /// interpolated and the fraction along it, past one on a last segment
    /// being flown on. What `RULE` 109's lift is read at
    /// ([`crate::path_clearance::Profile::lift_at`]); the tick itself reads
    /// neither.
    progress: Option<(usize, f32)>,
}

/// **Where a one-shot's departure starts, and its cruise speed** (G9): the
/// first segment after the path's last hold (a segment of no length that
/// takes time), and the greatest speed, in units a tick, of the moving
/// segments before that hold. `None` for a path with no hold, nothing
/// after it, or nothing moving before it.
///
/// spa2's carrier, `droper`: it flies three legs at 28.5, 31.2 and 39.7
/// units a tick between its holds over the cages, and then, authored,
/// climbs away at 305 (552 m/s) and flies on at 2,198 (about 4 km/s); its
/// departure is segments 6 and 7 at 39.7.
#[must_use]
pub fn departure_plan(points: &[PathPoint]) -> Option<(usize, f64)> {
    let count = points.len();
    if count < 3 {
        return None;
    }
    let length = |i: usize| segment_length(&points[i], &points[i + 1]);
    let hold = (0..count - 1)
        .rev()
        .find(|&i| length(i) == 0.0 && points[i].duration > 0)?;
    let first = hold + 1;
    if first >= count - 1 {
        return None;
    }
    let cruise = (0..hold)
        .filter(|&i| points[i].duration > 0)
        .map(|i| length(i) / f64::from(points[i].duration))
        .fold(0.0f64, f64::max);
    (cruise > 0.0).then_some((first, cruise))
}

/// The straight distance from `from` to `to`, world units.
fn segment_length(from: &PathPoint, to: &PathPoint) -> f64 {
    (0..3)
        .map(|axis| f64::from(to.position[axis] - from.position[axis]).squared())
        .sum::<f64>()
        .sqrt()
}

/// How much farther a one-shot that ends in flight keeps going, in world
/// units: past any mission's draw reach from wherever it stopped. **This
/// project's own**; see [`PathMotion::fly_on`].
pub const FLY_ON_DISTANCE: f64 = 1_000_000.0;

/// How high above the ground a one-shot must end to fly on, in world units:
/// clear of anything that stands or drives, which ends on the ground.
pub const FLY_ON_MINIMUM_HEIGHT: f64 = 2_000.0;

/// **Whether a one-shot that ended here should fly on**: at least
/// [`FLY_ON_MINIMUM_HEIGHT`] above the ground, its last segment moving and
/// not descending. `end` is where it stopped and `velocity` its last
/// segment's, both in the world.
///
/// A landing dropship, a falling wreck and a harpoon docking on its ship all
/// descend on their last segment, and everything that drives ends on the
/// ground, so all of them stop where they are authored to.
#[must_use]
pub fn flies_on(end: [f64; 3], velocity: [f64; 3], ground: f64) -> bool {
    let speed = velocity.iter().map(|v| v * v).sum::<f64>().sqrt();
    end[1] - ground >= FLY_ON_MINIMUM_HEIGHT && speed > 0.0 && velocity[1] >= 0.0
}

impl PathMotion {
    /// The create message, at `now`. The position filters start at the first
    /// point and the angle filters at zero, all stamped `now`.
    #[must_use]
    pub fn new(points: Vec<PathPoint>, mode: PathMode, rotate: bool, now: i32) -> Self {
        let departure = if mode == PathMode::OneShot {
            departure_plan(&points)
        } else {
            None
        };
        let mut motion = Self {
            points,
            mode,
            rotate,
            start: now,
            total: 0,
            position: [ClassicRamp {
                last_tick: now,
                target: 0.0,
                current: 0.0,
                duration_ticks: filter_ticks(),
            }; 3],
            angles: [WrappedRamp {
                last_tick: now,
                target: 0.0,
                current: 0.0,
                duration_ticks: filter_ticks(),
                period: ANGLE_WRAP,
            }; 3],
            pose: None,
            ended: false,
            fly_on_until: None,
            steep_climbs_by_atan2: false,
            steep_climbs_clamped: false,
            cruise_departure: false,
            departure,
            progress: None,
        };
        motion.restart(now);
        motion
    }

    /// The path's points, as the loader converted them.
    #[must_use]
    pub fn points(&self) -> &[PathPoint] {
        &self.points
    }

    #[must_use]
    pub fn mode(&self) -> PathMode {
        self.mode
    }

    /// Where the last tick was along the path: its segment and the fraction
    /// along it. `None` before the first tick that poses.
    #[must_use]
    pub fn progress(&self) -> Option<(usize, f32)> {
        self.progress
    }

    /// **How far the eased position trails the point the path has
    /// reached**: the position filters' targets less where they are, as a
    /// distance. A fighter at 400 m/s trails by over a hundred metres.
    #[must_use]
    pub fn behind(&self) -> f64 {
        self.position
            .iter()
            .map(|ramp| f64::from(ramp.target - ramp.current).squared())
            .sum::<f64>()
            .sqrt()
    }

    /// **How long segment `index` takes**, in ticks: its first point's
    /// duration, or, under [`Self::cruise_departure`], for a segment of the
    /// departure ([`departure_plan`]), long enough that it is flown no
    /// faster than the cruise. The last point's own duration is the
    /// authored one.
    #[must_use]
    pub fn segment_ticks(&self, index: usize) -> i32 {
        let authored = self.points.get(index).map_or(0, |p| p.duration);
        let Some((first, cruise)) = self.departure.filter(|_| self.cruise_departure) else {
            return authored;
        };
        if index < first || index + 1 >= self.points.len() {
            return authored;
        }
        let paced = (segment_length(&self.points[index], &self.points[index + 1]) / cruise).ceil();
        authored.max(paced.min(f64::from(i32::MAX / 4)) as i32)
    }

    /// The path's first point: where its position filters are seeded.
    #[must_use]
    pub fn first_point(&self) -> Option<PathPoint> {
        self.points.first().copied()
    }

    /// The last segment a one-shot runs, as its first point, its last point
    /// and its duration: the vector [`Self::fly_on`] continues.
    #[must_use]
    pub fn last_segment(&self) -> Option<(PathPoint, PathPoint)> {
        let count = self.points.len();
        (count >= 2).then(|| (self.points[count - 2], self.points[count - 1]))
    }

    /// **This project's departure: a one-shot that has ended keeps flying**
    /// along its last segment, at that segment's speed, for
    /// [`FLY_ON_DISTANCE`] more, and then stops.
    ///
    /// The original ends the task and leaves the object where it is
    /// (`0x1000EFB1`–`0x1000EFC6`; the runner's removal `0x1006810A` does not
    /// touch the node). A fighter authored to fly out of sight then hangs in
    /// the sky wherever it stopped, which the original's draw reach hides
    /// (*inferred*: it culls past the `VIEW` far) and this project's wider
    /// reach does not. The caller decides which ends qualify, with
    /// [`flies_on`].
    ///
    /// Answers whether it took: only an ended one-shot not asked before, with
    /// a last segment that moves, does.
    pub fn fly_on(&mut self) -> bool {
        if !self.ended || self.mode != PathMode::OneShot || self.fly_on_until.is_some() {
            return false;
        }
        self.fly_on_until = Some(i32::MIN);
        let Some((from, to)) = self.last_segment() else {
            return false;
        };
        let count = self.points.len();
        let length = segment_length(&from, &to);
        let ticks = self.segment_ticks(count - 2);
        if ticks <= 0 || length <= 0.0 {
            return false;
        }
        let speed = length / f64::from(ticks);
        let extra = (FLY_ON_DISTANCE / speed)
            .ceil()
            .min(f64::from(i32::MAX / 2)) as i32;
        let arrival = (0..count - 1).fold(0i32, |sum, index| {
            sum.wrapping_add(self.segment_ticks(index))
        });
        self.fly_on_until = Some(arrival.saturating_add(extra));
        self.ended = false;
        true
    }

    /// The re-arm message, `-1`: the clock restarts at `now`, the filters are
    /// seeded again and the total is summed again.
    pub fn restart(&mut self, now: i32) {
        self.start = now;
        self.seed(now);
        self.total = self
            .points
            .iter()
            .fold(0i32, |sum, p| sum.wrapping_add(p.duration));
    }

    fn seed(&mut self, now: i32) {
        let first = self.points.first().map_or([0.0; 3], |p| p.position);
        for (ramp, value) in self.position.iter_mut().zip(first) {
            *ramp = ClassicRamp {
                last_tick: now,
                target: value,
                current: value,
                duration_ticks: filter_ticks(),
            };
        }
        for ramp in &mut self.angles {
            *ramp = WrappedRamp {
                last_tick: now,
                target: 0.0,
                current: 0.0,
                duration_ticks: filter_ticks(),
                period: ANGLE_WRAP,
            };
        }
    }

    /// Whether the task has ended, which a one-shot does past its second to
    /// last point, and a task on a path of fewer than two points does on its
    /// first tick.
    #[must_use]
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// The last pose a tick produced.
    #[must_use]
    pub fn pose(&self) -> Option<PathPose> {
        self.pose
    }

    /// The tick message at `now`. Answers the pose it sets, or `None` once
    /// the task has ended, when the object keeps [`Self::pose`].
    pub fn tick(&mut self, now: i32) -> Option<PathPose> {
        if self.ended {
            return None;
        }
        let count = self.points.len();
        if count <= 1 {
            self.ended = true;
            return None;
        }
        let mut elapsed = now.wrapping_sub(self.start);
        // The segment: the first whose cumulative duration reaches the elapsed
        // time, or `count` when none does.
        let mut index = 0usize;
        let mut segment_start = 0i32;
        let mut cumulative = 0i32;
        while index < count {
            segment_start = cumulative;
            cumulative = cumulative.wrapping_add(self.segment_ticks(index));
            if elapsed <= cumulative {
                break;
            }
            index += 1;
        }
        if index >= count - 1 {
            match self.mode {
                // Flying on: the last segment again, its fraction past one.
                PathMode::OneShot if self.fly_on_until.is_some_and(|until| elapsed <= until) => {
                    index = count - 2;
                    segment_start = (0..count - 2).fold(0i32, |sum, index| {
                        sum.wrapping_add(self.segment_ticks(index))
                    });
                }
                PathMode::OneShot => {
                    self.ended = true;
                    return None;
                }
                PathMode::Repeat => {
                    index = 0;
                    elapsed = 0;
                    self.start = now;
                    segment_start = 0;
                    self.seed(now);
                }
                PathMode::Loop => {
                    // Only past the whole path; inside the last point's own
                    // duration the segment runs from it back to the first.
                    if index == count {
                        index = 0;
                        elapsed = elapsed.wrapping_sub(self.total);
                        self.start = now.wrapping_sub(elapsed);
                        segment_start = 0;
                    }
                }
            }
        }
        let current = self.points[index];
        let next = if index == count - 1 {
            self.points[0]
        } else {
            self.points[index + 1]
        };
        // `fild`, `fidiv`, then stored as a float.
        let fraction = x87_float(
            f64::from(elapsed.wrapping_sub(segment_start)) / f64::from(self.segment_ticks(index)),
        );
        self.progress = Some((index, fraction));
        for axis in 0..3 {
            self.position[axis].target = x87_float(
                f64::from(next.position[axis] - current.position[axis]) * f64::from(fraction)
                    + f64::from(current.position[axis]),
            );
        }
        let position = [
            self.position[0].update(now),
            self.position[1].update(now),
            self.position[2].update(now),
        ];

        let steep = if self.steep_climbs_clamped {
            SteepClimb::Clamped
        } else if self.steep_climbs_by_atan2 {
            SteepClimb::Atan2
        } else {
            SteepClimb::Asin
        };
        let target = aimed_angles_with(&current, &next, self.rotate, steep);
        // Unwrap: the current value is re-expressed within one period of the
        // new target before the step, `0x1000F34B`–`0x1000F4A0`.
        for (ramp, value) in self.angles.iter_mut().zip(target) {
            let wrapped = x87_float(f64::from(value - ramp.current) % f64::from(ANGLE_WRAP));
            ramp.target = value;
            ramp.current = value - wrapped;
        }
        let angles = [
            self.angles[0].update(now),
            self.angles[1].update(now),
            self.angles[2].update(now),
        ];
        let pose = PathPose { position, angles };
        self.pose = Some(pose);
        Some(pose)
    }
}

/// The angles a tick aims the object at on the segment from `current` to
/// `next`: the current point's own, and with `rotate` the segment's heading
/// added to the second (`0x1000F337`) and its climb's `asin` in degrees taken
/// from the first (`0x1000F3D2`). **The angles are not interpolated**; a
/// segment holds its first point's.
#[must_use]
pub fn aimed_angles(current: &PathPoint, next: &PathPoint, rotate: bool) -> [f32; 3] {
    aimed_angles_under(current, next, rotate, false)
}

/// [`aimed_angles`], and with `steep_by_atan2` **a climb steeper than the
/// divisor pitched by the segment's own angle**, `atan2(dy, hypot(dx, dz))`
/// (G8, [`PathRepairs::Corrected`]). Both builds take `asin(dy / 65536)`,
/// which for `|dy|` over 65,536 is not a number, and leave the object's
/// matrix garbage for the segment; the only `rotate` path that climbs that
/// steeply is spa2's carrier's last, 95,000 up over 546,500, which this
/// pitches 9.9 degrees. Every other segment keeps the original's `asin`.
#[must_use]
pub fn aimed_angles_under(
    current: &PathPoint,
    next: &PathPoint,
    rotate: bool,
    steep_by_atan2: bool,
) -> [f32; 3] {
    let steep = if steep_by_atan2 {
        SteepClimb::Atan2
    } else {
        SteepClimb::Asin
    };
    aimed_angles_with(current, next, rotate, steep)
}

/// **How a `rotate` segment that climbs more than the divisor is pitched.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteepClimb {
    /// The 16-bit build's: `asin(dy / 65536)`, not a number past the
    /// divisor.
    Asin,
    /// G8's correction ([`PathRepairs::Corrected`]): the segment's own
    /// angle, `atan2(dy, hypot(dx, dz))`.
    Atan2,
    /// **The 8-bit build's**, recovered by G9
    /// ([`crate::spa2_repairs::Spa2Repairs::Corrected`]): `asin` with the
    /// climb's sine clamped to one, the steepest climb the arithmetic can
    /// carry, 90 degrees. The 8-bit tick passes `dy << 13` (`0x1000A305`) to
    /// its table `asin`, `0x1002070D`, which answers 90 (`0x5A0000`) for any
    /// argument of `0x20000000` (a sine of one) or more (`0x10020748`) and
    /// negates for a fall. spa2's carrier authors 90 on the point its 95,000
    /// climb starts from (`droper` point 6, `(90, 180, 0)`), which that
    /// cancels: in the 8-bit build it climbs away level, where the 16-bit
    /// build's float `asin` left it not a number and `atan2` stood it 80
    /// degrees on its tail (the owner: "tilting to a very strange angle").
    Clamped,
}

/// [`aimed_angles`] under `steep`'s pitch for a climb steeper than the
/// divisor; every other segment keeps the original's `asin`.
#[must_use]
pub fn aimed_angles_with(
    current: &PathPoint,
    next: &PathPoint,
    rotate: bool,
    steep: SteepClimb,
) -> [f32; 3] {
    let mut target = current.angles;
    if rotate {
        let dx = next.position[0] - current.position[0];
        let dz = next.position[2] - current.position[2];
        target[1] += heading(dx, dz);
        let dy = next.position[1] - current.position[1];
        let climb = dy / CLIMB_DIVISOR;
        let radians = match steep {
            SteepClimb::Atan2 if climb.abs() > 1.0 => {
                f64::from(dy).arctangent2(f64::from(dx).hypotenuse(f64::from(dz)))
            }
            SteepClimb::Clamped if climb.abs() > 1.0 => f64::from(climb.clamp(-1.0, 1.0)).arcsine(),
            _ => f64::from(climb).arcsine(),
        };
        target[0] = x87_float(f64::from(target[0]) - radians * DEGREES_PER_RADIAN);
    }
    target
}

/// **Where a task's first tick aims its object**: the first point, turned as
/// [`aimed_angles`] turns it on the first segment. `None` for a path of fewer
/// than two points, whose task ends before it sets anything.
///
/// The first tick itself leaves the angle filters at zero, because no time
/// has passed; this is where they then ease to, and on a path that does not
/// move it is where the object settles.
#[must_use]
pub fn aimed_pose(points: &[PathPoint], rotate: bool) -> Option<PathPose> {
    let [first, second, ..] = points else {
        return None;
    };
    Some(PathPose {
        position: first.position,
        angles: aimed_angles(first, second, rotate),
    })
}

fn filter_ticks() -> f32 {
    (FILTER_GAIN * FILTER_GAIN_TICKS) as f32
}

/// A rigid transform in row-major order applied to a column vector, the upper
/// three rows of a 4×4 matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rigid {
    pub rows: [[f64; 4]; 3],
}

impl Rigid {
    pub const IDENTITY: Self = Self {
        rows: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ],
    };

    /// A placement's local matrix in this project's scene basis, `B · T · R · B`
    /// with `B` negating z and `R` composed `Ry · Rx · Rz`, the order
    /// `mercs_formats::bwd_scene::PLACEMENT_ROTATION_ORDER` records.
    #[must_use]
    pub fn placement(position: [f64; 3], degrees: [f64; 3]) -> Self {
        let rotation = multiply3(
            multiply3(about_y(degrees[1]), about_x(degrees[0])),
            about_z(degrees[2]),
        );
        let mut rows = [[0.0; 4]; 3];
        for (row, out) in rows.iter_mut().enumerate() {
            for column in 0..3 {
                // Conjugating by a z negation flips the sign of every entry
                // with exactly one z index.
                let sign = if (row == 2) != (column == 2) {
                    -1.0
                } else {
                    1.0
                };
                out[column] = sign * rotation[row][column];
            }
            out[3] = if row == 2 {
                -position[2]
            } else {
                position[row]
            };
        }
        Self { rows }
    }

    /// `self · other`.
    #[must_use]
    pub fn multiply(&self, other: &Self) -> Self {
        let mut rows = [[0.0; 4]; 3];
        for (row, out) in rows.iter_mut().enumerate() {
            for (column, cell) in out.iter_mut().enumerate() {
                let mut sum = if column == 3 { self.rows[row][3] } else { 0.0 };
                for step in 0..3 {
                    sum += self.rows[row][step] * other.rows[step][column];
                }
                *cell = sum;
            }
        }
        Self { rows }
    }

    /// The inverse of a transform whose 3×3 part is orthogonal, which every
    /// rotation, basis change and product of them is.
    #[must_use]
    pub fn orthogonal_inverse(&self) -> Self {
        let mut rows = [[0.0; 4]; 3];
        for (row, out) in rows.iter_mut().enumerate() {
            for (column, cell) in out.iter_mut().take(3).enumerate() {
                *cell = self.rows[column][row];
            }
            out[3] = -(0..3).map(|k| out[k] * self.rows[k][3]).sum::<f64>();
        }
        Self { rows }
    }

    #[must_use]
    pub fn apply(&self, point: [f64; 3]) -> [f64; 3] {
        let row = |r: [f64; 4]| r[0] * point[0] + r[1] * point[1] + r[2] * point[2] + r[3];
        [row(self.rows[0]), row(self.rows[1]), row(self.rows[2])]
    }

    #[must_use]
    pub fn is_finite(&self) -> bool {
        self.rows.iter().flatten().all(|v| v.is_finite())
    }
}

fn sin_cos_degrees(degrees: f64) -> (f64, f64) {
    const QUARTER_TURNS: [(f64, f64); 4] = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)];
    let quarter = degrees.rem_euclid(360.0) / 90.0;
    if quarter.fract() == 0.0
        && let Some(exact) = QUARTER_TURNS.get(quarter as usize)
    {
        return *exact;
    }
    degrees.to_radians().sine_cosine()
}

fn about_x(degrees: f64) -> [[f64; 3]; 3] {
    let (s, c) = sin_cos_degrees(degrees);
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

fn about_y(degrees: f64) -> [[f64; 3]; 3] {
    let (s, c) = sin_cos_degrees(degrees);
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

fn about_z(degrees: f64) -> [[f64; 3]; 3] {
    let (s, c) = sin_cos_degrees(degrees);
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

fn multiply3(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    for (row, cells) in out.iter_mut().enumerate() {
        for (column, cell) in cells.iter_mut().enumerate() {
            *cell = (0..3).map(|k| a[row][k] * b[k][column]).sum();
        }
    }
    out
}

/// **A placement a path task moves, and everything that moves with it.**
///
/// World geometry is baked at load, so what the task changes is carried as a
/// transform from where the placement was baked to where it stands now:
/// [`Self::carried`], `S · L(t) · (S · L₀)⁻¹`, with `S` the space the
/// placement sits in, `L₀` the local matrix it was baked with and `L(t)` the
/// one the task's pose makes. The node's subtree follows its node
/// (`0x1005AF3D`), so the same transform carries every child's faces, every
/// collider built from them and every static contact standing on them — a
/// static contact has no position of its own and is read off its node.
#[derive(Debug, Clone, PartialEq)]
pub struct MovingPlacement {
    pub motion: PathMotion,
    /// `S`.
    pub space: Rigid,
    /// `(S · L₀)⁻¹`.
    pub load_inverse: Rigid,
    /// Where the baked geometry is carried to now; identity until the first
    /// tick, and left at the last finite value when a pose is not a number.
    pub carried: Rigid,
    /// Whether the last tick's pose was not a number. The original's node
    /// matrix is then garbage; a client should not draw it.
    pub unposed: bool,
    pub colliders: Vec<MovingCollider>,
    pub statics: Vec<MovingStatic>,
    /// The static contacts standing on the placement itself. Destroying one
    /// hides the node (`0x1005F301`), and the per-object task walk skips a
    /// hidden object (`0x1005F169`), so the task stops where it was.
    pub hidden_by: Vec<crate::ai::TargetHandle>,
    /// **A cage that lets go once it rises** (G8; `mercs_app::world_repairs`
    /// names spa2's three): under [`PathRepairs::Corrected`] its support is
    /// withdrawn from the first tick its pose climbs above its first point,
    /// so what stands on it falls. See [`Self::holds_up`].
    pub releases_rising: bool,
    /// **A craft that leaves at its own cruise speed** (G9;
    /// `mercs_app::spa2_cages` names spa2's carrier): under
    /// [`crate::spa2_repairs::Spa2Repairs::Corrected`] the segments after
    /// its last hold are flown no faster than its fastest leg before it
    /// ([`PathMotion::cruise_departure`]).
    pub leaves_at_cruise: bool,
    /// The rule G9's corrections run under, set by the runtime each step
    /// before [`Self::step`]; the default, corrected, for a placement built
    /// without a runtime.
    pub spa2_repairs: crate::spa2_repairs::Spa2Repairs,
    /// **The lift its path holds over the terrain** (`RULE` 109,
    /// [`crate::path_clearance`]): worked out once by the runtime
    /// (`MissionRuntime::prepare_path_clearance`), `None` until then and
    /// for a placement built without a runtime.
    pub clearance: Option<std::sync::Arc<crate::path_clearance::Profile>>,
    /// Whether [`Self::clearance`] is applied: the rule in force, set by
    /// the runtime each step before [`Self::step`]. Off by default.
    pub holds_clearance: bool,
    /// **How far above its authored height the placement is carried now**,
    /// world units; zero under
    /// [`crate::path_clearance::PathClearance::Authored`] and wherever no
    /// terrain stands near the path. In [`Self::carried`] already;
    /// [`Self::grounded`] is the transform without it.
    pub lift: f64,
    /// **What `RULE` 114 did to the transform this tick** (a ground
    /// vehicle rested on the relief, [`crate::path_ground`]): its rise and
    /// the ground's normal it was turned to; `None` where the rule is off
    /// or left it as its step made it. In [`Self::carried`] already; a task
    /// the rule rests has no grounded part, so [`Self::grounded`] is not
    /// asked of it.
    pub rest: Option<crate::path_ground::Rest>,
    /// **What `RULE` 121 has made of it** (a craft that lands comes to rest
    /// on the ground, [`crate::path_ground::land`]): asked once on its last
    /// stretch; its descent's settling is in [`Self::carried`] already.
    pub touchdown: crate::path_ground::Touchdown,
    /// **Its drawn corners, as baked** (the placement's and what hangs off
    /// it, less a craft's shadow sheet and a destroyed form; merged on a 10
    /// cm grid): what `RULE` 121 finds its base among. Empty for a
    /// placement built without a world, when its colliders' points stand in.
    pub body: std::sync::Arc<Vec<[f64; 3]>>,
}

/// A collider built from a moving subtree, with the load-time geometry it is
/// rebuilt from.
#[derive(Debug, Clone, PartialEq)]
pub struct MovingCollider {
    /// Index into the runtime's scenery.
    pub scenery: usize,
    /// Every vertex its volume was measured from, as baked.
    pub points: Vec<[f64; 3]>,
    /// For a polygon collider, where its polygons start and the polygons as
    /// baked.
    pub polygons: Option<(usize, Vec<[[f64; 3]; 3]>)>,
    /// **A part that stays at its authored height when its placement is
    /// lifted** (`RULE` 109): the carrier's shadow sheet, which the archive
    /// hangs 30 m under the hull to lie on the floor
    /// (`mercs_app::world_repairs::GROUNDED_SHEETS`). Carried by
    /// [`MovingPlacement::grounded`], not [`MovingPlacement::carried`].
    pub grounded: bool,
}

/// A static contact standing on a moving subtree, with its baked origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovingStatic {
    pub handle: crate::ai::TargetHandle,
    pub origin: [f64; 3],
}

impl MovingPlacement {
    /// Tick the task at `now` and carry the subtree's transform. Answers
    /// whether the transform changed.
    pub fn step(&mut self, now: i32, repairs: PathRepairs) -> bool {
        self.motion.steep_climbs_by_atan2 = repairs.corrected();
        // G9's pitch refines G8's correction, so it needs it: under the
        // rules before version 38 the climb is not a number, as recorded.
        self.motion.steep_climbs_clamped = repairs.corrected() && self.spa2_repairs.corrected();
        self.motion.cruise_departure = self.leaves_at_cruise && self.spa2_repairs.corrected();
        let Some(pose) = self.motion.tick(now) else {
            return false;
        };
        let local = Rigid::placement(pose.position.map(f64::from), pose.angles.map(f64::from));
        let mut carried = self.space.multiply(&local).multiply(&self.load_inverse);
        if !carried.is_finite() {
            self.unposed = true;
            return false;
        }
        // **The lift its path holds over the terrain** (`RULE` 109): the
        // authored transform raised in the world, and nothing else of it
        // changed.
        let lift = if self.holds_clearance {
            self.clearance.as_ref().zip(self.motion.progress()).map_or(
                0.0,
                |(profile, (segment, fraction))| {
                    profile.lift_at(segment, f64::from(fraction), self.motion.behind())
                },
            )
        } else {
            0.0
        };
        carried.rows[1][3] += lift;
        self.lift = lift;
        self.unposed = false;
        self.carried = carried;
        true
    }

    /// **The transform without the lift**: where the authored path alone
    /// carries the baked geometry. A grounded part's
    /// ([`MovingCollider::grounded`]); [`Self::carried`] itself wherever
    /// nothing is lifted.
    #[must_use]
    pub fn grounded(&self) -> Rigid {
        let mut authored = self.carried;
        authored.rows[1][3] -= self.lift;
        authored
    }

    /// **A path point where the placement's node stands in the world**: the
    /// space the placement sits in applied to the point with its z negated,
    /// the translation [`Rigid::placement`] builds, whatever
    /// [`PathRepairs`] is in force (which changes what the fly-on measures,
    /// not where the node is put).
    #[must_use]
    pub fn placed_point(&self, position: [f32; 3]) -> [f64; 3] {
        let [x, y, z] = position.map(f64::from);
        self.space.apply([x, y, -z])
    }

    /// **The footprint `RULE` 109 holds clear**: the furthest any of its
    /// colliders' vertices stands from the node across the ground, as
    /// baked. Zero with no collider.
    #[must_use]
    pub fn footprint(&self) -> f64 {
        let node = self.load_inverse.orthogonal_inverse().apply([0.0; 3]);
        self.colliders
            .iter()
            .filter(|collider| !collider.grounded)
            .flat_map(|collider| &collider.points)
            .map(|point| (point[0] - node[0]).hypotenuse(point[2] - node[2]))
            .fold(0.0, f64::max)
    }

    /// **A pose's position in the world**, the runtime frame: the space the
    /// placement sits in applied to the position with its z negated, the
    /// translation [`Rigid::placement`] builds. Under [`PathRepairs::Before`]
    /// the authored point itself, z as authored, which is the frame fault
    /// this project's fly-on measured in before `RULE` version 38: it put
    /// spa2's JumpShip 202,200 from a player 100,200 away, so the ship flew
    /// off its harpoons.
    #[must_use]
    pub fn world_point(&self, position: [f32; 3], repairs: PathRepairs) -> [f64; 3] {
        let [x, y, z] = position.map(f64::from);
        if repairs.corrected() {
            self.space.apply([x, y, -z])
        } else {
            self.space.apply([x, y, z])
        }
    }

    /// **Whether the placement's supports hold anything up now**: always,
    /// but for a cage that [`Self::releases_rising`] under
    /// [`PathRepairs::Corrected`] once its pose has climbed above its first
    /// point.
    #[must_use]
    pub fn holds_up(&self, repairs: PathRepairs) -> bool {
        if !(self.releases_rising && repairs.corrected()) {
            return true;
        }
        match (self.motion.pose(), self.motion.first_point()) {
            (Some(pose), Some(first)) => pose.position[1] <= first.position[1],
            _ => true,
        }
    }

    /// Whether the object stands farther than `distance` from `point`, both in
    /// the world: `false` before its first pose.
    #[must_use]
    pub fn stopped_beyond(&self, point: [f64; 3], distance: f64, repairs: PathRepairs) -> bool {
        self.motion.pose().is_some_and(|pose| {
            let at = self.world_point(pose.position, repairs);
            let squared: f64 = (0..3).map(|axis| (at[axis] - point[axis]).squared()).sum();
            squared > distance * distance
        })
    }

    /// **Let a one-shot that has just ended in flight fly on**, and step it
    /// again at `now` so it does not pause a tick. `ground` answers the
    /// support under a world point. See [`PathMotion::fly_on`] and
    /// [`flies_on`]. Answers whether the transform changed.
    pub fn fly_on(
        &mut self,
        now: i32,
        ground: impl Fn([f64; 3]) -> f64,
        repairs: PathRepairs,
    ) -> bool {
        let (Some(pose), Some((from, to))) = (self.motion.pose(), self.motion.last_segment())
        else {
            return false;
        };
        let world = |point: [f32; 3]| self.world_point(point, repairs);
        let end = world(pose.position);
        let (a, b) = (world(from.position), world(to.position));
        let last = self.motion.points.len().saturating_sub(2);
        let ticks = f64::from(self.motion.segment_ticks(last).max(1));
        let velocity = [0, 1, 2].map(|axis| (b[axis] - a[axis]) / ticks);
        if !flies_on(end, velocity, ground(end)) || !self.motion.fly_on() {
            return false;
        }
        self.step(now, repairs)
    }
}

/// A collider's volume: its box, the box's midpoint and the greatest distance
/// from there to a vertex.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeasuredVolume {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub centre: [f32; 3],
    pub radius: f32,
}

/// The volume a collider's vertices make, as `mercs_app::world` measures a
/// placed instance at load.
#[must_use]
pub fn measured_volume(points: impl Iterator<Item = [f32; 3]> + Clone) -> Option<MeasuredVolume> {
    let mut all = points.clone();
    let first = all.next()?;
    let mut min = first;
    let mut max = first;
    for point in all {
        for axis in 0..3 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    let centre = [
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    ];
    let mut furthest = 0.0f32;
    for point in points {
        let offset = [
            point[0] - centre[0],
            point[1] - centre[1],
            point[2] - centre[2],
        ];
        furthest =
            furthest.max(offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]);
    }
    Some(MeasuredVolume {
        min,
        max,
        centre,
        radius: furthest.sqrt(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(position: [f32; 3], angles: [f32; 3], duration: i32) -> PathPoint {
        PathPoint {
            position,
            angles,
            duration,
        }
    }

    #[test]
    fn the_heading_is_atan2_of_dx_over_dz_through_the_table() {
        assert_eq!(heading(0.0, 0.0), 45.0);
        assert_eq!(heading(0.0, 5.0), 0.0);
        assert_eq!(heading(0.0, -5.0), 180.0);
        assert_eq!(heading(5.0, 0.0), 90.0);
        assert_eq!(heading(-5.0, 0.0), -90.0);
        assert_eq!(heading(3.0, 3.0), 45.0);
        assert_eq!(heading(-3.0, -3.0), -135.0);
        // Quantized to a 512th of the ratio, so within a tenth of a degree.
        for (dx, dz) in [
            (1.0f32, 3.0f32),
            (3.0, 1.0),
            (-2.0, 7.0),
            (5.0, -1.0),
            (-4.0, -9.0),
        ] {
            let exact = f64::from(dx).atan2(f64::from(dz)).to_degrees() as f32;
            assert!(
                (heading(dx, dz) - exact).abs() < 0.06,
                "{dx},{dz}: {} against {exact}",
                heading(dx, dz)
            );
        }
        // The index rounds: 1/3 · 512 + 0.5 = 171.17, entry 171.
        assert_eq!(
            heading(1.0, 3.0),
            (171.0f64 / 512.0).atan().to_degrees() as f32
        );
    }

    /// `tra2are3`'s parked fighter: the position never moves, the angles ease
    /// from zero onto 135 degrees, and the task ends past the first point.
    #[test]
    fn a_parked_fighter_turns_onto_its_path_and_the_one_shot_ends_past_its_first_point() {
        let path = vec![
            point([41800.0, 0.0, 190700.0], [0.0, 90.0, 0.0], 27300),
            point([41800.0, 0.0, 190700.0], [0.0, 90.0, 0.0], 364),
        ];
        let mut motion = PathMotion::new(path, PathMode::OneShot, true, 100);
        let first = motion.tick(100).expect("a pose");
        assert_eq!(first.position, [41800.0, 0.0, 190700.0]);
        assert_eq!(first.angles, [0.0, 0.0, 0.0], "no time has passed");
        let later = motion.tick(101).expect("a pose");
        // One tick of 135 over 54.3.
        assert!(
            (later.angles[1] - 135.0 / 54.3).abs() < 1e-4,
            "{:?}",
            later.angles
        );
        // A first-order lag with a 54.3-tick time constant: a third of a second
        // to cover most of the turn, and a few seconds to settle.
        for now in 102..2000 {
            motion.tick(now);
        }
        let settled = motion.pose().expect("a pose").angles;
        assert!((settled[1] - 135.0).abs() < 1e-3, "{settled:?}");
        assert!(
            motion.tick(100 + 27300).is_some(),
            "the boundary is inclusive"
        );
        assert_eq!(motion.tick(100 + 27301), None);
        assert!(motion.ended());
        assert_eq!(motion.tick(100 + 27302), None);
        assert_eq!(
            motion.pose().expect("kept").position,
            [41800.0, 0.0, 190700.0]
        );
    }

    /// Only a level or climbing end high above the ground flies on: a
    /// landing, a crash, a docking harpoon and anything on the ground stop.
    #[test]
    fn only_an_end_in_flight_flies_on() {
        let cruising = [100.0, 0.0, 0.0];
        assert!(flies_on([0.0, 45_000.0, 0.0], cruising, 0.0));
        assert!(flies_on([0.0, 5_000.0, 0.0], [0.0, 3.0, 40.0], 3_000.0));
        assert!(!flies_on([0.0, 1_999.0, 0.0], cruising, 0.0), "too low");
        assert!(
            !flies_on([0.0, 3_238.0, 0.0], [0.0, -21.4, 0.0], 0.0),
            "landing"
        );
        assert!(!flies_on([0.0, 45_000.0, 0.0], [0.0; 3], 0.0), "parked");
    }

    /// `lut4are3`'s `aero2` in miniature: past its last point it keeps its last
    /// segment's heading and speed for [`FLY_ON_DISTANCE`], then stops, and it
    /// is asked once.
    #[test]
    fn a_fighter_flies_on_along_its_last_segment_and_then_stops() {
        let path = vec![
            point([0.0, 20_000.0, 0.0], [0.0; 3], 100),
            point([0.0, 20_000.0, -10_000.0], [0.0; 3], 100),
            point([0.0, 20_000.0, -60_000.0], [0.0; 3], 364),
        ];
        let mut motion = PathMotion::new(path, PathMode::OneShot, true, 0);
        let mut now = 0;
        while motion.tick(now).is_some() {
            now += 1;
        }
        let stopped = motion.pose().expect("a pose").position;
        assert!(motion.fly_on());
        assert!(!motion.ended());
        // Well into the flight the filter has caught the extrapolated point:
        // 500 units a tick along -z, level, on the same line.
        for tick in now..now + 1_000 {
            motion.tick(tick);
        }
        let a = motion.tick(now + 1_000).expect("flying").position;
        let b = motion.tick(now + 1_001).expect("flying").position;
        assert!((a[2] - b[2] - 500.0).abs() < 0.5, "{a:?} {b:?}");
        assert_eq!(a[0], 0.0);
        assert!((a[1] - 20_000.0).abs() < 1e-3);
        assert!(a[2] < stopped[2]);
        // It stops once it has gone the distance past its last point.
        let mut tick = now + 1_002;
        while motion.tick(tick).is_some() {
            tick += 1;
        }
        let end = motion.pose().expect("kept").position;
        let past = f64::from(-60_000.0 - end[2]);
        assert!((past - FLY_ON_DISTANCE).abs() < 30_000.0, "{past}");
        assert!(motion.ended());
        assert!(!motion.fly_on(), "asked once");
    }

    #[test]
    fn the_position_eases_behind_the_interpolated_point() {
        let path = vec![
            point([0.0, 0.0, 0.0], [0.0; 3], 100),
            point([1000.0, 0.0, 0.0], [0.0; 3], 100),
            point([1000.0, 0.0, 0.0], [0.0; 3], 100),
        ];
        let mut motion = PathMotion::new(path, PathMode::OneShot, false, 0);
        let mut last = 0.0;
        for now in 0..=100 {
            let pose = motion.tick(now).expect("a pose");
            // The target is `10 · now`; the filter trails it and never passes it.
            assert!(pose.position[0] <= 10.0 * now as f32 + 1e-3);
            assert!(pose.position[0] >= last);
            last = pose.position[0];
        }
        // About 54 ticks' worth behind the target when the segment ends.
        assert!(last > 500.0 && last < 600.0, "{last}");
        assert!(motion.tick(200).is_some(), "the second segment runs to 200");
        assert_eq!(motion.tick(201), None, "a one-shot ends on its last point");
    }

    #[test]
    fn a_loop_runs_its_last_point_back_to_its_first_and_wraps_its_time() {
        let path = vec![
            point([0.0, 0.0, 0.0], [0.0; 3], 10),
            point([100.0, 0.0, 0.0], [0.0; 3], 10),
        ];
        let mut motion = PathMotion::new(path, PathMode::Loop, false, 0);
        // Elapsed 15 is inside the last point's own duration: from 100 back
        // towards 0, halfway.
        motion.tick(0);
        assert_eq!(motion.position[0].target, 0.0);
        motion.tick(15);
        assert_eq!(motion.position[0].target, 50.0);
        // Past the total of 20: time wraps to 1 and the start moves.
        motion.tick(21);
        assert_eq!(motion.position[0].target, 10.0);
        assert_eq!(motion.start, 20);
        assert!(!motion.ended());
    }

    #[test]
    fn a_repeat_restarts_from_the_first_point_with_its_filters_seeded() {
        let path = vec![
            point([0.0, 0.0, 0.0], [0.0; 3], 10),
            point([100.0, 0.0, 0.0], [0.0; 3], 10),
            point([200.0, 0.0, 0.0], [0.0; 3], 10),
        ];
        let mut motion = PathMotion::new(path, PathMode::Repeat, false, 0);
        for now in 0..=20 {
            motion.tick(now);
        }
        assert!(motion.position[0].current > 0.0);
        let pose = motion.tick(21).expect("a repeat does not end");
        assert_eq!(pose.position[0], 0.0);
        assert_eq!(motion.start, 21);
    }

    /// `spa2are3`'s carrier climbs 95,000 units in one segment, and
    /// `asin(95000 / 65536)` is not a number. The x87's NaN is negative, so the
    /// filter snaps onto it, and snaps off it again on the next finite target.
    #[test]
    fn a_climb_steeper_than_the_divisor_poisons_the_pitch_for_its_segment_only() {
        let path = vec![
            point([0.0, 0.0, 0.0], [0.0; 3], 10),
            point([0.0, 95000.0, 1000.0], [0.0; 3], 10),
            point([0.0, 95000.0, 2000.0], [0.0; 3], 10),
            point([0.0, 95000.0, 3000.0], [0.0; 3], 10),
        ];
        let mut motion = PathMotion::new(path, PathMode::OneShot, true, 0);
        let pose = motion.tick(1).expect("a pose");
        assert!(pose.angles[0].is_nan());
        assert!(pose.angles[1].is_finite());
        let pose = motion.tick(12).expect("a pose");
        assert_eq!(pose.angles[0], 0.0);
    }

    /// **G8's correction**: the same climb pitched by its own angle, and
    /// every climb within the divisor still by the original's `asin`.
    #[test]
    fn under_the_correction_a_steep_climb_is_pitched_by_atan2() {
        // spa2's carrier's last climb, 95,000 up over 546,500.
        let from = point([-53500.0, 205000.0, -1200.0], [90.0, 180.0, 0.0], 1820);
        let to = point([-600000.0, 300000.0, 0.0], [0.0; 3], 182);
        assert!(aimed_angles(&from, &to, true)[0].is_nan(), "both builds");
        let pitch = 90.0 - aimed_angles_under(&from, &to, true, true)[0];
        assert!((pitch - 9.86).abs() < 0.01, "{pitch}");
        let gentle = point([0.0, 30000.0, 1000.0], [0.0; 3], 10);
        let origin = point([0.0; 3], [0.0; 3], 10);
        assert_eq!(
            aimed_angles_under(&origin, &gentle, true, true),
            aimed_angles(&origin, &gentle, true)
        );
        // Through a task: posed for the whole segment.
        let path = vec![
            point([0.0, 0.0, 0.0], [0.0; 3], 10),
            point([0.0, 95000.0, 1000.0], [0.0; 3], 10),
            point([0.0, 95000.0, 2000.0], [0.0; 3], 10),
        ];
        let mut motion = PathMotion::new(path, PathMode::OneShot, true, 0);
        motion.steep_climbs_by_atan2 = true;
        for tick in 1..=10 {
            assert!(motion.tick(tick).expect("a pose").angles[0].is_finite());
        }
    }

    /// spa2's carrier's path, `droper`, as the loader converts it.
    fn droper() -> Vec<PathPoint> {
        vec![
            point([40000.0, 205000.0, 80000.0], [0.0, 180.0, 0.0], 2730),
            point([-37900.0, 205000.0, 82200.0], [0.0; 3], 546),
            point([-37900.0, 205000.0, 82200.0], [0.0, 180.0, 0.0], 1456),
            point([-72900.0, 205000.0, 53200.0], [0.0; 3], 546),
            point([-72900.0, 205000.0, 53200.0], [0.0, 180.0, 0.0], 1456),
            point([-53500.0, 205000.0, -1200.0], [0.0; 3], 1092),
            point([-53500.0, 205000.0, -1200.0], [90.0, 180.0, 0.0], 1820),
            point([-600000.0, 300000.0, 0.0], [0.0; 3], 182),
            point([-1000000.0, 300000.0, 0.0], [0.0; 3], 182),
        ]
    }

    /// **G9's pitch**: the climb's sine clamped to one is 90 degrees, which
    /// the 90 authored on the carrier's point 6 cancels, so it climbs away
    /// level; `atan2` stood it 80 degrees on its tail. Every climb within
    /// the divisor keeps the original's `asin`.
    #[test]
    fn a_clamped_climb_levels_the_carrier() {
        let points = droper();
        let (from, to) = (&points[6], &points[7]);
        assert_eq!(
            aimed_angles_with(from, to, true, SteepClimb::Clamped)[0],
            0.0
        );
        let atan2 = aimed_angles_with(from, to, true, SteepClimb::Atan2)[0];
        assert!((atan2 - 80.14).abs() < 0.01, "{atan2}");
        assert!(aimed_angles_with(from, to, true, SteepClimb::Asin)[0].is_nan());
        let gentle = point([0.0, 30000.0, 1000.0], [0.0; 3], 10);
        let origin = point([0.0; 3], [0.0; 3], 10);
        assert_eq!(
            aimed_angles_with(&origin, &gentle, true, SteepClimb::Clamped),
            aimed_angles(&origin, &gentle, true)
        );
    }

    /// **G9's departure**: droper's departure is its segments 6 and 7, after
    /// its last hold, at its fastest leg's 39.7 units a tick; under the
    /// correction it never moves faster than that after the hold, and
    /// without it it leaves at 305 and then 2,198, as authored.
    #[test]
    fn the_carrier_leaves_at_its_cruise_speed() {
        let (first, cruise) = departure_plan(&droper()).expect("a departure");
        assert_eq!(first, 6);
        assert!((cruise - 39.67).abs() < 0.01, "{cruise}");
        assert_eq!(
            departure_plan(&droper()[..7]),
            None,
            "nothing after its hold"
        );
        let fastest = |paced: bool| {
            let mut motion = PathMotion::new(droper(), PathMode::OneShot, true, 0);
            motion.cruise_departure = paced;
            motion.steep_climbs_clamped = true;
            let mut last: Option<[f32; 3]> = None;
            let mut fastest = 0.0f64;
            let mut tick = 0;
            while let Some(pose) = motion.tick(tick) {
                if tick > 7_826
                    && let Some(before) = last
                {
                    let step = segment_length(
                        &point(before, [0.0; 3], 0),
                        &point(pose.position, [0.0; 3], 0),
                    );
                    fastest = fastest.max(step);
                }
                last = Some(pose.position);
                tick += 1;
            }
            (fastest, tick)
        };
        let (paced, ended) = fastest(true);
        // 39.67, within the grain of an `f32` a million units out (0.0625).
        assert!(paced < 39.8, "{paced}");
        // 13,984 and 10,084 ticks for the climb and the last leg.
        assert!((31_000..32_000).contains(&ended), "{ended}");
        let (authored, ended) = fastest(false);
        assert!(authored > 2_000.0, "{authored}");
        assert!((9_800..9_900).contains(&ended), "{ended}");
        // Every segment before the departure keeps its own time.
        let mut motion = PathMotion::new(droper(), PathMode::OneShot, true, 0);
        motion.cruise_departure = true;
        for index in 0..6 {
            assert_eq!(motion.segment_ticks(index), droper()[index].duration);
        }
        assert_eq!(motion.segment_ticks(6), 13_984);
        assert_eq!(motion.segment_ticks(7), 10_084);
    }

    fn moving(points: Vec<PathPoint>, releases_rising: bool) -> MovingPlacement {
        MovingPlacement {
            motion: PathMotion::new(points, PathMode::OneShot, false, 0),
            space: Rigid::IDENTITY,
            load_inverse: Rigid::IDENTITY,
            carried: Rigid::IDENTITY,
            unposed: false,
            colliders: Vec::new(),
            statics: Vec::new(),
            hidden_by: Vec::new(),
            releases_rising,
            leaves_at_cruise: false,
            spa2_repairs: crate::spa2_repairs::Spa2Repairs::Corrected,
            clearance: None,
            holds_clearance: false,
            lift: 0.0,
            rest: None,
            touchdown: crate::path_ground::Touchdown::Unasked,
            body: std::sync::Arc::default(),
        }
    }

    /// **`RULE` 109 in the task's step**: a placement whose path crosses a
    /// ridge is carried over it by its profile's lift while the rule holds,
    /// its authored transform kept beside it; with the rule off, or no
    /// profile, it is carried as authored.
    #[test]
    fn a_held_clearance_raises_the_carried_placement() {
        use crate::path_clearance::{Profile, Tuning};
        let points = vec![
            point([0.0, 3_000.0, 0.0], [0.0; 3], 10_000),
            point([200_000.0, 3_000.0, 0.0], [0.0; 3], 0),
        ];
        let mut task = moving(points, false);
        let world: Vec<[f64; 3]> = task
            .motion
            .points()
            .iter()
            .map(|p| task.placed_point(p.position))
            .collect();
        let ridge = |x: f64, _: f64| (100_000.0..=110_000.0).contains(&x).then_some(12_000.0);
        let profile = std::sync::Arc::new(Profile::build(
            &world,
            PathMode::OneShot,
            0.0,
            &ridge,
            Tuning::RULE,
        ));
        task.clearance = Some(std::sync::Arc::clone(&profile));
        // Off: as authored, whatever the profile says.
        for now in 1..=5_259 {
            task.step(now, PathRepairs::Corrected);
        }
        assert_eq!(task.lift, 0.0);
        assert!((task.carried.apply([0.0; 3])[1] - 3_000.0).abs() < 1.0);
        // On: over the ridge, 120 m of rock and 20 m of margin under it,
        // read where the eased placement is, a little behind its path's
        // point.
        task.holds_clearance = true;
        task.step(5_260, PathRepairs::Corrected);
        let behind = task.motion.behind();
        assert!(behind > 0.0 && behind < 5_000.0, "{behind}");
        assert_eq!(task.lift, profile.lift_at(0, 0.526, behind));
        assert!((task.lift - 11_000.0).abs() < 1e-6, "{}", task.lift);
        let lifted = task.carried.apply([0.0; 3]);
        let authored = task.grounded().apply([0.0; 3]);
        assert!((lifted[1] - authored[1] - 11_000.0).abs() < 1e-6);
        assert!((authored[1] - 3_000.0).abs() < 1.0);
        assert_eq!(lifted[0], authored[0]);
    }

    /// **G8's fix to the fly-on**: spa2's JumpShip, stopped at authored
    /// (-7800, 215000, 150000), stands 100,200 from a player at runtime
    /// (-25025, 209140, -51431), as in the owner's flight 1792335497 at tick
    /// 10860; measured in the authored frame it stood 202,200 off, beyond
    /// spa2's `VIEW` far of 200,000, and flew on.
    #[test]
    fn the_fly_on_measures_the_ship_where_it_stands() {
        let mut ship = moving(
            vec![
                point([100000.0, 215000.0, 150000.0], [0.0; 3], 1820),
                point([50000.0, 215000.0, 150000.0], [0.0; 3], 1820),
                point([-7800.0, 215000.0, 150000.0], [0.0; 3], 0),
            ],
            false,
        );
        let mut tick = 0;
        while ship.step(tick, PathRepairs::Corrected) || !ship.motion.ended() {
            tick += 1;
        }
        let player = [-25025.0, 209140.0, -51431.0];
        let distance = |repairs| {
            let at = ship.world_point(ship.motion.pose().expect("posed").position, repairs);
            (0..3)
                .map(|a| (at[a] - player[a]).powi(2))
                .sum::<f64>()
                .sqrt()
        };
        // Within the filter's lag behind the last point (about 1,700 along x).
        assert!((distance(PathRepairs::Corrected) - 100_200.0).abs() < 1_000.0);
        assert!((distance(PathRepairs::Before) - 202_200.0).abs() < 1_000.0);
        assert!(!ship.stopped_beyond(player, 200_000.0, PathRepairs::Corrected));
        assert!(ship.stopped_beyond(player, 200_000.0, PathRepairs::Before));
    }

    /// **G8's drop**: a cage that releases holds up what stands on it until
    /// its pose climbs above its first point, and not after; one that does
    /// not release, or the rule before, holds up throughout.
    #[test]
    fn a_releasing_cage_lets_go_as_it_rises() {
        let path = || {
            vec![
                point([-37900.0, 205000.0, 82200.0], [0.0; 3], 100),
                point([-37900.0, 205000.0, 82200.0], [0.0; 3], 50),
                point([-37900.0, 600000.0, 82200.0], [0.0; 3], 0),
            ]
        };
        let mut cage = moving(path(), true);
        let mut plain = moving(path(), false);
        let mut first_release = None;
        for tick in 0..=150 {
            cage.step(tick, PathRepairs::Corrected);
            plain.step(tick, PathRepairs::Corrected);
            assert!(plain.holds_up(PathRepairs::Corrected));
            assert!(cage.holds_up(PathRepairs::Before));
            if first_release.is_none() && !cage.holds_up(PathRepairs::Corrected) {
                first_release = Some(tick);
            }
        }
        assert_eq!(first_release, Some(101), "the first tick of the rise");
    }

    #[test]
    fn the_wrapped_ramp_takes_the_short_way_round() {
        let mut ramp = WrappedRamp {
            last_tick: 0,
            target: 350.0,
            current: 10.0,
            duration_ticks: 10.0,
            period: 360.0,
        };
        // -20 degrees the short way, a tenth of it a tick.
        assert_eq!(ramp.update(1), 8.0);
        assert_eq!(ramp.update(2), 6.2);
    }

    #[test]
    fn the_placement_matrix_negates_z_and_inverts() {
        let local = Rigid::placement([10.0, 20.0, 30.0], [0.0, 90.0, 0.0]);
        let origin = local.apply([0.0, 0.0, 0.0]);
        assert_eq!(origin, [10.0, 20.0, -30.0]);
        // Authored +x turned 90 about y goes to authored -z, which is scene +z.
        let x = local.apply([1.0, 0.0, 0.0]);
        assert_eq!(x, [10.0, 20.0, -29.0]);
        let back = local.orthogonal_inverse().multiply(&local);
        for (row, expected) in back.rows.iter().zip(Rigid::IDENTITY.rows) {
            for (a, b) in row.iter().zip(expected) {
                assert!((a - b).abs() < 1e-12);
            }
        }
    }
}
