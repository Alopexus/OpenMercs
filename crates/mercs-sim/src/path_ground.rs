//! **A scripted ground vehicle rests on the relief** (Enhanced, `RULE`
//! version 114, ADR 0235; the owner's checklist of 2026-12-06, of
//! `bet2scn1`: "the armoured cars are under the terrain relief, similar to
//! other scripted vehicle paths in other missions, we need to override this
//! so that they always sit on top of the terrain relief, not on the
//! original ground-plane layer").
//!
//! A type 5 path task writes its path's point to its node with no ground
//! query ([`crate::path_motion`]): both builds' ground is the flat plane at
//! `y = 0`, and every path that drives is authored on it. Under Enhanced the
//! relief stands over that plane ([`crate::relief`]), and nothing asks it
//! under a path task: not `RULE` 105's actor ground nor `RULE` 110's actor
//! rest, which are an actor's step's ([`crate::actor_rest`]); not `RULE`
//! 109's lift, which is a flying path's and leaves the relief out
//! ([`crate::path_clearance`]). The relief was meant to keep a level
//! corridor along every route (`mercs_app::relief_masks`), but it lays the
//! route mirrored in z (ADR 0220), so a vehicle drives under the hills: the
//! census (ADR 0235) has bet2scn1's two armoured cars 19.35 m under it,
//! med1scn1's trucks 67.94 m, wol2 and wol4's hovercraft 21.54 and 31.84 m,
//! and floating up to 33 m over its basins.
//!
//! # The rule
//!
//! Under [`PathGround::OnRelief`], each tick a path task's transform is
//! made, a task that **drives** ([`drives`]) is **rested** on the relief
//! where its node rides the original's open ground ([`rest_at`]):
//!
//! - **which tasks**: a placement with a solid collider and no part held on
//!   the floor under a lifted hull (`RULE` 109's grounded sheet), whose
//!   every point is under [`FLYING_HEIGHT`] over the plane: the census's 25
//!   ground paths, and no craft (a craft that flies, `RULE` 109's, is left
//!   where its path and its lift put it, even where it crashes onto the
//!   plane);
//! - **where**: its node, as authored, within [`PLANE_BAND`] of the plane
//!   (a deck, a roof or a pit is not the plane), with no surface of the
//!   world's own (a box's top, a sheet, a bridge's deck; not the relief,
//!   not anything a path task moves) within the band under it or anywhere
//!   over it ([`crate::support::SupportSurface::structure_over`]): a car on
//!   a bridge stays on its deck, one in a tunnel stays in it, one under a
//!   bridge on the road it drives;
//! - **to what**: the relief's height under the node, or the mean of the
//!   relief at four points [`reach`] away (across and along, in the world's
//!   axes) where that is higher (a hollow's two sides would otherwise hold
//!   its ends in the ground), added to the node's authored height; and the
//!   whole placement **pitched and rolled** about its node to the plane
//!   those four points make ([`Rest::normal`]): a wheeled or tracked hull
//!   takes the slope it climbs.
//!
//! Where the relief is flat (every sample on a flat cell, the original's
//! own ground: a road, a clearing, the ground under a structure the masks
//! hold flat) nothing changes, so a vehicle enters and leaves the relief
//! through ground it already stood on. A vehicle comes down into a basin as
//! it climbs a hill: it rests on the relief both ways.
//!
//! [`PathGround::Authored`] is both builds' and every recording made before
//! `RULE` version 114; Classic keeps it (no relief is laid under Classic).

use crate::path_clearance::FLYING_HEIGHT;
use crate::path_motion::{MovingPlacement, Rigid};
use crate::support::SupportSurface;
use mercs_maths::Maths;

/// **Whether a scripted ground vehicle rests on the relief.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PathGround {
    /// Both builds': the path's own point, on the plane under the relief.
    /// Every recording made before `RULE` version 114, the soak and the
    /// harnesses; Classic's column.
    #[default]
    Authored,
    /// The owner's correction, Enhanced's column: a path that drives rests
    /// on the relief.
    OnRelief,
}

impl PathGround {
    #[must_use]
    pub const fn on_relief(self) -> bool {
        matches!(self, Self::OnRelief)
    }
}

/// **Whether a scripted craft that lands comes to rest on the ground**
/// (`RULE` version 121, ADR 0243): a one-shot path task ends past its last
/// point but one, its eased node 4.4 to 4.9 m short of its last point
/// (both builds' end, [`crate::path_motion`]), and Enhanced's relief stands
/// the ground up to 13 m over the plane it was authored on, so rec2scn1's
/// DropShips hang in the air or stand in the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Landing {
    /// Both builds': the craft stays where its task ended. Every recording
    /// made before `RULE` version 121, the soak and the harnesses;
    /// Classic's column.
    #[default]
    Hover,
    /// The owner's correction, Enhanced's column: a craft whose path ends
    /// coming down near the ground is let down (or lifted) until its base
    /// stands on the highest ground under it.
    OnGround,
}

impl Landing {
    #[must_use]
    pub const fn on_ground(self) -> bool {
        matches!(self, Self::OnGround)
    }
}

/// How far from the floor plane a node may be authored and still ride it,
/// in world units: one metre. Every path that drives in the archive is
/// authored at exactly zero.
pub const PLANE_BAND: f32 = 100.0;

/// The nearest and the farthest the four slope samples stand from the node,
/// in world units: one metre and eight.
pub const REACH_MIN: f64 = 100.0;
pub const REACH_MAX: f64 = 800.0;

/// **What the rule does to a task this tick.**
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rest {
    /// How far the node is raised over its authored height, world units:
    /// negative where it comes down into a basin.
    pub lift: f64,
    /// The unit normal of the ground the hull is pitched and rolled to,
    /// facing up; straight up on level relief.
    pub normal: [f64; 3],
}

/// **Whether `task` drives**: a solid placement (a collider that is not a
/// grounded part), no grounded part (a carrier's shadow sheet), and every
/// point of its path under [`FLYING_HEIGHT`] over the floor plane.
#[must_use]
pub fn drives(task: &MovingPlacement) -> bool {
    let solid = task.colliders.iter().any(|collider| !collider.grounded);
    let grounded = task.colliders.iter().any(|collider| collider.grounded);
    solid
        && !grounded
        && task
            .motion
            .points()
            .iter()
            .all(|point| task.placed_point(point.position)[1] < FLYING_HEIGHT)
}

/// **How far from the node the slope is sampled**: the task's footprint
/// (its colliders' furthest reach about the node), held to
/// [`REACH_MIN`]..[`REACH_MAX`].
#[must_use]
pub fn reach(task: &MovingPlacement) -> f64 {
    let footprint = task.footprint();
    if footprint.is_finite() {
        footprint.clamp(REACH_MIN, REACH_MAX)
    } else {
        REACH_MIN
    }
}

/// **The rest under a node at `node`** (its authored place in the world),
/// sampling the slope `reach` away; `None` where the rule leaves it: no
/// relief, a node off the plane, a structure under or over it, or flat
/// relief all round.
#[must_use]
pub fn rest_at(node: [f64; 3], reach: f64, support: &SupportSurface) -> Option<Rest> {
    let relief = support.relief()?;
    if !node.iter().all(|v| v.is_finite()) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation)]
    let (x, y, z) = (node[0] as f32, node[1] as f32, node[2] as f32);
    if y.abs() > PLANE_BAND || support.structure_over(x, z, y - PLANE_BAND) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation)]
    let height = |dx: f64, dz: f64| {
        relief
            .height_at((node[0] + dx) as f32, (node[2] + dz) as f32)
            .map(f64::from)
    };
    let samples = [
        height(0.0, 0.0),
        height(reach, 0.0),
        height(-reach, 0.0),
        height(0.0, reach),
        height(0.0, -reach),
    ];
    if samples.iter().all(Option::is_none) {
        return None;
    }
    let [centre, east, west, north, south] = samples.map(|h| h.unwrap_or(0.0));
    let lift = centre.max((east + west + north + south) / 4.0);
    let slope_x = (east - west) / (2.0 * reach);
    let slope_z = (north - south) / (2.0 * reach);
    let length = (slope_x * slope_x + 1.0 + slope_z * slope_z).sqrt();
    Some(Rest {
        lift,
        normal: [-slope_x / length, 1.0 / length, -slope_z / length],
    })
}

/// **`carried` rested**: turned about `node` so that straight up becomes
/// `rest.normal`, the least turn that does it, then raised by `rest.lift`.
#[must_use]
pub fn rested(carried: &Rigid, node: [f64; 3], rest: &Rest) -> Rigid {
    let [nx, ny, nz] = rest.normal;
    // Up × normal = (nz, 0, -nx); Rodrigues' turn from up to the normal:
    // R = I + K + K² / (1 + cos), K the cross product's matrix.
    let k = [nz, 0.0, -nx];
    let cross = [[0.0, -k[2], k[1]], [k[2], 0.0, -k[0]], [-k[1], k[0], 0.0]];
    let scale = 1.0 / (1.0 + ny);
    let mut turn = [[0.0; 3]; 3];
    for (i, row) in turn.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            let square: f64 = (0..3).map(|m| cross[i][m] * cross[m][j]).sum();
            *cell = f64::from(u8::from(i == j)) + cross[i][j] + square * scale;
        }
    }
    let mut about = Rigid::IDENTITY;
    for i in 0..3 {
        about.rows[i][..3].copy_from_slice(&turn[i]);
        let turned: f64 = (0..3).map(|j| turn[i][j] * node[j]).sum();
        about.rows[i][3] = node[i] - turned;
    }
    about.rows[1][3] += rest.lift;
    about.multiply(carried)
}

/// **Rest `task` on the relief for this tick** under the rule: its
/// transform, just made by its step, turned and raised as [`rest_at`]
/// says, and [`MovingPlacement::rest`] set to what was done (`None` where
/// nothing was).
pub fn settle(task: &mut MovingPlacement, support: &SupportSurface) {
    task.rest = None;
    if task.unposed || !drives(task) {
        return;
    }
    let Some(pose) = task.motion.pose() else {
        return;
    };
    let mut node = task.placed_point(pose.position);
    node[1] += task.lift;
    if let Some(rest) = rest_at(node, reach(task), support) {
        task.carried = rested(&task.carried, node, &rest);
        task.rest = Some(rest);
    }
}

// ------------------------------------------------------------- `RULE` 121

/// The grid the piece's points are merged on, world units: 10 cm.
const BASE_GRID: f64 = 10.0;

/// **How far over the ground a craft's base may stand at its path's last
/// point and still land**, world units.
pub const LANDING_ABOVE: f64 = 1_000.0;

/// **How far under the ground it may stand there and still land**, world
/// units.
pub const LANDING_BELOW: f64 = 6_000.0;

/// **How far over a foot a terrain sheet is still its ground**, world units:
/// 20 m.
pub const SHEET_REACH: f64 = 2_000.0;

/// **The ease**: the base comes to rest over its last metre of travel,
/// world units.
pub const EASE: f64 = 100.0;

/// **What `RULE` 121 has made of a path task** ([`land`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Touchdown {
    /// Not yet asked: the task is not on its last stretch.
    #[default]
    Unasked,
    /// Asked, and left as its path makes it.
    Left,
    /// A craft that lands.
    Landing(Box<Descent>),
}

impl Touchdown {
    /// The descent, for a craft that lands.
    #[must_use]
    pub fn descent(&self) -> Option<&Descent> {
        match self {
            Self::Landing(descent) => Some(descent),
            _ => None,
        }
    }
}

/// **A craft that lands**: its base ring, the speed it comes down at, and
/// where it is in coming to rest.
#[derive(Debug, Clone, PartialEq)]
pub struct Descent {
    /// The piece's points as baked ([`base_ring`]); its base is the lowest
    /// of them as it stands ([`base_gap`]).
    pub base: Vec<[f64; 3]>,
    /// Their middle as baked and their greatest distance from it: what
    /// tells, without carrying them, that the base stands well clear.
    pub centre: [f64; 3],
    pub radius: f64,
    /// How fast its last stretch comes down, world units a tick.
    pub speed: f64,
    /// The base's gap to the ground at its path's last point, as authored
    /// (the lowest foot's, less the ground under it), and the highest
    /// ground under the base there.
    pub gap_last: f64,
    pub ground_top: f64,
    /// How far the transform its path makes is moved up (down, negative)
    /// now: in [`MovingPlacement::carried`] already.
    pub settle: f64,
    /// The tick of the first step after its task ended, and the base's gap
    /// to the ground then as its path left it.
    pub ended_at: Option<i32>,
    pub gap_end: f64,
    /// The tick it came to rest on.
    pub rested_at: Option<i32>,
}

/// **The points `task`'s base is found among**: its drawn corners as baked
/// ([`MovingPlacement::body`], the piece's own mesh at load, not its box),
/// or, for a placement built without a world, its colliders' points (a
/// grounded part's left out) merged on a [`BASE_GRID`]. **Empty for a piece
/// with no collider** (a beam, smoke, a card): only a body lands.
#[must_use]
pub fn base_ring(task: &MovingPlacement) -> Vec<[f64; 3]> {
    if !task.colliders.iter().any(|collider| !collider.grounded) {
        return Vec::new();
    }
    if !task.body.is_empty() {
        return task.body.as_ref().clone();
    }
    let mut ring: Vec<[f64; 3]> = Vec::new();
    #[allow(clippy::cast_possible_truncation)]
    let cell = |point: &[f64; 3]| point.map(|v| (v / BASE_GRID).round() as i64);
    let mut seen = std::collections::BTreeSet::new();
    for point in task
        .colliders
        .iter()
        .filter(|collider| !collider.grounded)
        .flat_map(|collider| collider.points.iter().copied())
    {
        if seen.insert(cell(&point)) {
            ring.push(point);
        }
    }
    ring
}

/// **The base's gap to the ground under `carried`**: the least of each of
/// the piece's points' ([`base_ring`]) height over
/// [`SupportSurface::landing_ground`] under it as `carried` stands it
/// (negative in the ground), and the highest ground under them. The point
/// that answers is the base that touches: a DropShip's feet (its hull
/// stands well clear of the ground beside them), a tumbling wing's lowest
/// edge, so that no part of it is in the ground.
#[must_use]
pub fn base_gap(carried: &Rigid, points: &[[f64; 3]], support: &SupportSurface) -> (f64, f64) {
    let mut gap = f64::INFINITY;
    let mut top = f64::NEG_INFINITY;
    for at in points.iter().map(|point| carried.apply(*point)) {
        #[allow(clippy::cast_possible_truncation)]
        let ground = f64::from(support.landing_ground(
            at[0] as f32,
            at[2] as f32,
            (at[1] + SHEET_REACH) as f32,
        ));
        gap = gap.min(at[1] - ground);
        top = top.max(ground);
    }
    (gap, top)
}

/// **Whether `task` lands, asked on its last stretch**: a one-shot that
/// does not drive ([`drives`]), with a base ring, whose last stretch comes
/// down, and whose base at its path's last point (posed as it is now)
/// stands within [`LANDING_ABOVE`] over and [`LANDING_BELOW`] under the
/// ground. Its descent, or `None`.
#[must_use]
pub fn descent(task: &MovingPlacement, support: &SupportSurface) -> Option<Descent> {
    approach(task, support)
        .filter(|descent| (-LANDING_BELOW..=LANDING_ABOVE).contains(&descent.gap_last))
}

/// **[`descent`] before the band**: a one-shot that does not drive, with a
/// base ring, whose last stretch comes down; its base's gap at its path's
/// last point wherever that is. What the census reads of the tasks the
/// band leaves.
#[must_use]
pub fn approach(task: &MovingPlacement, support: &SupportSurface) -> Option<Descent> {
    use crate::path_motion::PathMode;
    if task.motion.mode() != PathMode::OneShot || drives(task) {
        return None;
    }
    let (from, to) = task.motion.last_segment()?;
    let ticks = task
        .motion
        .segment_ticks(task.motion.points().len().checked_sub(2)?);
    let drop = task.placed_point(from.position)[1] - task.placed_point(to.position)[1];
    if ticks <= 0 || drop <= 0.0 {
        return None;
    }
    let base = base_ring(task);
    if base.is_empty() {
        return None;
    }
    let angles = task.motion.pose()?.angles;
    let local = Rigid::placement(to.position.map(f64::from), angles.map(f64::from));
    let mut last = task.space.multiply(&local).multiply(&task.load_inverse);
    last.rows[1][3] += task.lift;
    if !last.is_finite() {
        return None;
    }
    let (gap_last, ground_top) = base_gap(&last, &base, support);
    let count = base.len() as f64;
    let centre = [0, 1, 2].map(|k| base.iter().map(|p| p[k]).sum::<f64>() / count);
    let radius = base
        .iter()
        .map(|p| {
            (0..3)
                .map(|k| (p[k] - centre[k]).squared())
                .sum::<f64>()
                .sqrt()
        })
        .fold(0.0, f64::max);
    Some(Descent {
        centre,
        radius,
        base,
        speed: drop / f64::from(ticks),
        gap_last,
        ground_top,
        settle: 0.0,
        ended_at: None,
        gap_end: 0.0,
        rested_at: None,
    })
}

/// **The base's gap as eased onto the ground**: `free` where it is a metre
/// or more up, nothing where it is a metre or more down, and between them
/// the curve that comes down that last metre at a steady deceleration.
#[must_use]
pub fn eased(free: f64) -> f64 {
    if free >= EASE {
        free
    } else if free <= -EASE {
        0.0
    } else {
        (free + EASE).squared() / (4.0 * EASE)
    }
}

/// **Land `task` this tick** under `RULE` 121: `moved` is whether its step
/// just made its transform. Answers whether the transform changed.
///
/// - Asked once, from the first tick its path is on its last stretch (or
///   has ended), whether it lands ([`descent`]).
/// - On its last stretch, its base is held out of the ground: the gap its
///   path leaves ([`base_gap`]), eased onto the ground over the last metre
///   ([`eased`]), so a craft whose path goes into the ground touches down
///   where it meets it. Not asked while its base stands more than two
///   metres over the highest ground at its last point.
/// - Once its task has ended, its base goes on down (or up) from where the
///   path left it at its last stretch's speed, eased over the last metre,
///   until it stands on the highest ground under it; there it rests.
///
/// Upright: only its height is moved, and its colliders and the statics
/// on it go with it ([`MovingPlacement::carried`]).
pub fn land(task: &mut MovingPlacement, support: &SupportSurface, now: i32, moved: bool) -> bool {
    if task.unposed {
        return false;
    }
    if matches!(task.touchdown, Touchdown::Unasked) {
        let last = task.motion.points().len().saturating_sub(2);
        let on_last = task.motion.ended()
            || task
                .motion
                .progress()
                .is_some_and(|(segment, _)| segment >= last);
        if !on_last {
            return false;
        }
        task.touchdown = match descent(task, support) {
            Some(descent) => Touchdown::Landing(Box::new(descent)),
            None => Touchdown::Left,
        };
    }
    let carried = task.carried;
    let ended = task.motion.ended();
    let Touchdown::Landing(descent) = &mut task.touchdown else {
        return false;
    };
    if moved {
        // Its lowest point is no lower than its middle less its reach.
        let lowest = carried.apply(descent.centre)[1] - descent.radius;
        let settle = if lowest - descent.ground_top > 2.0 * EASE {
            0.0
        } else {
            let (free, _) = base_gap(&carried, &descent.base, support);
            eased(free) - free
        };
        descent.settle = settle;
        task.carried.rows[1][3] += settle;
        return true;
    }
    if !ended || descent.rested_at.is_some() {
        return false;
    }
    let ended_at = *descent.ended_at.get_or_insert(now);
    if ended_at == now {
        descent.gap_end = base_gap(&carried, &descent.base, support).0 - descent.settle;
    }
    // Where its base would be had it gone on down, and where it is put:
    // the node stands where its task left it, `gap_end` over the ground.
    let free = descent.gap_end - descent.speed * f64::from(now - ended_at + 1);
    let settle = eased(free) - descent.gap_end;
    let change = settle - descent.settle;
    descent.settle = settle;
    if free <= -EASE {
        descent.rested_at = Some(now);
    }
    task.carried.rows[1][3] += change;
    change != 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path_motion::{MovingCollider, PathMode, PathMotion, PathPoint};
    use crate::relief::{ReliefField, ReliefSource, TILE_SIZE, TILE_STEP, TILE_VERTICES};
    use crate::support::{SupportBox, SupportSurface};
    use std::sync::Arc;

    /// A relief that is `f(x, z)` everywhere.
    struct Field(fn(f64, f64) -> f64);

    impl ReliefSource for Field {
        fn tile_heights(&self, tx: i64, tz: i64) -> Vec<f64> {
            let mut heights = Vec::with_capacity(TILE_VERTICES * TILE_VERTICES);
            for j in 0..TILE_VERTICES as i64 {
                for i in 0..TILE_VERTICES as i64 {
                    let x = (tx * TILE_SIZE + i * TILE_STEP) as f64;
                    let z = (tz * TILE_SIZE + j * TILE_STEP) as f64;
                    heights.push((self.0)(x, z));
                }
            }
            heights
        }

        fn bound(&self) -> f64 {
            10_000.0
        }
    }

    fn support(f: fn(f64, f64) -> f64, boxes: Vec<SupportBox>) -> SupportSurface {
        let mut support = SupportSurface::new(boxes, Vec::new());
        support.set_relief(Some(ReliefField::new(Arc::new(Field(f)))));
        support
    }

    /// A ramp rising one in ten along `+x` from `x = 0`; flat before it.
    fn ramp(x: f64, _z: f64) -> f64 {
        (x / 10.0).max(0.0)
    }

    fn flat(_x: f64, _z: f64) -> f64 {
        0.0
    }

    /// A placement driven from `(0, y, 0)` to `(20000, y, 0)` (authored z
    /// is negated in the world), with one collider 300 units about its
    /// node.
    fn car(y: f32) -> MovingPlacement {
        let points = vec![
            PathPoint {
                position: [0.0, y, 0.0],
                angles: [0.0; 3],
                duration: 1_000,
            },
            PathPoint {
                position: [20_000.0, y, 0.0],
                angles: [0.0; 3],
                duration: 0,
            },
        ];
        MovingPlacement {
            motion: PathMotion::new(points, PathMode::OneShot, false, 0),
            space: Rigid::IDENTITY,
            load_inverse: Rigid::IDENTITY,
            carried: Rigid::IDENTITY,
            unposed: false,
            colliders: vec![MovingCollider {
                scenery: 0,
                points: vec![[-300.0, 0.0, -150.0], [300.0, 200.0, 150.0]],
                polygons: None,
                grounded: false,
            }],
            statics: Vec::new(),
            hidden_by: Vec::new(),
            releases_rising: false,
            leaves_at_cruise: false,
            spa2_repairs: crate::spa2_repairs::Spa2Repairs::Corrected,
            clearance: None,
            holds_clearance: false,
            lift: 0.0,
            rest: None,
            touchdown: Touchdown::Unasked,
            body: std::sync::Arc::default(),
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn a_ground_path_drives_and_a_flying_one_does_not() {
        assert!(drives(&car(0.0)));
        assert!(!drives(&car(1_500.0)), "a path 15 m up flies");
        let mut beam = car(0.0);
        beam.colliders.clear();
        assert!(!drives(&beam), "no collider: a beam or a card");
        let mut carrier = car(0.0);
        carrier.colliders[0].grounded = true;
        assert!(!drives(&carrier));
        carrier.colliders.push(MovingCollider {
            grounded: false,
            ..carrier.colliders[0].clone()
        });
        assert!(!drives(&carrier), "a grounded part: a carrier's sheet");
        assert!(close(reach(&car(0.0)), 335.410_196_624_968_5));
    }

    #[test]
    fn a_node_on_the_plane_rests_on_the_relief_and_takes_its_slope() {
        let ground = support(ramp, Vec::new());
        // Up the ramp: 50 m in, the relief stands 5 m up, one in ten.
        let rest = rest_at([5_000.0, 0.0, 0.0], 300.0, &ground).expect("rests");
        assert!(close(rest.lift, 500.0), "{rest:?}");
        let tilt = (-0.1f64).atan2(1.0);
        assert!(close(rest.normal[0], tilt.sin()), "{rest:?}");
        assert!(close(rest.normal[1], tilt.cos()), "{rest:?}");
        assert!(close(rest.normal[2], 0.0), "{rest:?}");
        // At the foot of the ramp the hollow's sides hold it up: the mean
        // of the four samples (7.5 cm), over the centre's 0.
        let foot = rest_at([0.0, 0.0, 0.0], 300.0, &ground).expect("rests");
        assert!(close(foot.lift, 7.5), "{foot:?}");
        // Well before it, flat all round: nothing.
        assert_eq!(rest_at([-5_000.0, 0.0, 0.0], 300.0, &ground), None);
        // A node authored 1 m off the plane is still on it; 2 m is a deck.
        assert!(rest_at([5_000.0, 100.0, 0.0], 300.0, &ground).is_some());
        assert_eq!(rest_at([5_000.0, 200.0, 0.0], 300.0, &ground), None);
        assert_eq!(rest_at([5_000.0, -200.0, 0.0], 300.0, &ground), None);
        // No relief: nothing.
        let plane = SupportSurface::new(Vec::new(), Vec::new());
        assert_eq!(rest_at([5_000.0, 0.0, 0.0], 300.0, &plane), None);
        // A relief laid flat: nothing.
        assert_eq!(
            rest_at([5_000.0, 0.0, 0.0], 300.0, &support(flat, Vec::new())),
            None
        );
    }

    #[test]
    fn a_structure_under_or_over_the_node_keeps_it_as_authored() {
        let deck = |top: f32| SupportBox {
            min_x: 4_000.0,
            max_x: 6_000.0,
            min_z: -1_000.0,
            max_z: 1_000.0,
            top,
        };
        // A bridge's deck at the node's height, a tunnel's roof over it.
        for top in [0.0, 50.0, 800.0, 3_000.0] {
            let ground = support(ramp, vec![deck(top)]);
            assert_eq!(rest_at([5_000.0, 0.0, 0.0], 300.0, &ground), None, "{top}");
        }
        // A structure under the band (a pit's floor) does not hold it.
        let ground = support(ramp, vec![deck(-300.0)]);
        assert!(rest_at([5_000.0, 0.0, 0.0], 300.0, &ground).is_some());
        // Beside the structure, it rests.
        let ground = support(ramp, vec![deck(0.0)]);
        assert!(rest_at([8_000.0, 0.0, 0.0], 300.0, &ground).is_some());
    }

    #[test]
    fn rested_turns_about_the_node_and_raises_it() {
        let rest = Rest {
            lift: 500.0,
            normal: {
                let tilt = (-0.1f64).atan2(1.0);
                [tilt.sin(), tilt.cos(), 0.0]
            },
        };
        let node = [5_000.0, 0.0, 0.0];
        let moved = rested(&Rigid::IDENTITY, node, &rest);
        let at = moved.apply(node);
        assert!(close(at[0], 5_000.0) && close(at[1], 500.0) && close(at[2], 0.0));
        // Its nose (+x) climbs one in ten; its side (+z) stays level.
        let nose = moved.apply([5_000.0 + 1_000.0, 0.0, 0.0]);
        assert!(
            close((nose[1] - at[1]) / (nose[0] - at[0]), 0.1),
            "{nose:?}"
        );
        let side = moved.apply([5_000.0, 0.0, 1_000.0]);
        assert!(close(side[1], 500.0) && close(side[2], 1_000.0), "{side:?}");
        // Its up is the normal, and it stays a rigid turn.
        let up = moved.apply([5_000.0, 1_000.0, 0.0]);
        for i in 0..3 {
            assert!(close((up[i] - at[i]) / 1_000.0, rest.normal[i]), "{up:?}");
        }
        let level = rested(
            &Rigid::IDENTITY,
            node,
            &Rest {
                lift: 0.0,
                normal: [0.0, 1.0, 0.0],
            },
        );
        assert_eq!(level, Rigid::IDENTITY);
    }

    #[test]
    fn settle_rests_a_driving_task_in_its_step_and_leaves_the_others() {
        let ground = support(ramp, Vec::new());
        let mut task = car(0.0);
        // Half-way along: 100 m in, the relief 10 m up.
        for now in 0..=500 {
            let _ = task.step(now, crate::path_motion::PathRepairs::Corrected);
        }
        let authored = task.carried;
        let node = task.placed_point(task.motion.pose().expect("posed").position);
        settle(&mut task, &ground);
        let rest = task.rest.expect("rested");
        assert!(rest.lift > 0.0);
        // The node as baked is the origin (its load is the identity).
        let at = task.carried.apply([0.0; 3]);
        assert!(
            close(at[0], node[0]) && close(at[2], node[2]),
            "{at:?} {node:?}"
        );
        assert!(close(at[1], node[1] + rest.lift), "{at:?} {node:?}");
        assert_eq!(task.carried, rested(&authored, node, &rest));
        // A flying task is left as its step made it.
        let mut flyer = car(1_500.0);
        for now in 0..=500 {
            let _ = flyer.step(now, crate::path_motion::PathRepairs::Corrected);
        }
        let before = flyer.carried;
        settle(&mut flyer, &ground);
        assert_eq!(flyer.rest, None);
        assert_eq!(flyer.carried, before);
    }

    /// A craft that comes straight down from `(x, high, 0)` to `(x, low, 0)`
    /// over 2,000 ticks, a 6 m square body 20 m tall standing on its node.
    fn ship(x: f32, high: f32, low: f32) -> MovingPlacement {
        let mut task = car(0.0);
        task.motion = PathMotion::new(
            vec![
                PathPoint {
                    position: [x, high, 0.0],
                    angles: [0.0; 3],
                    duration: 2_000,
                },
                PathPoint {
                    position: [x, low, 0.0],
                    angles: [0.0; 3],
                    duration: 0,
                },
            ],
            PathMode::OneShot,
            false,
            0,
        );
        task.colliders[0].points = vec![
            [-300.0, 0.0, -300.0],
            [300.0, 0.0, -300.0],
            [-300.0, 0.0, 300.0],
            [300.0, 0.0, 300.0],
            [-300.0, 2_000.0, -300.0],
            [300.0, 2_000.0, 300.0],
        ];
        task
    }

    /// Fly `task` from tick 0 to `ticks` as the runtime does under the
    /// rule (or not): the lowest base gap on the way, and the gap and the
    /// tick of each step.
    fn fly(
        task: &mut MovingPlacement,
        ground: &SupportSurface,
        rule: bool,
        ticks: i32,
    ) -> Vec<f64> {
        let base = base_ring(task);
        let mut gaps = Vec::new();
        for now in 0..ticks {
            let moved = task.step(now, crate::path_motion::PathRepairs::Corrected);
            if rule {
                let _ = land(task, ground, now, moved);
            }
            gaps.push(base_gap(&task.carried, &base, ground).0);
        }
        gaps
    }

    #[test]
    fn the_base_ring_is_the_lowest_points_merged() {
        let task = ship(0.0, 5_000.0, 0.0);
        assert_eq!(base_ring(&task).len(), 6);
        let mut beam = task.clone();
        beam.colliders.clear();
        assert!(base_ring(&beam).is_empty());
        assert!(close(eased(EASE), EASE) && close(eased(-EASE), 0.0));
        assert!(close(eased(0.0), EASE / 4.0) && close(eased(3_000.0), 3_000.0));
        // Steady to the curve's ends: its slope is one at the top.
        assert!(close((eased(EASE) - eased(EASE - 1e-4)) / 1e-4, 1.0));
    }

    #[test]
    fn a_craft_that_ends_short_comes_down_onto_level_ground() {
        let plane = SupportSurface::new(Vec::new(), Vec::new());
        // As its path leaves it: 2.5 units a tick, ending 1.33 m short.
        let mut hover = ship(0.0, 5_000.0, 0.0);
        let before = fly(&mut hover, &plane, false, 2_400);
        let short = *before.last().expect("flown");
        assert!(short > 120.0 && short < 140.0, "{short}");
        assert!(hover.motion.ended());
        // Under the rule: down at 2.5 a tick, eased over the last metre,
        // onto the plane exactly, and never into it.
        let mut landed = ship(0.0, 5_000.0, 0.0);
        let after = fly(&mut landed, &plane, true, 2_400);
        let descent = landed.touchdown.descent().expect("lands");
        assert!(close(descent.speed, 2.5) && close(descent.gap_last, 0.0));
        assert!(after.last().expect("flown").abs() < 1e-9, "{after:?}");
        assert!(after.iter().all(|gap| *gap >= -1e-9), "never in the ground");
        let ended = descent.ended_at.expect("ended");
        let rested = descent.rested_at.expect("rested");
        // (1.33 m + the eased metre) at 2.5 cm a tick: about 93 ticks.
        assert!((rested - ended - 93).abs() <= 2, "{ended} {rested}");
        // One motion: no tick moves it further than its path's speed.
        for pair in after.windows(2) {
            assert!(pair[0] - pair[1] <= 2.5 + 1e-6, "{pair:?}");
        }
        // Upright and where its path put it across the ground.
        assert_eq!(landed.carried.rows[0][..3], hover.carried.rows[0][..3]);
        assert_eq!(landed.carried.rows[0][3], hover.carried.rows[0][3]);
        assert_eq!(landed.carried.rows[2][3], hover.carried.rows[2][3]);
    }

    /// A slope rising one in a hundred along `+x`, 8 m up at the origin.
    fn raised(x: f64, _z: f64) -> f64 {
        800.0 + x / 100.0
    }

    #[test]
    fn a_craft_whose_path_goes_into_the_ground_touches_down_where_it_meets_it() {
        let ground = support(raised, Vec::new());
        let mut buried = ship(0.0, 5_000.0, 0.0);
        let before = fly(&mut buried, &ground, false, 2_400);
        assert!(*before.last().expect("flown") < -600.0, "{before:?}");
        let mut landed = ship(0.0, 5_000.0, 0.0);
        let after = fly(&mut landed, &ground, true, 2_400);
        let descent = landed.touchdown.descent().expect("lands");
        assert!(
            descent.gap_last < -800.0 && descent.gap_last > -810.0,
            "{descent:?}"
        );
        // Its highest foot (the up-slope side) on the ground, none in it,
        // all the way down.
        assert!(after.iter().all(|gap| *gap >= -1e-9), "never in the ground");
        assert!(after.last().expect("flown").abs() < 1e-9);
        // It came to rest the tick its task ended: it was already down.
        assert_eq!(descent.ended_at, descent.rested_at);
    }

    #[test]
    fn a_craft_that_ends_high_or_level_or_has_no_body_is_left() {
        let plane = SupportSurface::new(Vec::new(), Vec::new());
        // Its last point 30 m up, coming down: over the band.
        let mut high = ship(0.0, 8_000.0, 3_000.0);
        let before = fly(&mut high.clone(), &plane, false, 2_400);
        let after = fly(&mut high, &plane, true, 2_400);
        assert_eq!(high.touchdown, Touchdown::Left);
        assert_eq!(before, after);
        // Its last stretch level (a fly-past that ends low): left.
        let mut level = ship(0.0, 0.0, 0.0);
        level.motion = PathMotion::new(
            vec![
                PathPoint {
                    position: [0.0, 500.0, 0.0],
                    angles: [0.0; 3],
                    duration: 2_000,
                },
                PathPoint {
                    position: [20_000.0, 500.0, 0.0],
                    angles: [0.0; 3],
                    duration: 0,
                },
            ],
            PathMode::OneShot,
            false,
            0,
        );
        let _ = fly(&mut level, &plane, true, 2_400);
        assert_eq!(level.touchdown, Touchdown::Left);
        // No collider (smoke, a beam): left.
        let mut smoke = ship(0.0, 5_000.0, 0.0);
        smoke.colliders.clear();
        let _ = fly(&mut smoke, &plane, true, 2_400);
        assert_eq!(smoke.touchdown, Touchdown::Left);
        // A ground vehicle drives (RULE 114's): left.
        let mut driving = ship(0.0, 900.0, 0.0);
        let _ = fly(&mut driving, &plane, true, 2_400);
        assert_eq!(driving.touchdown, Touchdown::Left);
    }
}
