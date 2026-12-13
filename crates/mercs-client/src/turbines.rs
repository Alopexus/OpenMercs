//! **The wind turbines turn** (W8; the owner's flight note on stage 2b's
//! Q12: "the large turbines which are supposed to be spinning before they
//! are destroyed are currently not animated").
//!
//! `iva1scn1`'s three turbines (`iva1are1`, `S_BWNDML` "Wind Power", each
//! with two "Blade" statics hung from it, `S_BFBLAD` and `S_BRBLAD`) are
//! turned by the mission's **spin tasks**, `TSK\0` of type 0, the only six
//! in the archive: each turns one blade about its own `z` axis, 90 or 120
//! degrees a second (one, by a missing comma, 1,201). This client ran no
//! type 0 task, so they stood still. Read in both builds and recovered:
//! `mercs_formats::spin_task` (the text), `mercs_sim::spin_motion` (the
//! turn), and here the drawing; `docs/behavior/spin-tasks.md`.
//!
//! **Both presets**, being the original's own behaviour;
//! `MERCS_TURBINES=off` stands them still, the control.
//!
//! **Blade 26 turns at 120 degrees a second** (W9, the owner's Q7 of stage
//! 3: "lets correct it"), in both presets: its task is authored without its
//! last comma, which both builds read as 1,201 degrees a second. A data
//! correction, `mercs_app::spin_tasks::corrections`; `MERCS_SPIN_TASKS=
//! authored` turns it as authored.
//!
//! **What stops a blade**: its object's removal, which ends every task on
//! its list (`0x1005F301` → `0x1005F1F2`; a spin task's destroy arm does
//! nothing, so the blade keeps the angle it had). A blade is removed when
//! it is shot down, or with the turbine it hangs from (a registered child,
//! `0x1005F52B`); either way its standing faces are no longer drawn and
//! its wreck is, so a stopped blade is never seen turning.
//!
//! **Drawn only; nothing here reaches the simulation.** The blade's
//! collider stays where the world baked it, and a blade's wreck is thrown
//! from the angle the world baked, not the angle it had turned to (the
//! reveal copies the standing node's matrix, `0x1005F301`); both would
//! move the simulation, and are put to the owner rather than changed.

use std::ops::Range;

use mercs_app::world::MissionWorld;
use mercs_assets::mission_runtime::PlacedStatic;
use mercs_formats::spin_task;
use mercs_render::math::Vec3;
use mercs_sim::ai::TargetHandle;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::path_motion::Rigid;
use mercs_sim::sensors::ContactFlags;

/// `MERCS_TURBINES`: `off` stands the blades still.
pub const LEVER: &str = "MERCS_TURBINES";

/// Whether the blades turn: yes unless `MERCS_TURBINES=off`.
#[must_use]
pub fn wanted() -> bool {
    !std::env::var(LEVER).is_ok_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "none" | "false"
        )
    })
}

/// One node a spin task turns.
pub struct Blade {
    /// The resource, upper-cased, and the node's authored key.
    pub resource: String,
    pub key: i16,
    /// The task as turned: as read, or as corrected.
    pub task: spin_task::SpinTask,
    /// Why the task was corrected, where it was.
    pub corrected: Option<&'static str>,
    /// The static object it is, if one: its removal stops it.
    pub handle: Option<TargetHandle>,
    /// The frame the world baked it in.
    frame: Rigid,
    /// Its subtree's faces in the world, and the sphere round them.
    pub ranges: Vec<Range<usize>>,
    centre: Vec3,
    radius: f32,
}

/// One blade's draw this frame: its faces, the carry that turns them, and
/// the sphere it is culled on, carried.
pub struct Turning<'a> {
    pub ranges: &'a [Range<usize>],
    pub carried: Rigid,
    pub centre: Vec3,
    pub radius: f32,
}

/// **A mission's turning nodes.**
#[derive(Default)]
pub struct Turbines {
    pub blades: Vec<Blade>,
    /// Spin tasks whose node the world does not place.
    pub unbound: usize,
    pub enabled: bool,
}

impl Turbines {
    /// **Every spin task in the mission's closure**, bound to the node its
    /// resource places (the authored key, as the loader finds it), the
    /// faces hanging from it, and the static it is.
    #[must_use]
    pub fn for_mission(
        closure: &mercs_assets::mission_runtime::Closure,
        world: &MissionWorld,
        statics: &[PlacedStatic],
    ) -> Self {
        let mut turbines = Self {
            enabled: wanted(),
            ..Self::default()
        };
        let correct = mercs_app::spin_tasks::corrections_wanted();
        for (name, content) in closure {
            let resource = name.to_ascii_uppercase();
            for (_, read) in mercs_app::spin_tasks::spin_tasks_of(content) {
                let (task, corrected) = if correct {
                    mercs_app::spin_tasks::corrected(&resource, read)
                } else {
                    (read, None)
                };
                let Ok(key) = i16::try_from(task.node_key) else {
                    turbines.unbound += 1;
                    continue;
                };
                let Some(frame) = world
                    .placement_frames
                    .get(&(resource.clone(), key))
                    .copied()
                else {
                    turbines.unbound += 1;
                    continue;
                };
                let ranges = crate::subtree_faces(world, &resource, key);
                let corners = || {
                    ranges.iter().flat_map(|range| {
                        world.faces[range.clone()].iter().flat_map(|face| {
                            face.positions[..face.corners]
                                .iter()
                                .map(|p| [p.x, p.y, p.z])
                        })
                    })
                };
                let (centre, radius) = mercs_sim::path_motion::measured_volume(corners()).map_or(
                    (Vec3::new(0.0, 0.0, 0.0), 0.0),
                    |volume| {
                        let c = volume.centre;
                        (Vec3::new(c[0], c[1], c[2]), volume.radius)
                    },
                );
                let handle = statics
                    .iter()
                    .find(|placed| placed.resource == resource && placed.placement_key == key)
                    .map(|placed| placed.handle);
                turbines.blades.push(Blade {
                    resource: resource.clone(),
                    key,
                    task,
                    corrected,
                    handle,
                    frame,
                    ranges,
                    centre,
                    radius,
                });
            }
        }
        turbines
    }

    /// The line a mission logs, where it has any.
    #[must_use]
    pub fn describe(&self, scene: &str) -> Option<String> {
        if self.blades.is_empty() && self.unbound == 0 {
            return None;
        }
        let rows: Vec<String> = self
            .blades
            .iter()
            .map(|blade| {
                format!(
                    "{}#{} {:?} degrees a {} s{}{}{}",
                    blade.resource,
                    blade.key,
                    blade.task.degrees,
                    blade.task.ticks_per_period() / spin_task::TICKS_PER_SECOND,
                    if blade.task.period_seconds.is_none() {
                        " (no period authored: a second)"
                    } else {
                        ""
                    },
                    blade.corrected.map_or(String::new(), |why| format!(
                        " (corrected: {why}; {}=authored for the archive's)",
                        mercs_app::spin_tasks::AUTHORED_LEVER
                    )),
                    if blade.handle.is_some() {
                        ""
                    } else {
                        ", no static"
                    }
                )
            })
            .collect();
        Some(format!(
            "turbines: {scene}: {} spin tasks{}{}: {}",
            self.blades.len(),
            if self.unbound > 0 {
                format!(", {} on no node", self.unbound)
            } else {
                String::new()
            },
            if self.enabled {
                format!(" turning ({LEVER}=off to stand them still)")
            } else {
                format!(" standing still ({LEVER}=off)")
            },
            rows.join("; ")
        ))
    }

    /// **Each standing blade's draw at the runtime's tick**: none when the
    /// lever stands them still, and none for a blade whose object is
    /// destroyed (its faces are hidden and its wreck drawn).
    pub fn turning<'a>(&'a self, runtime: &MissionRuntime) -> impl Iterator<Item = Turning<'a>> {
        let tick = i64::from(runtime.tick.max(0));
        self.blades
            .iter()
            .filter(move |_| self.enabled)
            .filter(move |blade| {
                !blade.handle.is_some_and(|handle| {
                    runtime
                        .world
                        .flags(handle)
                        .is_some_and(|flags| flags.contains(ContactFlags::DESTRUCTION_B))
                })
            })
            .map(move |blade| {
                let angles = mercs_sim::spin_motion::classic_spin_degrees(
                    blade.task.degrees,
                    blade.task.ticks_per_period(),
                    tick,
                );
                let carried = mercs_sim::spin_motion::spin_carry(&blade.frame, angles);
                let [x, y, z] = carried.apply([
                    f64::from(blade.centre.x),
                    f64::from(blade.centre.y),
                    f64::from(blade.centre.z),
                ]);
                Turning {
                    ranges: &blade.ranges,
                    carried,
                    centre: Vec3::new(x as f32, y as f32, z as f32),
                    radius: blade.radius,
                }
            })
    }

    /// The carry of the standing blade whose faces include `face`, if one
    /// turns it now.
    #[must_use]
    pub fn carry_of(&self, runtime: &MissionRuntime, face: usize) -> Option<Rigid> {
        self.turning(runtime)
            .find(|turning| turning.ranges.iter().any(|r| r.contains(&face)))
            .map(|turning| turning.carried)
    }
}

#[cfg(all(test, feature = "instruments"))]
mod review;
