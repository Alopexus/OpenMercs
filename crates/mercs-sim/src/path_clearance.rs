//! **A flying scripted path holds a margin over the terrain it was authored
//! through** (`RULE` version 109, ADR 0220; the owner's checklist 30: on
//! `dou1scn1` "the dropship flies directly through the mountains, that may
//! be it's path in the original game, but we'll need to fix it for the
//! enhanced version and possibly classic as well, as it reads like a bug",
//! and his answers: "General rule", "Classic too").
//!
//! A type 5 path task writes its path's point to its node with no ground
//! query (`docs/formats/bwd-path-tasks.md`; [`crate::path_motion`]), so a
//! path authored through a terrain sheet is flown through it. The archive
//! has three: `dou1scn1`'s dropship, a straight line 30 m up through two
//! mountains, half a minute under the surface; `dom1scn1`'s, up to 49 m
//! under a sheet; `lut4scn1`'s first fighter, into a hill at the end of its
//! path and on through it.
//!
//! # The rule
//!
//! Under [`PathClearance::Held`] each such path is given a **lift**: how far
//! above its authored height the placement is carried, a function of where
//! it is along its path, worked out once ([`Profile`]) and added to the
//! task's transform every tick ([`crate::path_motion::MovingPlacement`]).
//! The authored motion is untouched: its timing, its heading, its easing and
//! its end are the original's, and where no terrain stands near the path the
//! lift is exactly zero.
//!
//! **Which paths**: one that flies ([`Flight`]) and whose own line, the line
//! its node is moved along, passes more than [`CONTACT`] under a terrain
//! sheet somewhere. A path that only passes close to the terrain is flown
//! as authored, to the centimetre: `lut4scn1`'s third fighter clears a hill
//! by five metres and still does, `wol1scn1`'s helicopter by six, and
//! `spa2scn1`'s carrier keeps its place among its cages, 13 m under the lip
//! of the JumpShip's deck beside it.
//!
//! **What is held clear**: the task's node (the point the path moves, a
//! craft's underside) over the highest terrain sheet under its footprint,
//! the footprint being its colliders' reach about the node. Terrain is the
//! static kind-5 polygons of [`crate::support::SupportSurface`]: not a box's
//! top (a building), not a surface a path task moves, not the Enhanced
//! relief (which keeps a level corridor under every path's route,
//! `mercs_app::relief_masks`), and not the floor plane, which no path was
//! authored through by mistake.
//!
//! **By how much**: each point of the path keeps the clearance its author
//! gave it, up to the margin. A point authored 30 m over open ground holds
//! the whole margin; a point authored standing on a sheet holds what it has
//! there, so a craft stands where it was put; between two points the margin
//! runs evenly from one's to the other's. A point authored more than
//! [`CONTACT`] *under* the surface was not placed there on purpose and holds
//! the whole margin.
//!
//! **Smoothed**: the lift a station needs is spread [`Tuning::ease`] each
//! way, held to a slope of [`Tuning::climb`], and averaged over the same
//! reach, so the craft begins to rise well before the slope, crosses level
//! and comes down as gently; and the result is never under what was needed
//! ([`Profile::build`] says why).
//!
//! # What does not fly
//!
//! - a path that never leaves the ground ([`FLYING_HEIGHT`]): `med1scn1`'s
//!   trucks drive under a mountain through its tunnel, and stay there;
//! - a path authored under the floor: `lut2scn1`'s wreck sinks out of sight;
//! - a path that begins under cover: `sol1scn1`'s lasers sweep 10 m under a
//!   sheet, and stay there;
//! - a placement with no collider: a beam, a smoke card, an explosion.
//!
//! # What it does not do
//!
//! The craft is not pitched as it climbs. A net game's client is sent the
//! server's transform, lifted, and needs nothing more
//! (`MissionRuntime::present_path_task`).

use crate::path_motion::{FLY_ON_DISTANCE, PathMode};
use mercs_maths::Maths;

/// Whether a flying path task is lifted over the terrain it was authored
/// through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PathClearance {
    /// Both builds': the path's own point, through whatever stands there.
    /// Every recording made before `RULE` version 109, the soak and the
    /// harnesses.
    #[default]
    Authored,
    /// The owner's correction, both columns: a path that flies through a
    /// terrain sheet is lifted over it by a margin.
    Held,
}

impl PathClearance {
    #[must_use]
    pub const fn held(self) -> bool {
        matches!(self, Self::Held)
    }
}

/// How high a path must reach over the floor plane to be one that flies, in
/// world units: ten metres. Everything that drives is authored at zero.
pub const FLYING_HEIGHT: f64 = 1_000.0;

/// How far under a surface a path's line may be authored and still be
/// meant to be there, in world units: five metres. The archive's craft that
/// stand on a sheet are within 0.3 m of it, and `lut2scn1`'s shot-down hull
/// and wing come to rest 2.2 and 2.8 m inside their hill; its paths through
/// a mountain are 37 m and more inside.
pub const CONTACT: f64 = 500.0;

/// The spacing of a profile's stations along the path and of the samples
/// across it, in world units: five metres.
pub const STATION: f64 = 500.0;

/// The widest footprint held clear, as a radius in world units: 80 m. A
/// task whose subtree reaches further (a JumpShip, a carrier with its
/// cages) is held clear over this much about its node.
pub const FOOTPRINT_MAX: f64 = 8_000.0;

/// The most stations a profile is given; a longer path is stepped wider.
const STATIONS_MAX: usize = 40_000;

/// The rule's three numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    /// The clearance held over the terrain, world units.
    pub margin: f64,
    /// The steepest the lift rises or falls along the path, as a slope.
    pub climb: f64,
    /// How far each way the lift is spread and averaged, world units.
    pub ease: f64,
}

impl Tuning {
    /// 20 m of clearance, a slope of one in four, eased over 100 m.
    pub const RULE: Self = Self {
        margin: 2_000.0,
        climb: 0.25,
        ease: 10_000.0,
    };
}

impl Default for Tuning {
    fn default() -> Self {
        Self::RULE
    }
}

/// What the rule made of one path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flight {
    /// It flies through the terrain as authored, and is lifted over it.
    Lifted,
    /// It flies, and its line never passes under the terrain: as authored.
    Clear,
    /// Fewer than two points, or none apart: it goes nowhere.
    Still,
    /// It never rises [`FLYING_HEIGHT`] over the floor plane.
    OnTheGround,
    /// A point of it is authored under the floor plane.
    UnderTheFloor,
    /// Its first point is authored under a surface.
    UnderCover,
    /// Its placement has no collider: a beam or a card, not a craft.
    Bodiless,
}

impl Flight {
    /// Whether the path is one that flies, lifted or not.
    #[must_use]
    pub const fn flies(self) -> bool {
        matches!(self, Self::Lifted | Self::Clear)
    }
}

/// **One path's lift along its length**, worked out once from the path's
/// points in the world and the terrain under them.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub flight: Flight,
    /// The footprint held clear, a radius about the node.
    pub radius: f64,
    /// The path's length before each of its segments, and each segment's
    /// own: the authored segments, a loop's closing one, and a one-shot's
    /// fly-on ([`crate::path_motion::PathMotion::fly_on`]).
    starts: Vec<f64>,
    lengths: Vec<f64>,
    /// The spacing of [`Self::lift`]'s stations along the path.
    step: f64,
    /// The lift at each station, world units; empty for a path that is not
    /// lifted anywhere.
    lift: Vec<f64>,
    /// The margin each authored point holds; empty unless lifted.
    pub margins: Vec<f64>,
    /// The greatest lift, and where along the path's length it is.
    pub greatest: f64,
    pub greatest_at: f64,
    /// How much of the path's length is lifted at all.
    pub lifted: f64,
    /// **How far the terrain stands over the path's own line at worst**,
    /// with no lift: what decides whether the path is lifted, and what the
    /// rule mends. Negative where the line is clear by that much; negative
    /// infinity over no terrain at all.
    pub deepest: f64,
    /// How many terrain queries the profile took.
    pub samples: usize,
}

impl Profile {
    fn unlifted(flight: Flight, radius: f64) -> Self {
        Self {
            flight,
            radius,
            starts: Vec::new(),
            lengths: Vec::new(),
            step: 0.0,
            lift: Vec::new(),
            margins: Vec::new(),
            greatest: 0.0,
            greatest_at: 0.0,
            lifted: 0.0,
            deepest: f64::NEG_INFINITY,
            samples: 0,
        }
    }

    /// The profile of a placement with no collider: never lifted.
    #[must_use]
    pub fn bodiless() -> Self {
        Self::unlifted(Flight::Bodiless, 0.0)
    }

    /// The path's whole length, its fly-on included; zero for a path that
    /// is not lifted.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.starts
            .last()
            .zip(self.lengths.last())
            .map_or(0.0, |(start, length)| start + length)
    }

    /// **Build a path's profile.** `points` are the path's points in the
    /// world, in order; `radius` its footprint about the node; `top` answers
    /// the highest terrain surface over a point of the plane, or `None`
    /// where there is none.
    ///
    /// Along the path's length, a station every [`STATION`]:
    ///
    /// 0. the terrain over the line itself: a path whose line is nowhere
    ///    more than [`CONTACT`] under it is [`Flight::Clear`], and nothing
    ///    more is asked;
    /// 1. the highest terrain across the footprint's width at the station,
    ///    and over the whole footprint at each of the path's points;
    /// 2. that, the footprint's radius each way along the path: the terrain
    ///    under the footprint wherever the node is;
    /// 3. the lift the station **needs**: where that terrain stands more
    ///    than [`CONTACT`] over the node, the terrain and the margin there,
    ///    less the authored height; nothing elsewhere;
    /// 4. the need spread [`Tuning::ease`] each way, then held to
    ///    [`Tuning::climb`] in both directions, then averaged over
    ///    [`Tuning::ease`] each way.
    ///
    /// **The result is never under the need.** After the spread, every
    /// station within the ease of a station holds at least that station's
    /// need; the slope limit only raises; so an average over the ease each
    /// way is an average of values none of which is under it.
    #[must_use]
    pub fn build(
        points: &[[f64; 3]],
        mode: PathMode,
        radius: f64,
        top: &dyn Fn(f64, f64) -> Option<f64>,
        tuning: Tuning,
    ) -> Self {
        let radius = if radius.is_finite() {
            radius.clamp(0.0, FOOTPRINT_MAX)
        } else {
            0.0
        };
        if points.len() < 2 || points.iter().flatten().any(|v| !v.is_finite()) {
            return Self::unlifted(Flight::Still, radius);
        }
        let highest = points
            .iter()
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max);
        let lowest = points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        if highest < FLYING_HEIGHT {
            return Self::unlifted(Flight::OnTheGround, radius);
        }
        if lowest < -CONTACT {
            return Self::unlifted(Flight::UnderTheFloor, radius);
        }
        let samples = std::cell::Cell::new(0usize);
        let top = |x: f64, z: f64| {
            samples.set(samples.get() + 1);
            top(x, z).filter(|height| height.is_finite())
        };
        // How far the terrain stands over a point's own node.
        let over = |p: &[f64; 3]| top(p[0], p[2]).map_or(f64::NEG_INFINITY, |t| t - p[1]);
        let depths: Vec<f64> = points.iter().map(over).collect();
        if depths[0] > CONTACT {
            return Self::unlifted(Flight::UnderCover, radius);
        }

        // The line flown: the points, a loop's way back to its first, and
        // a one-shot's fly-on along its last segment.
        let authored = points.len();
        let mut line = points.to_vec();
        match mode {
            PathMode::Loop => line.push(points[0]),
            PathMode::OneShot => {
                if let Some(end) = flown_on(points) {
                    line.push(end);
                }
            }
            PathMode::Repeat => {}
        }
        let lengths: Vec<f64> = line.windows(2).map(|w| distance(&w[0], &w[1])).collect();
        let mut starts = Vec::with_capacity(lengths.len());
        let mut total = 0.0;
        for length in &lengths {
            starts.push(total);
            total += length;
        }
        if total <= 0.0 {
            return Self::unlifted(Flight::Still, radius);
        }
        let intervals = ((total / STATION).ceil() as usize).clamp(1, STATIONS_MAX);
        let step = total / intervals as f64;
        let count = intervals + 1;
        let circular = mode == PathMode::Loop;

        // Where each station is: its segment, how far along it, its place.
        let mut places = Vec::with_capacity(count);
        let mut segment = 0usize;
        for station in 0..count {
            let s = (station as f64 * step).min(total);
            while segment + 1 < lengths.len()
                && (lengths[segment] <= 0.0 || s > starts[segment] + lengths[segment])
            {
                segment += 1;
            }
            let fraction = if lengths[segment] > 0.0 {
                ((s - starts[segment]) / lengths[segment]).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (a, b) = (line[segment], line[segment + 1]);
            let at = [
                a[0] + (b[0] - a[0]) * fraction,
                a[1] + (b[1] - a[1]) * fraction,
                a[2] + (b[2] - a[2]) * fraction,
            ];
            places.push((segment, fraction, at));
        }

        // 0. The terrain over the line itself.
        let deepest = places
            .iter()
            .map(|(_, _, at)| over(at))
            .chain(depths.iter().copied())
            .fold(f64::NEG_INFINITY, f64::max);
        if deepest <= CONTACT {
            return Self {
                deepest,
                samples: samples.get(),
                ..Self::unlifted(Flight::Clear, radius)
            };
        }

        // The samples across the footprint: a line of them, and a disc.
        let across = (2.0 * radius / STATION).ceil() as usize;
        let offset = |i: usize| {
            if across == 0 {
                0.0
            } else {
                -radius + 2.0 * radius * i as f64 / across as f64
            }
        };
        let line_top = |at: &[f64; 3], normal: [f64; 2]| {
            (0..=across)
                .filter_map(|i| top(at[0] + normal[0] * offset(i), at[2] + normal[1] * offset(i)))
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let disc_top = |at: &[f64; 3]| {
            let mut best = f64::NEG_INFINITY;
            for i in 0..=across {
                for j in 0..=across {
                    let (dx, dz) = (offset(i), offset(j));
                    if dx * dx + dz * dz > radius * radius * 1.000_001 {
                        continue;
                    }
                    if let Some(height) = top(at[0] + dx, at[2] + dz) {
                        best = best.max(height);
                    }
                }
            }
            best
        };

        // 1. The terrain across the footprint at each station.
        let mut upright: Vec<Option<f64>> = vec![None; lengths.len()];
        let mut tops: Vec<f64> = places
            .iter()
            .map(|(segment, _, at)| {
                let (a, b) = (line[*segment], line[*segment + 1]);
                let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
                let flat = dx.hypotenuse(dz);
                if flat > 1.0 {
                    line_top(at, [-dz / flat, dx / flat])
                } else {
                    // Straight up or down: one footprint for the segment.
                    *upright[*segment].get_or_insert_with(|| disc_top(at))
                }
            })
            .collect();
        let station_of = |vertex: usize| {
            let s = if vertex < starts.len() {
                starts[vertex]
            } else {
                total
            };
            ((s / step).round() as usize).min(count - 1)
        };
        // The whole footprint at each point of the path: a turn's outside.
        for (vertex, point) in line.iter().enumerate().take(authored) {
            let station = station_of(vertex);
            tops[station] = tops[station].max(disc_top(point));
        }

        // 2. The terrain under the footprint wherever the node is.
        let reach = (radius / step).ceil() as usize;
        let under = spread(&tops, reach, circular);

        // The margin each point holds: its own clearance, up to the rule's;
        // the rule's for a point authored inside the terrain.
        let margins: Vec<f64> = (0..authored)
            .map(|vertex| {
                if depths[vertex] > CONTACT {
                    return tuning.margin;
                }
                let station = station_of(vertex);
                let ground = under[station].max(crate::support::GROUND_PLANE.into());
                tuning.margin.min(places[station].2[1] - ground)
            })
            .collect();
        let margin_of = |vertex: usize| match mode {
            // A loop's closing segment ends on its first point; a fly-on
            // keeps its last point's.
            PathMode::Loop => margins[vertex % authored],
            _ => margins[vertex.min(authored - 1)],
        };

        // 3. The lift each station needs: none where the terrain under the
        // footprint is no more than a contact over the node, which is how
        // the path was authored and is left.
        let need: Vec<f64> = places
            .iter()
            .zip(&under)
            .map(|((segment, fraction, at), under)| {
                if under - at[1] <= CONTACT {
                    return 0.0;
                }
                let margin = margin_of(*segment)
                    + (margin_of(*segment + 1) - margin_of(*segment)) * fraction;
                (under + margin - at[1]).max(0.0)
            })
            .collect();

        // 4. Spread, held to the slope, averaged.
        let ease = (tuning.ease.max(0.0) / step).ceil() as usize;
        let mut lift = spread(&need, ease, circular);
        let fall = tuning.climb.max(0.0) * step;
        for _ in 0..if circular { 2 } else { 1 } {
            for station in 1..count {
                lift[station] = lift[station].max(lift[station - 1] - fall);
            }
            if circular {
                lift[0] = lift[0].max(lift[count - 1] - fall);
            }
            for station in (0..count - 1).rev() {
                lift[station] = lift[station].max(lift[station + 1] - fall);
            }
            if circular {
                lift[count - 1] = lift[count - 1].max(lift[0] - fall);
            }
        }
        let lift = averaged(&lift, ease, circular);
        let mut profile = Self {
            flight: Flight::Lifted,
            radius,
            starts,
            lengths,
            step,
            lift: Vec::new(),
            margins,
            greatest: 0.0,
            greatest_at: 0.0,
            lifted: 0.0,
            deepest,
            samples: samples.get(),
        };
        for (station, value) in lift.iter().enumerate() {
            if *value > profile.greatest {
                profile.greatest = *value;
                profile.greatest_at = station as f64 * step;
            }
            if *value > 0.0 {
                profile.lifted += step;
            }
        }
        profile.lift = lift;
        profile
    }

    /// **The lift where the task is**: `segment` and `fraction` are the
    /// path's own ([`crate::path_motion::PathMotion::progress`]), the
    /// fraction past one on a last segment being flown on, and `behind` how
    /// far the eased placement trails the point the path has reached (a
    /// fighter at 400 m/s trails by more than the ease).
    #[must_use]
    pub fn lift_at(&self, segment: usize, fraction: f64, behind: f64) -> f64 {
        if self.lift.is_empty() || !fraction.is_finite() {
            return 0.0;
        }
        let (Some(start), Some(length)) = (self.starts.get(segment), self.lengths.get(segment))
        else {
            return 0.0;
        };
        let behind = if behind.is_finite() {
            behind.max(0.0)
        } else {
            0.0
        };
        self.lift_along(start + fraction * length - behind)
    }

    /// The lift a length along the path, the fly-on included.
    #[must_use]
    pub fn lift_along(&self, along: f64) -> f64 {
        if self.lift.is_empty() || !along.is_finite() {
            return 0.0;
        }
        let last = self.lift.len() - 1;
        let place = (along / self.step).clamp(0.0, last as f64);
        let station = (place.floor() as usize).min(last);
        let next = (station + 1).min(last);
        let part = place - station as f64;
        self.lift[station] + (self.lift[next] - self.lift[station]) * part
    }
}

/// Where a one-shot would fly on to, if it does: its last segment carried
/// [`FLY_ON_DISTANCE`] further, when that segment moves and does not
/// descend ([`crate::path_motion::flies_on`]'s test of the segment; whether
/// it ends high enough and far enough is the runtime's to say, and a
/// profile that reaches further than the task flies costs nothing).
fn flown_on(points: &[[f64; 3]]) -> Option<[f64; 3]> {
    let [.., a, b] = points else {
        return None;
    };
    let length = distance(a, b);
    if length <= 0.0 || b[1] < a[1] {
        return None;
    }
    let scale = FLY_ON_DISTANCE / length;
    Some([
        b[0] + (b[0] - a[0]) * scale,
        b[1] + (b[1] - a[1]) * scale,
        b[2] + (b[2] - a[2]) * scale,
    ])
}

fn distance(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    (0..3)
        .map(|axis| (b[axis] - a[axis]).squared())
        .sum::<f64>()
        .sqrt()
}

/// One station's neighbour `offset` stations on, round a loop or held at
/// the ends.
fn neighbour(station: usize, offset: isize, count: usize, circular: bool) -> usize {
    let at = station as isize + offset;
    if circular {
        // A loop's last station is its first again.
        at.rem_euclid(count as isize - 1) as usize
    } else {
        at.clamp(0, count as isize - 1) as usize
    }
}

/// Each station's greatest value within `reach` stations of it.
fn spread(values: &[f64], reach: usize, circular: bool) -> Vec<f64> {
    let count = values.len();
    if reach == 0 || count < 2 {
        return values.to_vec();
    }
    let reach = reach.min(count) as isize;
    (0..count)
        .map(|station| {
            (-reach..=reach)
                .map(|offset| values[neighbour(station, offset, count, circular)])
                .fold(f64::NEG_INFINITY, f64::max)
        })
        .collect()
}

/// Each station's mean over `reach` stations each way.
fn averaged(values: &[f64], reach: usize, circular: bool) -> Vec<f64> {
    let count = values.len();
    if reach == 0 || count < 2 {
        return values.to_vec();
    }
    let reach = reach.min(count) as isize;
    (0..count)
        .map(|station| {
            let sum: f64 = (-reach..=reach)
                .map(|offset| values[neighbour(station, offset, count, circular)])
                .sum();
            sum / (2 * reach + 1) as f64
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ridge across `x`: a wall `high` tall between `from` and `to`.
    fn ridge(from: f64, to: f64, high: f64) -> impl Fn(f64, f64) -> Option<f64> {
        move |x, _| (x >= from && x <= to).then_some(high)
    }

    fn level(from: f64, to: f64, y: f64) -> Vec<[f64; 3]> {
        vec![[from, y, 0.0], [to, y, 0.0]]
    }

    fn built(
        points: &[[f64; 3]],
        mode: PathMode,
        top: &dyn Fn(f64, f64) -> Option<f64>,
    ) -> Profile {
        Profile::build(points, mode, 5_000.0, top, Tuning::RULE)
    }

    /// **Over open ground nothing is lifted**, and no station is made.
    #[test]
    fn open_ground_lifts_nothing() {
        let path = level(0.0, 200_000.0, 3_000.0);
        let profile = built(&path, PathMode::OneShot, &|_, _| None);
        assert_eq!(profile.flight, Flight::Clear);
        assert_eq!(profile.greatest, 0.0);
        assert_eq!(profile.lift_at(0, 0.5, 0.0), 0.0);
        // A sheet in the floor's own plane is not in the way either.
        let floor = built(&path, PathMode::OneShot, &|_, _| Some(0.0));
        assert_eq!(floor.flight, Flight::Clear);
        assert_eq!(floor.deepest, -3_000.0);
        assert_eq!(floor.greatest, 0.0);
    }

    /// **A ridge across a level path is cleared by the margin**, the lift is
    /// nothing far from it, never under what is needed, and no steeper than
    /// the rule's slope.
    #[test]
    fn a_ridge_is_cleared_by_the_margin_and_gently() {
        let top = ridge(100_000.0, 110_000.0, 12_000.0);
        let profile = built(&level(0.0, 200_000.0, 3_000.0), PathMode::OneShot, &top);
        assert_eq!(profile.flight, Flight::Lifted);
        assert_eq!(profile.margins, vec![2_000.0, 2_000.0]);
        assert!(
            (profile.deepest - 9_000.0).abs() < 1.0,
            "{}",
            profile.deepest
        );
        // Over the ridge and the footprint each side of it: 120 m of rock,
        // 20 m of margin, less the 30 m flown at.
        for x in [96_000.0, 100_000.0, 105_000.0, 110_000.0, 114_000.0] {
            let lift = profile.lift_along(x);
            assert!((lift - 11_000.0).abs() < 1e-6, "{x}: {lift}");
        }
        // Nothing where the ridge is far off: the spread, the slope's run
        // and the average reach 5,000 + 2 x 10,000 + 11,000 / 0.25.
        assert_eq!(profile.lift_along(20_000.0), 0.0);
        assert_eq!(profile.lift_along(190_000.0), 0.0);
        // Rising towards it, and no steeper than one in four.
        let mut last = 0.0;
        let mut x = 0.0;
        while x <= 100_000.0 {
            let lift = profile.lift_along(x);
            assert!(lift >= last - 1e-6, "{x}");
            assert!(lift - last <= 0.25 * 100.0 + 1e-6, "{x}: {}", lift - last);
            last = lift;
            x += 100.0;
        }
        // The fly-on's stations are there and hold nothing.
        assert!(profile.length() > 1_000_000.0);
        assert_eq!(profile.lift_at(0, 3.0, 0.0), 0.0);
        // A placement that trails its path's point is lifted where it is.
        assert_eq!(
            profile.lift_at(0, 0.5, 30_000.0),
            profile.lift_along(70_000.0)
        );
    }

    /// **What does not fly is left where it was authored**: a truck under a
    /// mountain, a wreck sinking under the floor, a laser under a roof.
    #[test]
    fn what_does_not_fly_is_not_lifted() {
        let mountain = ridge(-1e9, 1e9, 12_000.0);
        let truck = built(&level(0.0, 50_000.0, 0.0), PathMode::OneShot, &mountain);
        assert_eq!(truck.flight, Flight::OnTheGround);
        assert_eq!(truck.lift_at(0, 0.5, 0.0), 0.0);
        let wreck = built(
            &[[0.0, 5_000.0, 0.0], [10_000.0, -5_000.0, 0.0]],
            PathMode::OneShot,
            &|_, _| None,
        );
        assert_eq!(wreck.flight, Flight::UnderTheFloor);
        let roof = |_: f64, _: f64| Some(8_070.0);
        let laser = built(&level(0.0, 5_000.0, 7_000.0), PathMode::Loop, &roof);
        assert_eq!(laser.flight, Flight::UnderCover);
        assert_eq!(laser.lift_at(0, 0.5, 0.0), 0.0);
        // A craft that hangs where it is put (rec2scn1's carrier: two points
        // in one place) goes nowhere.
        let hung = [[0.0, 3_000.0, 0.0], [0.0, 3_000.0, 0.0]];
        let parked = built(&hung, PathMode::OneShot, &|_, _| None);
        assert_eq!(parked.flight, Flight::Still);
        assert!(!Profile::bodiless().flight.flies());
    }

    /// **A path that only passes close is flown as authored**: a peak
    /// beside the line and inside the footprint, a hill five metres under
    /// it, a platform a craft is authored 0.3 m inside.
    #[test]
    fn a_path_that_only_passes_close_is_as_authored() {
        let path = level(0.0, 200_000.0, 3_000.0);
        // spa2scn1's carrier: a deck's lip 13 m over its line, 35 m aside.
        let beside = |x: f64, z: f64| {
            ((x - 100_000.0).abs() <= 1_000.0 && (z - 3_500.0).abs() <= 1_000.0).then_some(4_300.0)
        };
        let carrier = built(&path, PathMode::OneShot, &beside);
        assert_eq!(carrier.flight, Flight::Clear);
        assert_eq!(carrier.lift_along(100_000.0), 0.0);
        // lut4scn1's third fighter: a hill five metres under the line.
        let hill = ridge(100_000.0, 110_000.0, 2_500.0);
        let fighter = built(&path, PathMode::OneShot, &hill);
        assert_eq!(fighter.flight, Flight::Clear);
        assert_eq!(fighter.deepest, -500.0);
        // lut2scn1's shot-down hull: down from 50 m to rest 2.8 m inside
        // its hill.
        let slope = |_: f64, _: f64| Some(280.0);
        let crash = [[0.0, 5_000.0, 0.0], [30_000.0, 0.0, 0.0]];
        let hull = built(&crash, PathMode::OneShot, &slope);
        assert_eq!(hull.flight, Flight::Clear);
        assert_eq!(hull.deepest, 280.0);
        // buz1scn1's fighters: 0.3 m inside their platform at the start.
        let platform = |_: f64, _: f64| Some(186_030.0);
        let launch = [[0.0, 186_000.0, 0.0], [50_000.0, 206_000.0, 0.0]];
        let sting = built(&launch, PathMode::OneShot, &platform);
        assert_eq!(sting.flight, Flight::Clear);
        assert_eq!(sting.lift_at(0, 0.0, 0.0), 0.0);
    }

    /// **A point authored standing on a sheet keeps its place** on a path
    /// that is lifted elsewhere: it holds the clearance it was given, and
    /// the whole margin where it was given more.
    #[test]
    fn a_point_standing_on_a_sheet_keeps_its_place() {
        // Through a ridge 30 m up, then down to stand 1.5 m over a plateau
        // 18.5 m high that begins 400 m past the ridge.
        let land = |x: f64, _: f64| {
            if (100_000.0..=110_000.0).contains(&x) {
                Some(12_000.0)
            } else if x >= 150_000.0 {
                Some(1_850.0)
            } else {
                None
            }
        };
        let path = [
            [0.0, 3_000.0, 0.0],
            [200_000.0, 3_000.0, 0.0],
            [200_000.0, 2_000.0, 0.0],
        ];
        let profile = built(&path, PathMode::OneShot, &land);
        assert_eq!(profile.flight, Flight::Lifted);
        // 30 m over nothing; 30 m over the 18.5 m plateau; 1.5 m over it.
        assert_eq!(profile.margins, vec![2_000.0, 1_150.0, 150.0]);
        // Over the ridge the margin is part way from the first point's to
        // the second's: between 15 and 16 m here.
        let over_ridge = profile.lift_along(105_000.0);
        assert!((10_500.0..10_600.0).contains(&over_ridge), "{over_ridge}");
        assert_eq!(profile.lift_at(1, 1.0, 0.0), 0.0);
        assert_eq!(profile.lift_at(1, 0.0, 0.0), 0.0);
    }

    /// **A path that ends inside a hill is lifted over it, and flown on over
    /// what stands beyond its end**, as lut4scn1's first fighter needs.
    #[test]
    fn a_path_into_a_hill_is_lifted_at_its_end_and_past_it() {
        // The hill begins before the path's end and runs on past it.
        let hill = ridge(45_000.0, 80_000.0, 16_000.0);
        let profile = built(&level(0.0, 50_000.0, 15_000.0), PathMode::OneShot, &hill);
        assert_eq!(profile.flight, Flight::Lifted);
        assert_eq!(profile.margins, vec![2_000.0, 2_000.0]);
        assert!((profile.lift_at(0, 1.0, 0.0) - 3_000.0).abs() < 1e-6);
        // Half as far again: 75,000 along, still over the hill.
        assert!((profile.lift_at(0, 1.5, 0.0) - 3_000.0).abs() < 1e-6);
        // Far past it, back on the authored line.
        assert_eq!(profile.lift_at(0, 6.0, 0.0), 0.0);
    }

    /// **A loop's lift meets itself**: the same where the path closes.
    #[test]
    fn a_loop_closes_on_its_own_lift() {
        // A square circuit 30 m up; a ridge 80 m past its first corner,
        // whose lift reaches back round the corner onto the closing side.
        let circuit = [
            [0.0, 3_000.0, 0.0],
            [60_000.0, 3_000.0, 0.0],
            [60_000.0, 3_000.0, 60_000.0],
            [0.0, 3_000.0, 60_000.0],
        ];
        let top = ridge(8_000.0, 14_000.0, 9_000.0);
        let profile = built(&circuit, PathMode::Loop, &top);
        assert_eq!(profile.flight, Flight::Lifted);
        let first = profile.lift_at(0, 0.0, 0.0);
        let closed = profile.lift_at(3, 1.0, 0.0);
        assert!(first > 7_000.0 && first <= 8_000.0, "{first}");
        assert!((first - closed).abs() < 1e-6, "{first} {closed}");
        // The closing side comes up to it with no step.
        let before = profile.lift_at(3, 0.999, 0.0);
        assert!(before > 0.0 && (before - first).abs() < 50.0, "{before}");
        // The far side of the circuit is clear of it.
        assert_eq!(profile.lift_at(1, 0.5, 0.0), 0.0);
    }

    /// **The footprint's width counts on a path that is lifted**: beside a
    /// ridge it flies through, a peak inside the radius is cleared too; one
    /// outside it is not.
    #[test]
    fn terrain_beside_the_line_counts_within_the_footprint() {
        let land = |at: f64| {
            move |x: f64, z: f64| {
                if (20_000.0..=22_000.0).contains(&x) {
                    Some(4_000.0)
                } else {
                    ((x - 150_000.0).abs() <= 1_000.0 && (z - at).abs() <= 1_000.0)
                        .then_some(9_000.0)
                }
            }
        };
        let path = level(0.0, 200_000.0, 3_000.0);
        let inside = built(&path, PathMode::OneShot, &land(3_500.0));
        assert_eq!(inside.flight, Flight::Lifted);
        assert!((inside.lift_along(150_000.0) - 8_000.0).abs() < 1e-6);
        let outside = built(&path, PathMode::OneShot, &land(7_000.0));
        assert_eq!(outside.flight, Flight::Lifted);
        assert_eq!(outside.lift_along(150_000.0), 0.0);
    }
}
