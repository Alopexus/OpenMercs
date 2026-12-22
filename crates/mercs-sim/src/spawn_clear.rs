//! **A start inside any geometry begins clear of it** (wave 5's R12; the
//! owner's Q4 of stage 10: "on sig3, the player actually spawns inside
//! authored terrain geometry. We'll want to fix that.", and of Classic, "it
//! has the same spawn geometry issue as enhanced").
//!
//! **What both builds do.** The group placement writes the marker's
//! position and asks nothing of the world (16-bit `0x1002A44B`, 8-bit
//! `0x1001DFE0`; [`crate::spawn_beside`]), so a marker under a terrain
//! sheet's or a solid's surface places its actor inside it. The support
//! query then lifts it onto that surface on its first update only when the
//! surface lies within its band ([`crate::support::SUPPORT_BAND`], ten
//! metres) of the actor's feet; deeper, the actor stands on whatever is
//! under it, inside the solid, and the swept query, which meets a face only
//! from the side it faces, lets it walk out through the faces it is behind.
//! Titanium's archive does this to sig3's player: its marker stands 13.1 m
//! under `TL1WHAMO`'s surface (the 1997 8-bit archive's marker for the same
//! start lies 255 m east, outside it).
//!
//! **The correction** (`Rules::spawn_clear`, `RULE` version 60, a
//! placeholder; both presets), [`SpawnClear::Geometry`]: on the first step,
//! with [`crate::spawn_beside::SpawnPlacement::Beside`], every ground actor
//! and the player that starts
//! - inside a building's or a static's box (R11's [`crate::spawn_beside`]
//!   census), or
//! - under a polygon surface it is behind (the lowest face straight over
//!   the point its swept query starts from faces up, the support's own test
//!   of a face) more than the support's band over its feet, so the support
//!   would never lift it out,
//!
//! is put clear of both, on the ground the support holds it on there,
//! facing as authored: a start in a box leaves by R11's nearest face,
//! straight out **into the middle of the road in front of it** (the room
//! to the next building, at most [`ROAD_MIDDLE_LIMIT`] out; the owner's Q15
//! of stage 10 on bet3's Rebel Panther, "lets perhaps place it out on a
//! main road"), back toward the face while something stands there; a start
//! under a surface, and a box start no face of which is clear, at the
//! nearest clear spot on rings round it. A scripted nuke's anchor (a
//! "Boom", [`MissionRuntime::nuke_markers`]) is never moved: spa3's lies in
//! the ice, where its nuke goes off. [`SpawnClear::Buildings`] is R11's
//! rule alone (a box, a metre beside it): every recording made before
//! version 60 and `MERCS_SPAWN_PLACEMENT=beside`.
//!
//! **And the fighters** (wave 5's R18d; `RULE` 60's byte's value 2, both
//! columns from version 76, a placeholder), [`SpawnClear::Fighters`]:
//! [`SpawnClear::Geometry`]'s moves, then every fighter that starts inside
//! a box or under a surface (big1's fighter 4, inside `S_BNUCBA` in both
//! originals) on the nearest ground from which its whole take-off is clean
//! ([`crate::fighter_start`]). [`SpawnClear::Geometry`] leaves the
//! fighters as authored: every recording made from version 60 to 75 and
//! `MERCS_FIGHTER_START=authored`.

use crate::mech::MechState;
use crate::mission_runtime::{MissionRuntime, Who};
use crate::movement::Vector3;
use crate::spawn_beside::{
    self, CLEARANCE_MARGIN, Enclosed, MovedBeside, SEARCH_BEARINGS, SEARCH_LIMIT, SEARCH_STEP,
    SpawnPlacement,
};
use crate::support::SUPPORT_BAND;
use mercs_maths::Maths;

/// **Which starts the first step moves, and how far clear.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpawnClear {
    /// R11's: a start inside a building's or a static's box, a metre
    /// beside it. Every recording made before `RULE` version 60.
    #[default]
    Buildings,
    /// R12's: a start inside a box or under a polygon surface the support
    /// would not lift it onto, at the nearest spot clear of every collider,
    /// on its ground.
    Geometry,
    /// R18d's: [`Self::Geometry`], and a fighter that starts inside a box
    /// or under a polygon surface on the nearest ground from which its whole
    /// take-off is clean ([`crate::fighter_start`]). `RULE` 60's byte's
    /// value 2, both columns from version 76 (a placeholder);
    /// `MERCS_FIGHTER_START=authored` is [`Self::Geometry`].
    Fighters,
}

/// How many times the support's band is followed up from a spot's first
/// ground before it is taken: a surface within ten metres of the feet lifts
/// the actor, and another may lie within ten metres of that.
const LIFTS: usize = 8;

/// The polygon colliders a start is judged against: every scenery entry
/// with polygons that no path task moves and that is not gone.
pub(crate) fn surfaces(runtime: &MissionRuntime) -> Vec<usize> {
    let moving: std::collections::BTreeSet<usize> = runtime
        .path_tasks
        .iter()
        .flat_map(|task| task.colliders.iter().map(|collider| collider.scenery))
        .collect();
    (0..runtime.scenery.len())
        .filter(|index| {
            runtime.scenery[*index].polygons.is_some()
                && !moving.contains(index)
                && !runtime.scenery_removed.contains(index)
                && !runtime.released_scenery.contains(index)
        })
        .collect()
}

/// **The lowest face straight over `(x, y, z)`** among `surfaces`: its
/// collider, its height there, and whether it faces up (its winding normal,
/// the one the support's facing test and the swept query read, points up),
/// that is whether the point lies behind it. The support's own plane
/// arithmetic ([`crate::support`]'s polygon height).
pub(crate) fn face_over(
    runtime: &MissionRuntime,
    surfaces: &[usize],
    x: f32,
    y: f32,
    z: f32,
) -> Option<(usize, f32, bool)> {
    let mut best: Option<(usize, f32, bool)> = None;
    for index in surfaces {
        let target = &runtime.scenery[*index];
        if x < target.min.x
            || x > target.max.x
            || z < target.min.z
            || z > target.max.z
            || target.max.y <= y
        {
            continue;
        }
        let Some(range) = target.polygons else {
            continue;
        };
        let start = range.start as usize;
        for polygon in runtime
            .scenery_polygons
            .iter()
            .skip(start)
            .take(range.count as usize)
        {
            let [a, b, c] = polygon;
            let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
            if area.abs() < f32::EPSILON {
                continue;
            }
            let u = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
            let v = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
            let w = 1.0 - u - v;
            if u < 0.0 || v < 0.0 || w < 0.0 {
                continue;
            }
            let height = u * a.y + v * b.y + w * c.y;
            if height <= y || best.is_some_and(|(_, h, _)| h <= height) {
                continue;
            }
            // The support's facing: a face holds an actor up where its
            // plane faces up, `area < 0` in this winding.
            best = Some((*index, height, area < 0.0));
        }
    }
    best
}

/// The point the swept query starts from (as [`crate::spawn_beside`]).
fn query_point(mech: &MechState) -> Vector3 {
    Vector3 {
        y: mech.position.y + (mech.spec.vertical_extent - mech.spec.rest_height),
        ..mech.position
    }
}

/// **Whether `mech` stands under a surface it cannot be lifted onto**: the
/// lowest face over its swept query's start faces up, and lies more than
/// the support's band over the point it asks the support at, and it is not
/// in a hollow it can stand in ([`in_a_hollow`]). The collider and that
/// face's height.
fn under_surface(
    runtime: &MissionRuntime,
    surfaces: &[usize],
    mech: &MechState,
) -> Option<(usize, f32)> {
    let q = query_point(mech);
    let (collider, height, faces_up) = face_over(runtime, surfaces, q.x, q.y, q.z)?;
    let asks = mech.support_query().y;
    (faces_up && height - asks > SUPPORT_BAND && !in_a_hollow(runtime, surfaces, mech, height))
        .then_some((collider, height))
}

/// A face whose plane is steeper than this (its normal's `y` under it,
/// about 75 degrees from level) is a wall, not ground.
pub const WALL_NORMAL_Y: f32 = 0.25;

/// The level rays [`in_a_hollow`] casts: every 45 degrees.
const HOLLOW_BEARINGS: usize = 8;

/// **The first face a level ray from `origin` along `(dx, dz)` meets**
/// among `surfaces`: its distance and its plane normal's `y` (unit).
/// Möller-Trumbore, off the face's first corner.
fn level_ray(
    runtime: &MissionRuntime,
    surfaces: &[usize],
    origin: Vector3,
    (dx, dz): (f32, f32),
) -> Option<(f32, f32)> {
    let mut best: Option<(f32, f32)> = None;
    for index in surfaces {
        let Some(range) = runtime.scenery[*index].polygons else {
            continue;
        };
        for polygon in runtime
            .scenery_polygons
            .iter()
            .skip(range.start as usize)
            .take(range.count as usize)
        {
            let [a, b, c] = *polygon;
            let (e1x, e1y, e1z) = (b.x - a.x, b.y - a.y, b.z - a.z);
            let (e2x, e2y, e2z) = (c.x - a.x, c.y - a.y, c.z - a.z);
            // p = dir x e2, with dir = (dx, 0, dz).
            let (px, py, pz) = (-dz * e2y, dz * e2x - dx * e2z, dx * e2y);
            let det = e1x * px + e1y * py + e1z * pz;
            if det.abs() < 1e-6 {
                continue;
            }
            let (tx, ty, tz) = (origin.x - a.x, origin.y - a.y, origin.z - a.z);
            let u = (tx * px + ty * py + tz * pz) / det;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            // q = t x e1
            let (qx, qy, qz) = (
                ty * e1z - tz * e1y,
                tz * e1x - tx * e1z,
                tx * e1y - ty * e1x,
            );
            let v = (dx * qx + dz * qz) / det;
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            let t = (e2x * qx + e2y * qy + e2z * qz) / det;
            if t <= 0.0 || best.is_some_and(|(d, _)| d <= t) {
                continue;
            }
            // The winding normal (b - a) x (c - a), the support's facing.
            let (nx, ny, nz) = (
                e1y * e2z - e1z * e2y,
                e1z * e2x - e1x * e2z,
                e1x * e2y - e1y * e2x,
            );
            let length = (nx * nx + ny * ny + nz * nz).sqrt().max(f32::MIN_POSITIVE);
            best = Some((t, ny / length));
        }
    }
    best
}

/// **Whether `mech` stands in a hollow it can stand and walk in** (R12's
/// follow-up; the owner on gra3's DL Centurion and Crab, "They are meant to
/// be inside the shipwreck there, yes."), rather than inside solid ground:
/// the surface over it (`roof`) stands more than twice its height over its
/// feet, and the faces the level rays from its swept query's start meet
/// are all walls ([`WALL_NORMAL_Y`]), each further off than its radius and
/// a metre. Inside a hill or a mountain the faces round an actor are the
/// ground's own slopes (gra3's wreck, `TL1WREKB`: walls of normal `y` -0.63
/// to 0.02, 103 to 217 m off, a roof 220 m up; sig3's hill and the other
/// seven: slopes of 0.57 to 0.98).
fn in_a_hollow(runtime: &MissionRuntime, surfaces: &[usize], mech: &MechState, roof: f32) -> bool {
    if roof - mech.position.y <= 2.0 * mech.spec.vertical_extent {
        return false;
    }
    let q = query_point(mech);
    let room = mech.spec.collision_radius.max(0.0) + CLEARANCE_MARGIN;
    let mut met = 0;
    for step in 0..HOLLOW_BEARINGS {
        let angle = (step as f32) * std::f32::consts::TAU / HOLLOW_BEARINGS as f32;
        let (sin, cos) = angle.sine_cosine();
        if let Some((distance, normal_y)) = level_ray(runtime, surfaces, q, (sin, cos)) {
            if normal_y >= WALL_NORMAL_Y || distance <= room {
                return false;
            }
            met += 1;
        }
    }
    met > 0
}

/// **Every start inside geometry** under [`SpawnClear::Geometry`]: R11's
/// boxes ([`spawn_beside::enclosures`]), then every other ground actor and
/// the player under a surface it cannot be lifted onto (its `depth` the
/// height of that surface over its feet). Under
/// [`SpawnClear::Buildings`], R11's alone. [`SpawnClear::Fighters`] reads
/// the ground actors as [`SpawnClear::Geometry`] does (its fighters are
/// [`crate::fighter_start::inside`]'s).
#[must_use]
pub fn enclosures(runtime: &MissionRuntime, rule: SpawnClear) -> Vec<Enclosed> {
    let mut found = spawn_beside::enclosures(runtime);
    if rule == SpawnClear::Buildings {
        return found;
    }
    let surfaces = surfaces(runtime);
    let actors = runtime
        .pilots
        .iter()
        .enumerate()
        .map(|(p, pilot)| (Who::Pilot(p), &pilot.mech))
        .chain(
            runtime
                .ai
                .iter()
                .enumerate()
                .map(|(slot, a)| (Who::Ai(slot), &a.mech)),
        );
    for (slot, mech) in actors {
        if found.iter().any(|f| f.slot == slot) || !spawn_beside::movable(mech) {
            continue;
        }
        // A scripted nuke's invisible anchor (a `DUMBFUCK` "Boom") is where
        // its nuke goes off: never moved (spa3's actor 3 lies in the ice).
        if matches!(slot, Who::Ai(s) if nuke_marker(runtime, s)) {
            continue;
        }
        if let Some((collider, height)) = under_surface(runtime, &surfaces, mech) {
            found.push(Enclosed {
                slot,
                collider,
                depth: height - mech.position.y,
            });
        }
    }
    // The player first, then the AI slots, as R11's.
    found.sort_by_key(|f| f.slot);
    found
}

/// Whether AI slot `slot` is a scripted nuke's anchor
/// ([`MissionRuntime::nuke_markers`], by its actor index).
fn nuke_marker(runtime: &MissionRuntime, slot: usize) -> bool {
    runtime
        .ai
        .get(slot)
        .and_then(|actor| runtime.nuke_markers.get(actor.actor_index))
        .copied()
        .unwrap_or(false)
}

/// **`mech` stood at `(x, z)`**: on the ground the support holds it on
/// there, from its authored height (the settle's surface,
/// [`crate::support::SupportSurface::settling_height`], then up the band
/// while a surface lies within it), at rest.
fn stood_at(runtime: &MissionRuntime, mech: &MechState, x: f32, z: f32) -> (MechState, f32) {
    let mut stood = mech.clone();
    stood.position.x = x;
    stood.position.z = z;
    let mut ground = runtime
        .support
        .settling_height(x, z, stood.support_query().y);
    stood.set_down(ground);
    for _ in 0..LIFTS {
        let lifted = runtime.support.height_at(x, z, stood.support_query().y);
        if lifted <= ground {
            break;
        }
        ground = lifted;
        stood.set_down(ground);
    }
    (stood, ground)
}

/// Whether `stood` is clear there: no box round its body within its radius
/// and a metre, no other ground actor within its reach (R11's test), and no
/// surface over it it is behind.
fn clear(
    runtime: &MissionRuntime,
    boxes: &[usize],
    surfaces: &[usize],
    slot: Who,
    stood: &MechState,
) -> bool {
    if !spawn_beside::clear_at(
        runtime,
        boxes,
        slot,
        stood,
        stood.position.x,
        stood.position.z,
    ) {
        return false;
    }
    let q = query_point(stood);
    !face_over(runtime, surfaces, q.x, q.y, q.z).is_some_and(|(_, _, faces_up)| faces_up)
}

/// **The room in front of a face**: how far a strip as wide as `mech`
/// (its collision radius each side of the line it leaves by) runs out from
/// the face at `from` along `(dx, dz)` before it meets a box that stands
/// round its body; `None` when nothing does within [`SEARCH_LIMIT`].
fn room_ahead(
    runtime: &MissionRuntime,
    boxes: &[usize],
    mech: &MechState,
    from: (f32, f32),
    (dx, dz): (f32, f32),
) -> Option<f32> {
    let half = mech.spec.collision_radius.max(0.0);
    let feet = mech.position.y;
    let top = query_point(mech).y.max(feet + mech.spec.vertical_extent);
    boxes
        .iter()
        .filter_map(|index| {
            let t = &runtime.scenery[*index];
            if t.max.y <= feet + 50.0 || t.min.y >= top {
                return None;
            }
            // Along x (an east or west face) the strip spans z, and so on.
            let (near, far, lo, hi, across) = if dx != 0.0 {
                let (near, far) = if dx > 0.0 {
                    (t.min.x - from.0, t.max.x - from.0)
                } else {
                    (from.0 - t.max.x, from.0 - t.min.x)
                };
                (near, far, t.min.z, t.max.z, from.1)
            } else {
                let (near, far) = if dz > 0.0 {
                    (t.min.z - from.1, t.max.z - from.1)
                } else {
                    (from.1 - t.max.z, from.1 - t.min.z)
                };
                (near, far, t.min.x, t.max.x, from.0)
            };
            (far > 0.0 && hi > across - half && lo < across + half).then_some(near.max(0.0))
        })
        .min_by(f32::total_cmp)
        .filter(|run| *run <= SEARCH_LIMIT)
}

/// **How far out into the road a start beside a building stands**: the
/// middle of the room in front of the face it leaves by, so it has the
/// road to drive away in (bet3's Rebel Panther, the owner's "lets perhaps
/// place it out on a main road"), no nearer the face than R11's radius and
/// a metre and no further than [`ROAD_MIDDLE_LIMIT`] (an open face, or a
/// square wider than a road, keeps a road's half-width).
fn out_into_the_road(off: f32, room: Option<f32>) -> f32 {
    room.map_or(ROAD_MIDDLE_LIMIT, |room| room / 2.0)
        .min(ROAD_MIDDLE_LIMIT)
        .max(off)
}

/// The furthest a start beside a building stands from its face: 30 m, half
/// of bet3's main road (63.5 m between the Panther's building and the next
/// one north).
pub const ROAD_MIDDLE_LIMIT: f32 = 3_000.0;

/// **The nearest clear spot for `mech`**, stood on its ground there: for a
/// start in a box, its four side faces, nearest first (R11's order), each
/// straight out into the middle of the room in front of it
/// ([`out_into_the_road`]); then, and for a start under a surface, rings
/// round its start every [`SEARCH_STEP`] out to [`SEARCH_LIMIT`],
/// [`SEARCH_BEARINGS`] bearings each.
fn spot(
    runtime: &MissionRuntime,
    boxes: &[usize],
    surfaces: &[usize],
    found: &Enclosed,
    mech: &MechState,
) -> Option<(MechState, f32)> {
    let (x, z) = (mech.position.x, mech.position.z);
    let mut ring = SEARCH_STEP;
    if runtime.scenery[found.collider].polygons.is_none() {
        let target = &runtime.scenery[found.collider];
        let off = mech.spec.collision_radius.max(0.0) + CLEARANCE_MARGIN;
        // Each face: the point on it straight out from the start, and the
        // way out.
        let mut faces = [
            ((target.min.x, z), (-1.0, 0.0)),
            ((target.max.x, z), (1.0, 0.0)),
            ((x, target.min.z), (0.0, -1.0)),
            ((x, target.max.z), (0.0, 1.0)),
        ];
        let distance = |p: &(f32, f32)| (p.0 - x).hypotenuse(p.1 - z);
        faces.sort_by(|a, b| distance(&a.0).total_cmp(&distance(&b.0)));
        for (face, (dx, dz)) in &faces {
            let room = room_ahead(runtime, boxes, mech, *face, (*dx, *dz));
            // The road's middle first, then back toward the face a metre at
            // a time while something else stands there, to R11's metre.
            let mut out = out_into_the_road(off, room);
            loop {
                let stood = stood_at(runtime, mech, face.0 + dx * out, face.1 + dz * out);
                if clear(runtime, boxes, surfaces, found.slot, &stood.0) {
                    return Some(stood);
                }
                if out <= off {
                    break;
                }
                out = (out - SEARCH_STEP).max(off);
            }
        }
        ring = distance(&faces[0].0) + off;
    }
    while ring <= SEARCH_LIMIT {
        for step in 0..SEARCH_BEARINGS {
            let angle = (step as f32) * std::f32::consts::TAU / SEARCH_BEARINGS as f32;
            let (sin, cos) = angle.sine_cosine();
            let stood = stood_at(runtime, mech, x + ring * sin, z + ring * cos);
            if clear(runtime, boxes, surfaces, found.slot, &stood.0) {
                return Some(stood);
            }
        }
        ring += SEARCH_STEP;
    }
    None
}

/// **Move every start inside geometry clear of it** under
/// [`SpawnPlacement::Beside`]: R11's [`spawn_beside::place`] under
/// [`SpawnClear::Buildings`], this module's under [`SpawnClear::Geometry`];
/// nothing under [`SpawnPlacement::Authored`]. What it moved, the player
/// first. Under `Geometry` the height is the ground the support holds it on
/// there (the settle, next, leaves it); its heading is as authored. Under
/// [`SpawnClear::Fighters`], then, every fighter that starts inside scenery
/// on the nearest ground it takes off from cleanly
/// ([`crate::fighter_start::place`]), listed after the ground actors.
///
/// Run once, on the first step, before the settle, with the runtime's
/// placement and `rule`.
pub fn place(
    runtime: &mut MissionRuntime,
    placement: SpawnPlacement,
    rule: SpawnClear,
) -> Vec<MovedBeside> {
    if placement != SpawnPlacement::Beside {
        return Vec::new();
    }
    if rule == SpawnClear::Buildings {
        return spawn_beside::place(runtime, placement);
    }
    let boxes = spawn_beside::boxes(runtime);
    let surfaces = surfaces(runtime);
    let mut moved = Vec::new();
    for found in enclosures(runtime, SpawnClear::Geometry) {
        let mech = match found.slot {
            Who::Pilot(p) => &runtime.pilots[p].mech,
            Who::Ai(slot) => &runtime.ai[slot].mech,
        };
        let from = mech.position;
        let stood = spot(runtime, &boxes, &surfaces, &found, mech);
        let to = stood.as_ref().map(|(s, _)| s.position);
        if let Some((stood, ground)) = stood {
            let mech = match found.slot {
                Who::Pilot(p) => &mut runtime.pilots[p].mech,
                Who::Ai(slot) => &mut runtime.ai[slot].mech,
            };
            mech.position.x = stood.position.x;
            mech.position.z = stood.position.z;
            mech.set_down(ground);
        }
        moved.push(MovedBeside {
            slot: found.slot,
            collider: found.collider,
            depth: found.depth,
            from,
            to,
        });
    }
    if rule == SpawnClear::Fighters {
        moved.extend(crate::fighter_start::place(runtime));
    }
    moved
}
