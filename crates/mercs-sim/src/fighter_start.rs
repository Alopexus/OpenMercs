//! **A fighter that starts inside scenery takes off from clear ground**
//! (wave 5, R18d; the owner on R18b's clips, "The one aerotech fighter that
//! takes off from inside the power supply is almost certainly incorrect",
//! and on R18c's moves: "option B is fine as long as the craft has enough
//! clearance between the buildings to take off cleanly without hitting
//! anything. If furhter repositioning is required to achieve that outcome,
//! do it.").
//!
//! **What both builds do** (R18c, read in both): the group placement writes
//! the marker's position to every member and asks nothing of the world
//! (16-bit `0x1002A44B`, 8-bit `0x1001DFE0`), so big1's fighter 4, the
//! anchor of group 5 alone, stands on Nav Beta's point (111.0, 0, -510.0) m,
//! inside the plant building `S_BNUCBA` (`BIG1ARE1#35`, 7.6 m) in both
//! archives. Both builds' class 8 controller lifts it through the roof in
//! three updates; here its climb at its rate (R13) and the climb out along
//! its ring (R18b) hold it inside the building for 211 ticks.
//!
//! **The departure** ([`crate::spawn_clear::SpawnClear::Fighters`], `RULE`
//! 60's byte's value 2, both columns from version 76, a placeholder): on
//! the first step, after R12's own moves, a fighter (raw class 2 or 8,
//! smaller than a DropShip, [`crate::craft_patrol::is_fighter`]) whose root
//! lies inside a box collider or under a polygon surface it is behind is
//! put on the nearest ground from which **its whole take-off is clean**
//! ([`search`]): R18c's search for the nearest clear ground (rings a metre
//! apart, 64 bearings each, [`SPOT_BEARINGS`]; nothing standing over its
//! ground within its size and a metre in plan, no surface over it it is
//! behind, its ground within three metres of its start's height), and from
//! that spot the take-off it will fly ([`take_off`]: the climb out along its
//! ring as [`crate::craft_patrol::fly`] flies it under
//! [`crate::craft_patrol::CraftPatrol::ClimbOut`], straight up first only as
//! far as R18b's rule takes it, then out along the ring to its floor and
//! once round the ring) passes R18b's own check
//! ([`crate::craft_patrol::climb_meets`] meets nothing from where its
//! straight climb stops) and, **every tick, nothing above the ground it
//! lifts from lies within its own size of it** ([`body_nearest`]: the exact
//! distance from its root to every box and every polygon face of the
//! scenery). Its heading stays as authored. DropShips are never moved (iva3's
//! and iva5's `DROPA`, class 2, are lifted clear by their class's rule on
//! their first update in both builds).

use crate::craft_patrol::{self, Circle, Meeting, Scenery};
use crate::mech::MechState;
use crate::mission_runtime::MissionRuntime;
use crate::movement::{CLASSIC_THROTTLE_FULL_SCALE, Vector3, classic_movement_capacity};
use mercs_maths::Maths;

/// The bearings each ring of the search is looked at by: 64, R18c's
/// census's (every 5.625 degrees), whose first clear spot for big1's
/// fighter 4 is R18c's move B.
pub const SPOT_BEARINGS: usize = 64;

/// The rings the search steps out by: a metre (R11's and R12's).
pub const SPOT_STEP: f32 = crate::spawn_beside::SEARCH_STEP;

/// The farthest the search looks: 300 m (R11's and R12's).
pub const SPOT_LIMIT: f32 = crate::spawn_beside::SEARCH_LIMIT;

/// How far over its start's height a spot's ground may lie, either way:
/// three metres (R18c's census).
pub const GROUND_BAND: f32 = 300.0;

/// What lies no more than half a metre over the ground a fighter lifts
/// from is that ground, not something it could hit.
pub const UNDERFOOT: f32 = 50.0;

/// The root test lifts the root this far, a hundredth of a metre (R18c's),
/// so a root standing exactly on a box's foot reads inside it.
const ROOT_LIFT: f32 = 1.0;

/// A box whose top lies no more than a metre over a spot's ground is
/// ground there, not something standing over it (R18c's census).
const STANDING_OVER: f32 = 100.0;

/// The most ticks a take-off is flown for (a bound past any circle in the
/// corpus: a fighter's half turn and one lap take about 7,600).
const MOST_TICKS: usize = 40_000;

/// **A fighter's take-off from one spot**, as [`crate::craft_patrol::fly`]
/// flies it under `ClimbOut`.
#[derive(Debug, Clone)]
pub struct TakeOff {
    /// The height it lifts from.
    pub field: f32,
    /// Its ring's floor ([`crate::craft_patrol::band_floor`]).
    pub floor: f32,
    /// Where its straight climb stops ([`crate::craft_patrol::climb_out_lift`]).
    pub lift: f32,
    /// Where R18b's check finds its climb out along its ring from there
    /// meeting something ([`crate::craft_patrol::climb_meets`]); `None`
    /// clear.
    pub meets: Option<Meeting>,
    /// Ticks of straight climb.
    pub straight: usize,
    /// Its root every tick, from where it stands: the straight climb, the
    /// half turn out and once round the ring, at the lowest height the
    /// climb holds it at (its controller may hold it higher).
    pub path: Vec<Vector3>,
}

/// **The nearest a take-off comes to something** within its size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nearest {
    /// The tick of the take-off, 0 where it stands.
    pub tick: usize,
    /// Its root there.
    pub at: Vector3,
    /// The scenery index.
    pub collider: usize,
    /// The distance from its root, world units.
    pub distance: f32,
}

/// **Why a spot does not do.**
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fault {
    /// R18b's own check: the climb out along its ring meets something.
    Meets(Meeting),
    /// Something above its ground lies within its size of its root.
    Body(Nearest),
}

/// **One spot the search looked at.**
#[derive(Debug, Clone)]
pub struct Candidate {
    /// Where it would stand (its root, on its ground there).
    pub at: Vector3,
    /// The ring's radius, world units, and the bearing, degrees (+z is 0,
    /// +x is 90).
    pub ring: f32,
    pub bearing_degrees: f32,
    /// Its take-off from there.
    pub take_off: TakeOff,
    /// The first fault, `None` when its take-off is clean.
    pub fault: Option<Fault>,
}

/// **What the search found for one fighter**: the first spot standing clear
/// (R18c's nearest clear ground) and the first whose take-off is clean.
#[derive(Debug, Clone)]
pub struct Search {
    pub first_clear: Option<Candidate>,
    pub chosen: Option<Candidate>,
    /// How many spots standing clear were flown before the chosen one.
    pub flown: usize,
}

/// The world a take-off is looked at against.
#[must_use]
pub fn scenery(runtime: &MissionRuntime) -> Scenery<'_> {
    Scenery {
        targets: &runtime.scenery,
        polygons: &runtime.scenery_polygons,
        tasks: &runtime.path_tasks,
    }
}

/// Whether scenery entry `index` stands in the world (not removed, not
/// released).
fn standing(runtime: &MissionRuntime, index: usize) -> bool {
    !runtime.scenery_removed.contains(&index) && !runtime.released_scenery.contains(&index)
}

/// **`mech`'s take-off from `(x, field, z)`** at its own heading, flown as
/// [`crate::craft_patrol::fly`] flies a waiting fighter under `ClimbOut`:
/// its ring, its floor (raised over a craft held over the ring), its climb
/// rate, where its straight climb stops; then its root every tick, straight
/// up to there, out along the half turn and once round the ring, rising its
/// climb rate a tick to its floor.
#[must_use]
pub fn take_off(runtime: &MissionRuntime, mech: &MechState, x: f32, z: f32, field: f32) -> TakeOff {
    let spec = &mech.spec;
    let gravity = mech.pace_gravity();
    let speed =
        (classic_movement_capacity(spec.movement, gravity) * CLASSIC_THROTTLE_FULL_SCALE).abs();
    let clearance = spec.collision_radius;
    let world = scenery(runtime);
    let mut circle = Circle::through(x, z, mech.heading_degrees, speed, craft_patrol::RADIUS);
    let hanging = craft_patrol::ring_points(&circle)
        .map(|(x, z)| craft_patrol::held_top(&world, x, z))
        .fold(f32::NEG_INFINITY, f32::max);
    circle.floor = craft_patrol::band_floor(
        &circle,
        (field + spec.rest_height.max(0.0)).max(hanging),
        clearance,
        &|x, z, ceiling| {
            craft_patrol::scenery_top_under(
                &runtime.scenery,
                &runtime.scenery_polygons,
                x,
                z,
                ceiling,
            )
        },
    );
    circle.rise = crate::craft_climb::climb_rate(spec.movement, gravity);
    let lift = craft_patrol::climb_out_lift(&circle, field, clearance, &world);
    let candidates = craft_patrol::climb_candidates(&circle, field, clearance, &world);
    let meets = craft_patrol::climb_meets(&circle, lift, field, clearance, &world, &candidates);
    let mut path = vec![Vector3 { x, y: field, z }];
    let mut straight = 0;
    if field >= lift {
        circle.planned = field.min(circle.floor);
    } else {
        let mut y = field;
        while y < lift && straight < MOST_TICKS {
            y = if circle.rise > 0.0 {
                (y + circle.rise).min(lift)
            } else {
                lift
            };
            path.push(Vector3 { x, y, z });
            straight += 1;
        }
        circle.planned = lift;
    }
    let round = std::f32::consts::PI * circle.full * 0.5 + std::f32::consts::TAU * circle.full;
    let ticks = ((round / speed.max(1.0)).ceil() as usize + 1).min(MOST_TICKS);
    for _ in 0..ticks {
        if circle.rise > 0.0 {
            circle.planned = (circle.planned + circle.rise).min(circle.floor);
        }
        let ((px, pz), _) = circle.advance();
        path.push(Vector3 {
            x: px,
            y: circle.planned,
            z: pz,
        });
    }
    TakeOff {
        field,
        floor: circle.floor,
        lift,
        meets,
        straight,
        path,
    }
}

/// The distance from `p` to the box `lo..hi`.
fn box_distance(lo: Vector3, hi: Vector3, p: Vector3) -> f32 {
    let dx = (lo.x - p.x).max(p.x - hi.x).max(0.0);
    let dy = (lo.y - p.y).max(p.y - hi.y).max(0.0);
    let dz = (lo.z - p.z).max(p.z - hi.z).max(0.0);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn sub(a: Vector3, b: Vector3) -> Vector3 {
    Vector3 {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}

fn dot(a: Vector3, b: Vector3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn along(a: Vector3, d: Vector3, t: f32) -> Vector3 {
    Vector3 {
        x: a.x + d.x * t,
        y: a.y + d.y * t,
        z: a.z + d.z * t,
    }
}

/// **The closest point of triangle `a b c` to `p`** (Ericson's, by
/// regions), as a distance. The differences are taken between corners of
/// one face and the root, a few hundred metres apart at most.
fn triangle_distance(p: Vector3, a: Vector3, b: Vector3, c: Vector3) -> f32 {
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    let closest = if d1 <= 0.0 && d2 <= 0.0 {
        a
    } else {
        let bp = sub(p, b);
        let d3 = dot(ab, bp);
        let d4 = dot(ac, bp);
        let cp = sub(p, c);
        let d5 = dot(ab, cp);
        let d6 = dot(ac, cp);
        let vc = d1 * d4 - d3 * d2;
        let vb = d5 * d2 - d1 * d6;
        let va = d3 * d6 - d5 * d4;
        if d3 >= 0.0 && d4 <= d3 {
            b
        } else if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
            along(a, ab, d1 / (d1 - d3))
        } else if d6 >= 0.0 && d5 <= d6 {
            c
        } else if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
            along(a, ac, d2 / (d2 - d6))
        } else if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
            along(b, sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6)))
        } else {
            let denom = 1.0 / (va + vb + vc);
            let v = vb * denom;
            let w = vc * denom;
            Vector3 {
                x: a.x + ab.x * v + ac.x * w,
                y: a.y + ab.y * v + ac.y * w,
                z: a.z + ab.z * v + ac.z * w,
            }
        }
    };
    let d = sub(p, closest);
    dot(d, d).sqrt()
}

/// **The distance from `p` to the part of triangle `t` above `above`**:
/// the triangle clipped to that half-space (at most a quad, fanned), each
/// piece measured exactly. `None` where none of it lies above.
fn clipped_distance(p: Vector3, t: &[Vector3; 3], above: f32) -> Option<f32> {
    let mut kept: [Vector3; 4] = [t[0]; 4];
    let mut n = 0;
    for i in 0..3 {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        let (a_in, b_in) = (a.y > above, b.y > above);
        if a_in {
            kept[n] = a;
            n += 1;
        }
        if a_in != b_in && n < 4 {
            let s = (above - a.y) / (b.y - a.y);
            kept[n] = along(a, sub(b, a), s);
            n += 1;
        }
    }
    if n < 3 {
        return None;
    }
    let mut best = triangle_distance(p, kept[0], kept[1], kept[2]);
    if n == 4 {
        best = best.min(triangle_distance(p, kept[0], kept[2], kept[3]));
    }
    Some(best)
}

/// **The nearest thing above `above` within `reach` of `p`**, as
/// [`scenery_nearest`], and the relief ground where it is under the mission
/// ([`RELIEF`]): what a flown craft's root is measured against.
#[must_use]
pub fn body_nearest(
    runtime: &MissionRuntime,
    p: Vector3,
    above: f32,
    reach: f32,
) -> Option<(usize, f32)> {
    let mut best = scenery_nearest(runtime, p, above, reach);
    if let Some(d) = relief_nearest(runtime, p, above, reach)
        && d < reach
        && best.is_none_or(|(_, b)| d < b)
    {
        best = Some((RELIEF, d));
    }
    best
}

/// **The nearest scenery above `above` within `reach` of `p`**: every
/// standing scenery entry, a box collider by its box (cut at `above`), a
/// polygon collider by its faces (each cut at `above`), measured exactly;
/// its index and distance. `None` when nothing lies that near. The relief's
/// own tiles are left out (they stand only where actors have been, so a
/// spot far from every actor would read none): the search reads the
/// scenery R18b's check reads, and a flown craft is measured against the
/// relief as well ([`body_nearest`]).
#[must_use]
pub fn scenery_nearest(
    runtime: &MissionRuntime,
    p: Vector3,
    above: f32,
    reach: f32,
) -> Option<(usize, f32)> {
    let mut best: Option<(usize, f32)> = None;
    for (index, t) in runtime.scenery.iter().enumerate() {
        if t.max.y <= above
            || runtime.relief.as_ref().is_some_and(|r| r.is_relief(index))
            || p.x < t.min.x - reach
            || p.x > t.max.x + reach
            || p.y < t.min.y - reach
            || p.y > t.max.y + reach
            || p.z < t.min.z - reach
            || p.z > t.max.z + reach
            || !standing(runtime, index)
        {
            continue;
        }
        let distance = match t.polygons {
            None => {
                let lo = Vector3 {
                    y: t.min.y.max(above),
                    ..t.min
                };
                Some(box_distance(lo, t.max, p))
            }
            Some(range) => runtime
                .scenery_polygons
                .iter()
                .skip(range.start as usize)
                .take(range.count as usize)
                .filter_map(|face| clipped_distance(p, face, above))
                .reduce(f32::min),
        };
        if let Some(d) = distance
            && d < reach
            && best.is_none_or(|(_, b)| d < b)
        {
            best = Some((index, d));
        }
    }
    best
}

/// The index [`body_nearest`] names **the relief ground** by (Enhanced's
/// ground detail, `crate::relief`): no scenery entry.
pub const RELIEF: usize = usize::MAX;

/// **The distance from `p` to the relief ground above `above`**, within
/// `reach`, when the relief is under the mission: every cell of its tiles
/// (4 m, each two triangles split as [`crate::relief::ReliefTile::height_at`]
/// splits it) in the square of `reach` round `p`, cut at `above`, measured
/// exactly. Its tiles are a pure function of where they are, so asking for
/// one far from every actor changes nothing. `None` with no relief, above
/// its bound, or where every cell there is flat.
fn relief_nearest(runtime: &MissionRuntime, p: Vector3, above: f32, reach: f32) -> Option<f32> {
    use crate::relief::{TILE_CELLS, TILE_SIZE, TILE_STEP, tile_of};
    let field = runtime.support.relief()?;
    if p.y - reach > field.bound() || field.bound() <= above {
        return None;
    }
    let (lo_x, lo_z) = (f64::from(p.x - reach), f64::from(p.z - reach));
    let (hi_x, hi_z) = (f64::from(p.x + reach), f64::from(p.z + reach));
    let (t0x, t0z) = tile_of(lo_x, lo_z);
    let (t1x, t1z) = tile_of(hi_x, hi_z);
    let step = TILE_STEP as f64;
    let mut best: Option<f32> = None;
    for tz in t0z..=t1z {
        for tx in t0x..=t1x {
            let tile = field.tile(tx, tz);
            let (ox, oz) = ((tx * TILE_SIZE) as f64, (tz * TILE_SIZE) as f64);
            let cells = |lo: f64, hi: f64, origin: f64| {
                let first = ((lo - origin) / step).floor().max(0.0);
                let last = ((hi - origin) / step).floor().min((TILE_CELLS - 1) as f64);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                (first as usize, last as i64)
            };
            let (i0, i1) = cells(lo_x, hi_x, ox);
            let (j0, j1) = cells(lo_z, hi_z, oz);
            for j in j0..=usize::try_from(j1).unwrap_or(0) {
                for i in i0..=usize::try_from(i1).unwrap_or(0) {
                    if i1 < 0 || j1 < 0 || tile.cell_is_flat(i, j) {
                        continue;
                    }
                    #[allow(clippy::cast_possible_truncation)]
                    let corner = |i: usize, j: usize| Vector3 {
                        x: (ox + i as f64 * step) as f32,
                        y: tile.height(i, j),
                        z: (oz + j as f64 * step) as f32,
                    };
                    let (a, b, c, d) = (
                        corner(i, j),
                        corner(i + 1, j),
                        corner(i, j + 1),
                        corner(i + 1, j + 1),
                    );
                    for face in [[a, b, c], [d, c, b]] {
                        if let Some(distance) = clipped_distance(p, &face, above) {
                            best = Some(best.map_or(distance, |b| b.min(distance)));
                        }
                    }
                }
            }
        }
    }
    best
}

/// **The first fault of a take-off**: R18b's check, then every tick's root
/// against the scenery above the ground it lifts from within its `size`
/// ([`scenery_nearest`]). The relief ground is not read: R18's floor and
/// R18b's check do not read it either, the path flown here is the lowest
/// the climb holds it at, and its class 8 controller holds it over its
/// support, the relief included.
#[must_use]
pub fn fault(runtime: &MissionRuntime, take_off: &TakeOff, size: f32) -> Option<Fault> {
    if let Some(meeting) = take_off.meets {
        return Some(Fault::Meets(meeting));
    }
    let above = take_off.field + UNDERFOOT;
    take_off
        .path
        .iter()
        .enumerate()
        .find_map(|(tick, p)| {
            scenery_nearest(runtime, *p, above, size).map(|(collider, distance)| Nearest {
                tick,
                at: *p,
                collider,
                distance,
            })
        })
        .map(Fault::Body)
}

/// **The least distance a take-off comes to anything above its ground**
/// within `reach`, and where: a measure for the census.
#[must_use]
pub fn least(runtime: &MissionRuntime, take_off: &TakeOff, reach: f32) -> Option<Nearest> {
    let above = take_off.field + UNDERFOOT;
    take_off
        .path
        .iter()
        .enumerate()
        .filter_map(|(tick, p)| {
            scenery_nearest(runtime, *p, above, reach).map(|(collider, distance)| Nearest {
                tick,
                at: *p,
                collider,
                distance,
            })
        })
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
}

/// The box colliders and the polygon colliders a start is judged against
/// (R11's and R12's).
fn colliders(runtime: &MissionRuntime) -> (Vec<usize>, Vec<usize>) {
    (
        crate::spawn_beside::boxes(runtime),
        crate::spawn_clear::surfaces(runtime),
    )
}

/// The box `p` (lifted [`ROOT_LIFT`]) lies strictly inside.
fn box_round(runtime: &MissionRuntime, boxes: &[usize], p: Vector3) -> Option<usize> {
    let y = p.y + ROOT_LIFT;
    boxes.iter().copied().find(|&index| {
        let t = &runtime.scenery[index];
        p.x > t.min.x
            && p.x < t.max.x
            && y > t.min.y
            && y < t.max.y
            && p.z > t.min.z
            && p.z < t.max.z
    })
}

/// The polygon collider whose lowest face over `p` (lifted [`ROOT_LIFT`])
/// faces up, so that `p` lies behind it.
fn surface_over(runtime: &MissionRuntime, surfaces: &[usize], p: Vector3) -> Option<usize> {
    crate::spawn_clear::face_over(runtime, surfaces, p.x, p.y + ROOT_LIFT, p.z)
        .and_then(|(index, _, faces_up)| faces_up.then_some(index))
}

/// **Whether AI slot `slot` is a fighter that starts inside scenery**: a
/// living fighter whose root lies inside a box collider or behind a polygon
/// surface over it; that collider.
#[must_use]
pub fn inside(runtime: &MissionRuntime, slot: usize) -> Option<usize> {
    let mech = &runtime.ai.get(slot)?.mech;
    if mech.destroyed
        || !craft_patrol::is_fighter(mech.spec.actor_class, mech.spec.collision_radius)
    {
        return None;
    }
    let (boxes, surfaces) = colliders(runtime);
    box_round(runtime, &boxes, mech.position)
        .or_else(|| surface_over(runtime, &surfaces, mech.position))
}

/// **How far inside `collider` the root `p` lies**, as R11's and R12's
/// lines give it: in plan to a box's nearest side face; a surface's height
/// over it.
fn depth(runtime: &MissionRuntime, collider: usize, p: Vector3) -> f32 {
    let t = &runtime.scenery[collider];
    if t.polygons.is_none() {
        return (p.x - t.min.x)
            .min(t.max.x - p.x)
            .min(p.z - t.min.z)
            .min(t.max.z - p.z);
    }
    let surfaces = [collider];
    crate::spawn_clear::face_over(runtime, &surfaces, p.x, p.y + ROOT_LIFT, p.z)
        .map_or(0.0, |(_, height, _)| height - p.y)
}

/// **Where `mech` would stand at `(x, z)`, if it stands clear there**
/// (R18c's test): its ground the highest top there of the scenery whose
/// foot lies no higher than its start's height and the support's band, or
/// the relief's surface there where the relief is under the mission,
/// within [`GROUND_BAND`] of its start's height; no box standing over that
/// ground within its size and a metre in plan; no surface over it it is
/// behind.
fn stands_clear(
    runtime: &MissionRuntime,
    boxes: &[usize],
    surfaces: &[usize],
    mech: &MechState,
    x: f32,
    z: f32,
) -> Option<Vector3> {
    let start = mech.position.y;
    let ground = craft_patrol::scenery_top_under(
        &runtime.scenery,
        &runtime.scenery_polygons,
        x,
        z,
        start + crate::support::SUPPORT_BAND,
    )
    .max(
        runtime
            .support
            .relief()
            .and_then(|relief| relief.height_at(x, z))
            .unwrap_or(f32::NEG_INFINITY),
    );
    if (ground - start).abs() > GROUND_BAND {
        return None;
    }
    let reach = mech.spec.collision_radius.max(0.0) + crate::spawn_beside::CLEARANCE_MARGIN;
    let boxes_clear = boxes.iter().all(|&index| {
        let t = &runtime.scenery[index];
        if t.max.y <= ground + STANDING_OVER {
            return true;
        }
        let dx = (t.min.x - x).max(x - t.max.x).max(0.0);
        let dz = (t.min.z - z).max(z - t.max.z).max(0.0);
        dx * dx + dz * dz >= reach * reach
    });
    let at = Vector3 { x, y: ground, z };
    (boxes_clear && surface_over(runtime, surfaces, at).is_none()).then_some(at)
}

/// **The nearest spot from which AI slot `slot` takes off cleanly**: rings
/// round its start every [`SPOT_STEP`] out to [`SPOT_LIMIT`],
/// [`SPOT_BEARINGS`] bearings each (+z first, turning toward +x); the first
/// that stands clear ([`stands_clear`]) and whose take-off ([`take_off`])
/// has no [`fault`].
#[must_use]
pub fn search(runtime: &MissionRuntime, slot: usize) -> Search {
    let mech = &runtime.ai[slot].mech;
    let (boxes, surfaces) = colliders(runtime);
    let size = mech.spec.collision_radius;
    let (x0, z0) = (mech.position.x, mech.position.z);
    let mut found = Search {
        first_clear: None,
        chosen: None,
        flown: 0,
    };
    let mut ring = SPOT_STEP;
    while ring <= SPOT_LIMIT {
        for k in 0..SPOT_BEARINGS {
            let a = k as f32 * std::f32::consts::TAU / SPOT_BEARINGS as f32;
            let (x, z) = (x0 + ring * a.sine(), z0 + ring * a.cosine());
            let Some(at) = stands_clear(runtime, &boxes, &surfaces, mech, x, z) else {
                continue;
            };
            let flight = take_off(runtime, mech, at.x, at.z, at.y);
            let fault = fault(runtime, &flight, size);
            let candidate = Candidate {
                at,
                ring,
                bearing_degrees: a.to_degrees(),
                take_off: flight,
                fault,
            };
            let clean = candidate.fault.is_none();
            if found.first_clear.is_none() {
                found.first_clear = Some(candidate.clone());
            }
            if clean {
                found.chosen = Some(candidate);
                return found;
            }
            found.flown += 1;
        }
        ring += SPOT_STEP;
    }
    found
}

/// **Every fighter that starts inside scenery, put where it takes off
/// cleanly** (under [`crate::spawn_clear::SpawnClear::Fighters`], on the
/// first step, after R12's moves): its root at the chosen spot, on its
/// ground there, its heading as authored; left where it is when no spot
/// within [`SPOT_LIMIT`] does. What it moved, in slot order.
pub fn place(runtime: &mut MissionRuntime) -> Vec<crate::spawn_beside::MovedBeside> {
    let mut moved = Vec::new();
    for slot in 0..runtime.ai.len() {
        let Some(collider) = inside(runtime, slot) else {
            continue;
        };
        let from = runtime.ai[slot].mech.position;
        let chosen = search(runtime, slot).chosen;
        let to = chosen.as_ref().map(|c| c.at);
        if let Some(at) = to {
            let mech = &mut runtime.ai[slot].mech;
            mech.position = at;
            mech.motion_x.position = at.x;
            mech.motion_y.position = at.y;
            mech.motion_z.position = at.z;
        }
        moved.push(crate::spawn_beside::MovedBeside {
            slot: crate::mission_runtime::Who::Ai(slot),
            collider,
            depth: depth(runtime, collider, from),
            from,
            to,
        });
    }
    moved
}
