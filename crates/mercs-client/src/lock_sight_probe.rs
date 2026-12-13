//! **`MERCS_SELFTEST_LOCK_SIGHT`: the missile lock's sight line on a real
//! map**, a self-test instrument (ADR 0051's sight-line section).
//!
//! With `MERCS_SELFTEST_LOCK` holding a hostile, the hostile is moved onto a
//! spot straight down the player's aim and pinned there every frame:
//! `behind`, the middle of the first run of spots from 40 m out whose sight
//! line a tile of the ground relief blocks; `sheet`, of spots an archive or
//! remade sheet blocks (a collider with polygons and no static behind it);
//! `building`, of spots a static's collider blocks; `open`, the first spot
//! from 100 m out whose line is clear. The player's Mech is turned 10 degrees at a time, from 10
//! degrees round (the self-test checks that it turned), until its aim finds
//! one. Each second the lock's state and what its sight line found are
//! printed, so a run
//! shows the lock refused behind the ground and taken in the open, and with
//! `MERCS_LOCK_SIGHT=classic` the control: the lock made through the ground.
//!
//! Hold the Mech still for it (`MERCS_SELFTEST_HELD=0,0,0,0`), or it walks
//! the line away. Nothing here runs without the variable.
//!
//! **`MERCS_SELFTEST_LOCK_SIGHT_BEACON=1`** (wave 5's F6) plants a NARC
//! beacon on the pinned hostile, as a NARC hit does, so the run shows the
//! beacon's lock held behind the ground at once (the owner's Q15).

use mercs_sim::ai::{TargetFamily, TargetHandle};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::mission_runtime::lock_sight::SightBlock;
use mercs_sim::movement::Vector3;

/// Which spot the probe looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Behind,
    Sheet,
    Building,
    Open,
}

/// The probe: what it looks for, and once found, where it pinned what.
#[derive(Debug, Default)]
pub struct Probe {
    wanted: Option<Spot>,
    pinned: Option<(TargetHandle, Vector3, f32)>,
    searched: bool,
    /// Plant a beacon on the pinned hostile.
    beacon: bool,
}

impl Probe {
    /// From `MERCS_SELFTEST_LOCK_SIGHT=behind|sheet|building|open`; idle
    /// without it.
    pub fn from_env() -> Self {
        let wanted = std::env::var("MERCS_SELFTEST_LOCK_SIGHT")
            .ok()
            .and_then(|v| match v.trim().to_ascii_lowercase().as_str() {
                "behind" => Some(Spot::Behind),
                "sheet" => Some(Spot::Sheet),
                "building" => Some(Spot::Building),
                "open" => Some(Spot::Open),
                _ => None,
            });
        let beacon =
            std::env::var("MERCS_SELFTEST_LOCK_SIGHT_BEACON").is_ok_and(|v| v.trim() == "1");
        Self {
            wanted,
            beacon,
            ..Self::default()
        }
    }

    /// One self-test frame: find and pin the spot once a hostile is held,
    /// keep it pinned, and print the lock once a second.
    pub fn frame(&mut self, runtime: &mut MissionRuntime) {
        let Some(wanted) = self.wanted else {
            return;
        };
        let Some(handle) = runtime.pilots[0].lock else {
            return;
        };
        if handle.family() != Some(TargetFamily::Actor) {
            return;
        }
        if !self.searched {
            self.searched = true;
            self.pinned = search(runtime, handle, wanted);
            match self.pinned {
                Some((_, at, heading)) => {
                    let me = runtime.pilots[0].mech.position;
                    let range = ((at.x - me.x).powi(2) + (at.z - me.z).powi(2)).sqrt();
                    let cost = runtime.lock_sight_cost(handle);
                    let blocked = runtime.lock_sight_blocked(0, handle);
                    println!(
                        "lock sight probe: {wanted:?} spot at ({:.0}, {:.0}, {:.0}), {:.0} m down a heading of {heading:.0}, sight {}; one check's cost (candidates, admitted, triangles) {cost:?}; scenery {} colliders, relief (tiles built, ensured, with a target, triangles) {:?}",
                        at.x,
                        at.y,
                        at.z,
                        range / 100.0,
                        describe(runtime, blocked),
                        runtime.scenery.len(),
                        runtime.relief_census(),
                    );
                }
                None => println!("lock sight probe: no {wanted:?} spot found on any heading"),
            }
        }
        let Some((pinned, at, heading)) = self.pinned else {
            return;
        };
        if pinned != handle {
            return;
        }
        runtime.pilots[0].mech.heading_degrees = heading;
        runtime.place_actor(handle, at);
        let beaconed = self.beacon && plant_beacon(runtime, handle);
        if runtime.tick % 181 < 3 {
            let lock = runtime.pilots[0].missile_lock;
            let sight = runtime.pilots[0].lock_sight;
            println!(
                "lock sight probe: tick {} beacon {beaconed} dwell {} acquiring {} in-cone {} locked {} | sight asked {} refused {} last {} | a check now (candidates, admitted, triangles) {:?} of {} colliders",
                runtime.tick,
                lock.dwell_ticks,
                lock.acquiring,
                lock.in_cone,
                lock.locked,
                sight.asked,
                sight.refused,
                describe(runtime, sight.blocked),
                runtime.lock_sight_cost(handle),
                runtime.scenery.len(),
            );
        }
    }
}

/// Plant a beacon on the AI Mech behind `handle`, as a NARC hit does;
/// whether there was one to plant it on.
fn plant_beacon(runtime: &mut MissionRuntime, handle: TargetHandle) -> bool {
    let Some(index) = runtime
        .ai
        .iter()
        .position(|actor| runtime.actor_handles.get(actor.actor_index) == Some(&Some(handle)))
    else {
        return false;
    };
    runtime.ai[index].mech.beacon = true;
    true
}

/// What blocked a line, in words.
fn describe(runtime: &MissionRuntime, blocked: Option<SightBlock>) -> String {
    match blocked {
        None => "clear".to_owned(),
        Some(SightBlock::Floor) => "blocked by the floor plane".to_owned(),
        Some(SightBlock::Scenery(index)) => {
            let relief = runtime
                .relief
                .as_ref()
                .is_some_and(|relief| relief.is_relief(index));
            let kind = if relief {
                "a relief tile"
            } else if runtime
                .scenery_statics
                .get(index)
                .copied()
                .flatten()
                .is_some()
            {
                "a static's collider"
            } else if runtime
                .scenery
                .get(index)
                .is_some_and(|c| c.polygons.is_some())
            {
                "a sheet"
            } else {
                "a box collider"
            };
            format!("blocked by {kind} (scenery {index})")
        }
    }
}

/// The ground under `(x, z)`: the highest surface below a kilometre.
fn ground(runtime: &MissionRuntime, x: f32, z: f32) -> f32 {
    runtime.support.height_below(x, z, 100_000.0)
}

/// Find the wanted spot down the aim, turning the Mech until one is found.
fn search(
    runtime: &mut MissionRuntime,
    handle: TargetHandle,
    wanted: Spot,
) -> Option<(TargetHandle, Vector3, f32)> {
    let start = runtime.pilots[0].mech.heading_degrees;
    let me = runtime.pilots[0].mech.position;
    let from = match wanted {
        Spot::Open => 10_000,
        _ => 4_000,
    };
    // From one step round, so the self-test's own check that the Mech
    // turned holds even where the first heading would do.
    for turn in 1..=36 {
        #[allow(clippy::cast_precision_loss)]
        let heading = (start + 10.0 * turn as f32).rem_euclid(360.0);
        runtime.pilots[0].mech.heading_degrees = heading;
        let aim = runtime.pilots[0].mech.aim_direction();
        let flat = (aim.x * aim.x + aim.z * aim.z).sqrt().max(1e-6);
        let (dx, dz) = (aim.x / flat, aim.z / flat);
        // **A blocked spot is the middle of the first run of them**, not its
        // first: the first is where the target's centre has just gone under
        // the crest, with its head still in sight.
        let mut run: Vec<Vector3> = Vec::new();
        for d in (from..=60_000).step_by(200) {
            #[allow(clippy::cast_precision_loss)]
            let d = d as f32;
            let (x, z) = (me.x + dx * d, me.z + dz * d);
            let at = Vector3 {
                x,
                y: ground(runtime, x, z),
                z,
            };
            runtime.place_actor(handle, at);
            let blocked = runtime.lock_sight_blocked(0, handle);
            let found = match (wanted, blocked) {
                (Spot::Open, None) => true,
                (Spot::Behind | Spot::Sheet | Spot::Building, Some(SightBlock::Scenery(index))) => {
                    let relief = runtime
                        .relief
                        .as_ref()
                        .is_some_and(|relief| relief.is_relief(index));
                    let registered = runtime
                        .scenery_statics
                        .get(index)
                        .copied()
                        .flatten()
                        .is_some();
                    let sheet = runtime
                        .scenery
                        .get(index)
                        .is_some_and(|collider| collider.polygons.is_some());
                    match wanted {
                        Spot::Behind => relief,
                        Spot::Sheet => !relief && !registered && sheet,
                        _ => registered,
                    }
                }
                _ => false,
            };
            if found && wanted == Spot::Open {
                return Some((handle, at, heading));
            }
            if found {
                run.push(at);
            } else if !run.is_empty() {
                break;
            }
        }
        if !run.is_empty() {
            let at = run[run.len() / 2];
            runtime.place_actor(handle, at);
            return Some((handle, at, heading));
        }
    }
    runtime.pilots[0].mech.heading_degrees = start;
    None
}
