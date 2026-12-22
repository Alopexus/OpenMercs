//! **A spawn inside a building starts beside it** (wave 5's R11; the
//! owner's Q10 of stage 9, on bet4's Armored Scout and SRM Carrier, which
//! start inside two buildings and are pushed out through a wall when they
//! first move: "Start beside them under enhanced.").
//!
//! **What both builds do.** The group placement writes the marker's position
//! and asks nothing of the world (16-bit `0x1002A44B`, whose only callees are
//! the slot, the position store and two more, `0x1002A57C`, `0x1005A79B`,
//! `0x1005AACC`, `0x1005AF3D`; 8-bit `0x1001DFE0`, read for G10's
//! [`crate::spawn_drop`]): no collider is tested, so an actor authored inside
//! a building stands inside it. Its first step's swept world query then
//! begins inside the box, which reports no entry face, and the response
//! builds a normal from the box's centre to the contact
//! ([`crate::collision::classic_contact_normal_from_centre`]) and takes the
//! clipped length at face value, so the actor leaves the box through
//! whichever wall faces away from the centre.
//!
//! **Enhanced's departure** (`Rules::spawn_placement`, `RULE` version 54, a
//! placeholder): [`SpawnPlacement::Beside`] moves every ground actor (and the
//! player) whose start lies inside a building's or a static's box, before
//! its first update, to the nearest clear spot beside that box, facing as
//! authored; [`crate::spawn_drop`]'s settle then sets it on the ground there.
//! "Inside" is exactly the condition the swept query meets: the point the
//! query starts from (the actor's position lifted by its clearance, as
//! `MissionRuntime::sweep_world` lifts it) strictly inside a box collider
//! (`Target::polygons` `None`: a kind-0 or kind-1 box, where the box is the
//! volume) that no path task moves. [`SpawnPlacement::Authored`] leaves every
//! actor where its marker put it: Classic's column, the original's, every
//! recording made before the version and `MERCS_SPAWN_PLACEMENT=authored`.

use crate::mech::MechState;
use crate::mission_runtime::{MissionRuntime, Who};
use crate::movement::Vector3;
use crate::projectiles::Target;
use mercs_maths::Maths;

/// **Where an actor authored inside a building starts.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpawnPlacement {
    /// Both builds': where its marker put it, inside the building if that is
    /// where it is; pushed out through a wall when it first moves.
    #[default]
    Authored,
    /// Enhanced's: at the nearest clear spot beside the building.
    Beside,
}

/// How far clear of a box, past the actor's own collision radius, a spot
/// beside it lies: one metre.
pub const CLEARANCE_MARGIN: f32 = 100.0;

/// How far from its start a spot is looked for when no face of the box it
/// starts in is clear: 300 m.
pub const SEARCH_LIMIT: f32 = 30_000.0;

/// The rings that search step out by: one metre.
pub const SEARCH_STEP: f32 = 100.0;

/// The bearings each ring is looked at by: every five degrees.
pub const SEARCH_BEARINGS: usize = 72;

/// How far under the query point a box's top may stand before it counts as
/// underfoot, not round the actor: half a metre over its feet.
const UNDERFOOT: f32 = 50.0;

/// **An actor whose start lies inside a box** (the census's row).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Enclosed {
    /// Whose start it is: a pilot's or an AI actor's.
    pub slot: Who,
    /// The scenery index of the box it starts in.
    pub collider: usize,
    /// How far inside, in plan: from the query point to the box's nearest
    /// side face, world units.
    pub depth: f32,
}

/// **An actor moved beside its building** at the start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovedBeside {
    pub slot: Who,
    pub collider: usize,
    pub depth: f32,
    pub from: Vector3,
    /// Where it was put, before the settle sets its height; `None` when no
    /// clear spot lay within [`SEARCH_LIMIT`] (it is left where it was).
    pub to: Option<Vector3>,
}

impl MovedBeside {
    /// How far it was moved, in plan, world units.
    #[must_use]
    pub fn distance(&self) -> f32 {
        self.to.map_or(0.0, |to| {
            (to.x - self.from.x).hypotenuse(to.z - self.from.z)
        })
    }
}

/// The height the swept world query starts from: the actor's position
/// lifted by its clearance (`MissionRuntime::sweep_world`).
fn query_height(mech: &MechState) -> f32 {
    mech.position.y + (mech.spec.vertical_extent - mech.spec.rest_height)
}

/// Whether `mech` is one the start may move: one the settle would set down
/// ([`crate::spawn_drop::is_ground_actor`]), living.
pub(crate) fn movable(mech: &MechState) -> bool {
    crate::spawn_drop::is_ground_actor(mech) && !mech.destroyed
}

/// The box colliders a start is judged against: every scenery entry whose
/// box is its volume, and that no path task moves.
pub fn boxes(runtime: &MissionRuntime) -> Vec<usize> {
    let moving: std::collections::BTreeSet<usize> = runtime
        .path_tasks
        .iter()
        .flat_map(|task| task.colliders.iter().map(|collider| collider.scenery))
        .collect();
    (0..runtime.scenery.len())
        .filter(|index| {
            runtime.scenery[*index].polygons.is_none()
                && !moving.contains(index)
                && !runtime.scenery_removed.contains(index)
                && !runtime.released_scenery.contains(index)
        })
        .collect()
}

/// How far inside `target` the point lies, in plan, if it lies strictly
/// inside it.
fn depth_inside(target: &Target, x: f32, y: f32, z: f32) -> Option<f32> {
    let inside = x > target.min.x
        && x < target.max.x
        && y > target.min.y
        && y < target.max.y
        && z > target.min.z
        && z < target.max.z;
    inside.then(|| {
        (x - target.min.x)
            .min(target.max.x - x)
            .min(z - target.min.z)
            .min(target.max.z - z)
    })
}

/// The box `mech`'s start lies inside, the deepest where it is in several.
fn enclosure(runtime: &MissionRuntime, boxes: &[usize], mech: &MechState) -> Option<(usize, f32)> {
    let y = query_height(mech);
    boxes
        .iter()
        .filter_map(|index| {
            depth_inside(
                &runtime.scenery[*index],
                mech.position.x,
                y,
                mech.position.z,
            )
            .map(|depth| (*index, depth))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// **Every actor whose start lies inside a box**, the player first, then the
/// AI slots: the census, whatever the rule.
#[must_use]
pub fn enclosures(runtime: &MissionRuntime) -> Vec<Enclosed> {
    let boxes = boxes(runtime);
    let mut found = Vec::new();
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
        if !movable(mech) {
            continue;
        }
        if let Some((collider, depth)) = enclosure(runtime, &boxes, mech) {
            found.push(Enclosed {
                slot,
                collider,
                depth,
            });
        }
    }
    found
}

/// Whether `mech` could stand with its centre at `(x, z)`: no box round its
/// body within its radius and [`CLEARANCE_MARGIN`] (a box wholly under its
/// feet is ground, not an obstacle), and no other ground actor's radius
/// within its own.
pub(crate) fn clear_at(
    runtime: &MissionRuntime,
    boxes: &[usize],
    slot: Who,
    mech: &MechState,
    x: f32,
    z: f32,
) -> bool {
    let radius = mech.spec.collision_radius.max(0.0) + CLEARANCE_MARGIN;
    let feet = mech.position.y;
    let top = query_height(mech).max(feet + mech.spec.vertical_extent);
    let box_clear = boxes.iter().all(|index| {
        let target = &runtime.scenery[*index];
        if target.max.y <= feet + UNDERFOOT || target.min.y >= top {
            return true;
        }
        let dx = (target.min.x - x).max(x - target.max.x).max(0.0);
        let dz = (target.min.z - z).max(z - target.max.z).max(0.0);
        dx * dx + dz * dz >= radius * radius
    });
    if !box_clear {
        return false;
    }
    let others = runtime
        .pilots
        .iter()
        .enumerate()
        .map(|(p, pilot)| (Who::Pilot(p), &pilot.mech))
        .chain(
            runtime
                .ai
                .iter()
                .enumerate()
                .map(|(s, a)| (Who::Ai(s), &a.mech)),
        );
    others
        .filter(|(other, _)| *other != slot)
        .filter(|(_, other)| movable(other))
        .all(|(_, other)| {
            let reach = radius + other.spec.collision_radius.max(0.0);
            (other.position.x - x).hypotenuse(other.position.z - z) >= reach
        })
}

/// **The nearest clear spot beside `collider`** for `mech`: the box's four
/// side faces pushed out by its radius and [`CLEARANCE_MARGIN`], straight
/// out from where it stands, nearest first; where none is clear (a city's
/// next building, another actor), rings round its start every
/// [`SEARCH_STEP`] out to [`SEARCH_LIMIT`], [`SEARCH_BEARINGS`] bearings each,
/// beginning at the nearest face's distance.
fn spot_beside(
    runtime: &MissionRuntime,
    boxes: &[usize],
    slot: Who,
    mech: &MechState,
    collider: usize,
) -> Option<(f32, f32)> {
    let target = &runtime.scenery[collider];
    let off = mech.spec.collision_radius.max(0.0) + CLEARANCE_MARGIN;
    let (x, z) = (mech.position.x, mech.position.z);
    let mut faces = [
        (target.min.x - off, z),
        (target.max.x + off, z),
        (x, target.min.z - off),
        (x, target.max.z + off),
    ];
    let distance = |p: &(f32, f32)| (p.0 - x).hypotenuse(p.1 - z);
    faces.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
    if let Some(face) = faces
        .iter()
        .find(|p| clear_at(runtime, boxes, slot, mech, p.0, p.1))
    {
        return Some(*face);
    }
    let mut ring = distance(&faces[0]);
    while ring <= SEARCH_LIMIT {
        for step in 0..SEARCH_BEARINGS {
            let angle = (step as f32) * std::f32::consts::TAU / SEARCH_BEARINGS as f32;
            let (sin, cos) = angle.sine_cosine();
            let (px, pz) = (x + ring * sin, z + ring * cos);
            if clear_at(runtime, boxes, slot, mech, px, pz) {
                return Some((px, pz));
            }
        }
        ring += SEARCH_STEP;
    }
    None
}

/// **Move every actor that starts inside a box beside it** under
/// [`SpawnPlacement::Beside`]; nothing under [`SpawnPlacement::Authored`].
/// What it moved, in order: the player first, then the AI slots. Its height
/// is left for [`crate::spawn_drop::settle`], which runs next; its heading is
/// as authored.
///
/// Run once, on the first step, before the settle.
pub fn place(runtime: &mut MissionRuntime, rule: SpawnPlacement) -> Vec<MovedBeside> {
    if rule != SpawnPlacement::Beside {
        return Vec::new();
    }
    let boxes = boxes(runtime);
    let mut moved = Vec::new();
    for found in enclosures(runtime) {
        let mech = match found.slot {
            Who::Pilot(p) => &runtime.pilots[p].mech,
            Who::Ai(slot) => &runtime.ai[slot].mech,
        };
        let from = mech.position;
        let to = spot_beside(runtime, &boxes, found.slot, mech, found.collider)
            .map(|(x, z)| Vector3 { x, y: from.y, z });
        if let Some(to) = to {
            let mech = match found.slot {
                Who::Pilot(p) => &mut runtime.pilots[p].mech,
                Who::Ai(slot) => &mut runtime.ai[slot].mech,
            };
            mech.position = to;
        }
        moved.push(MovedBeside {
            slot: found.slot,
            collider: found.collider,
            depth: found.depth,
            from,
            to,
        });
    }
    moved
}
