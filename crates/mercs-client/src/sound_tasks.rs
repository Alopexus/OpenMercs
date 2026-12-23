//! **The mission's sound tasks, played** (S8): the looping sounds a
//! mission's resources start at their nodes — the fire cards' `mecfire1`
//! crackle on `lut4` and `mcc1`, the rain that circles the listener on
//! `wol1`, `wol2` and `wol4`, the jungle on `wol3` and `wol5`, the jets
//! taxiing and the DropShips' engines on their paths, a helicopter's rotor
//! on its actor.
//!
//! **A recovery, in both presets**: the original's rules as both builds run
//! them (`mercs_audio::emitter`), bound to the world as the loader binds
//! them (`mercs_app::sound_tasks`), and heard from the camera, as the
//! original hears them (its camera record `[0x1009E90C]`): the cockpit's eye,
//! the outside camera from where it stands, and in a headset the head.
//! `MERCS_SOUND_TASKS=off` plays none, as this client did before. See
//! `docs/behavior/sound-tasks.md` and the ADR's sound-task section.
//!
//! **Nothing here reaches the simulation.** The runner reads the runtime
//! (the tick, the path tasks' carries, the actors) and writes only to the
//! sound host; its pitch draws come from its own generator, not the
//! simulation's random table the original draws them from.

use mercs_app::sound_tasks::{Anchor, Emitter, SceneSoundTasks, SoundClass};
use mercs_audio::emitter::{
    self, EMITTER_SLOTS, FULL_EFFECTS_LEVEL, Scroll, ScrollTile, classic_audible,
    classic_emitter_rate, classic_emitter_volume,
};
use mercs_formats::sound_task::SoundTask;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;

use crate::audio::SoundHost;
use crate::audio::held_loops::{Key, Placed, VEHICLE_RANGE_UNITS};

/// `MERCS_SOUND_TASKS`: `off` plays none; anything else, or unset, plays
/// them as recovered.
pub const LEVER: &str = "MERCS_SOUND_TASKS";

/// Whether the lever leaves the sound tasks on.
#[must_use]
pub fn enabled() -> bool {
    !std::env::var(LEVER).is_ok_and(|value| value.trim().eq_ignore_ascii_case("off"))
}

/// `MERCS_SOUND_TASK_SFLX`: `silent` keeps a sound task that names an
/// `SFLX` silent, as the original's file-image entry leaves it; anything
/// else, or unset, plays it.
pub const SFLX_LEVER: &str = "MERCS_SOUND_TASK_SFLX";

/// **Whether a sound task naming an `SFLX` plays**: yes, in both presets,
/// unless `MERCS_SOUND_TASK_SFLX=silent`. A correction (W8; the owner's
/// Q26: "Yes, and play them in classic as well. That's likely an oversight
/// on the part of the developers that we'll fix."): only `iva1are1`'s three
/// windmills name one, and the original's update hands it to the
/// middleware's file-image entry, which parses a `WAVE` and nothing else,
/// so they are silent there.
#[must_use]
pub fn sflx_wanted() -> bool {
    !std::env::var(SFLX_LEVER).is_ok_and(|value| value.trim().eq_ignore_ascii_case("silent"))
}

/// Where the listener is, in the simulation's units and axes, and which way
/// it faces on the heading convention the one-shots' pan uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Listener {
    pub position: Vector3,
    pub heading_degrees: f32,
}

/// What carries one emitter's node.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Source {
    /// A node of the world, by its index in the bound tasks.
    World(usize),
    /// An actor's root, by its actor index: a chassis's own task on node 0.
    Actor(usize),
}

/// One task the runner plays.
#[derive(Debug, Clone)]
struct Live {
    source: Source,
    task: SoundTask,
    sound: Option<(i32, SoundClass)>,
    /// Whether the handler's first pass, which it skips, has gone by.
    passed_once: bool,
    /// The voice slot it holds.
    slot: Option<usize>,
    /// Passes it was audible and played, for the closing census.
    played_passes: u64,
    /// Its node's collider in the world (`MissionWorld::scenery_keys`),
    /// through which its static object, if it stands on one, is found.
    scenery: Option<usize>,
    /// **Its object was destroyed**: the removal ends every task on the
    /// dying object's list (`0x1005F301` calls `0x1005F1F2`, each task's
    /// destroy arm letting its voice go; 8-bit `0x10046630` calls
    /// `0x10046550`), so the task never runs again.
    removed: bool,
}

/// A scripted block's anchor as it follows the listener.
#[derive(Debug, Clone)]
struct Following {
    anchor: Anchor,
    tile: Option<ScrollTile>,
    scroll: Scroll,
}

/// **The runner**: every sound task of the mission, a pass a frame.
pub struct SoundTasks {
    enabled: bool,
    bound: SceneSoundTasks,
    following: Vec<Following>,
    live: Vec<Live>,
    slots: [Option<usize>; EMITTER_SLOTS],
    /// The pitch draws: a xorshift of its own, seeded from the scene's
    /// name, so a recording of one scene draws the same pitches each run.
    draws: u64,
    /// Passes a voice was wanted and every slot was held.
    pub waited: u64,
    /// Whether a task naming an `SFLX` plays ([`sflx_wanted`]).
    sflx: bool,
    /// Each actor's chassis, by its actor index: a vehicle's engine is the
    /// library's (`crate::held_loops`, lane sfxc).
    chassis: Vec<String>,
    /// Path index and engine donor for the scripted ground vehicles.
    traffic: Vec<(usize, &'static str)>,
}

/// A task an actor's chassis carries: the actor's index, the task, and the
/// sound its name resolves to.
pub type CarriedTask = (usize, SoundTask, Option<(i32, SoundClass)>);

impl SoundTasks {
    /// The runner for one mission: its world's bound tasks, and the actors
    /// whose chassis carry their own (`chassis_tasks` by actor index).
    #[must_use]
    pub fn new(scene: &str, bound: SceneSoundTasks, chassis_tasks: &[CarriedTask]) -> Self {
        let following = bound
            .anchors
            .iter()
            .map(|anchor| Following {
                tile: ScrollTile::classic(anchor.extent[0], anchor.extent[1], anchor.has_children),
                anchor: anchor.clone(),
                scroll: Scroll::default(),
            })
            .collect();
        let mut live: Vec<Live> = bound
            .emitters
            .iter()
            .enumerate()
            .map(|(index, emitter)| Live {
                source: Source::World(index),
                task: emitter.task.clone(),
                sound: emitter.sound,
                passed_once: false,
                slot: None,
                played_passes: 0,
                scenery: None,
                removed: false,
            })
            .collect();
        live.extend(chassis_tasks.iter().map(|(actor, task, sound)| Live {
            source: Source::Actor(*actor),
            task: task.clone(),
            sound: *sound,
            passed_once: false,
            slot: None,
            played_passes: 0,
            scenery: None,
            removed: false,
        }));
        let seed = scene.bytes().fold(0x9E37_79B9_7F4A_7C15_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3)
        }) | 1;
        Self {
            enabled: enabled(),
            bound,
            following,
            live,
            slots: [None; EMITTER_SLOTS],
            draws: seed,
            waited: 0,
            sflx: sflx_wanted(),
            chassis: Vec::new(),
            traffic: Vec::new(),
        }
    }

    /// **The line a mission logs**: which sound tasks run, where, and what
    /// carries them.
    #[must_use]
    pub fn describe(&self, scene: &str) -> String {
        if !self.enabled {
            return format!("sound tasks: {scene}: off ({LEVER}=off)");
        }
        if self.live.is_empty() {
            return format!("sound tasks: {scene}: none");
        }
        let rows: Vec<String> = self
            .live
            .iter()
            .map(|live| {
                let what = match live.sound {
                    Some((id, SoundClass::Riff)) => format!("{} ({id})", live.task.sound),
                    Some((id, SoundClass::Sflx)) if self.sflx => format!(
                        "{} ({id}, an SFLX the original's file entry cannot open, played as a correction; {SFLX_LEVER}=silent for the original's silence)",
                        live.task.sound
                    ),
                    Some((id, SoundClass::Sflx)) => format!(
                        "{} ({id}, an SFLX the original's file entry cannot open: silent, {SFLX_LEVER}=silent)",
                        live.task.sound
                    ),
                    None => format!("{} (in no archive symbol: silent)", live.task.sound),
                };
                let carried = match live.source {
                    Source::Actor(actor) => format!("on actor {actor}"),
                    Source::World(index) => {
                        let e = &self.bound.emitters[index];
                        let how = if let Some(slot) = e.anchor {
                            let tile = self.following[slot].tile.map_or(0, |t| t.tile);
                            format!(
                                ", on a {:.0} m circle every {:.0} s from {}#{}, which follows the listener by a {tile}-unit tile",
                                e.orbit.as_ref().map_or(0.0, |o| o.radius / 100.0),
                                e.orbit.as_ref().map_or(0.0, |o| o.period.abs()),
                                self.following[slot].anchor.resource,
                                self.following[slot].anchor.key
                            )
                        } else if e.path_task.is_some() {
                            ", on a path task".to_string()
                        } else {
                            String::new()
                        };
                        format!("at {}#{}{how}", e.resource, e.node_key)
                    }
                };
                format!(
                    "{what} {carried}, range {} m{}",
                    live.task.range,
                    if live.task.is_on() { "" } else { ", switched off" }
                )
            })
            .collect();
        format!(
            "sound tasks: {scene}: {} running: {}",
            self.live.len(),
            rows.join("; ")
        )
    }

    /// The closing census: passes each task played.
    #[must_use]
    pub fn census(&self) -> String {
        let rows: Vec<String> = self
            .live
            .iter()
            .map(|live| format!("{} {}", live.task.sound, live.played_passes))
            .collect();
        format!(
            "sound tasks: passes played: {}; waited for a slot {} times",
            rows.join(", "),
            self.waited
        )
    }

    /// The next pitch draw, `0..10`.
    fn draw(&mut self) -> u32 {
        let mut x = self.draws;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.draws = x;
        #[allow(clippy::cast_possible_truncation)]
        let draw = (x % 10) as u32;
        draw
    }

    /// Where a task's node stands now, or `None` where nothing carries it
    /// (an actor gone, a path that could not be posed).
    fn position(&self, live: &Live, runtime: &MissionRuntime) -> Option<Vector3> {
        match live.source {
            Source::Actor(index) => runtime
                .ai
                .iter()
                .find(|actor| actor.actor_index == index && !actor.mech.destroyed)
                .map(|actor| actor.mech.position),
            Source::World(index) => {
                let e: &Emitter = &self.bound.emitters[index];
                let placed = e.placed?;
                let mut at = [
                    f64::from(placed[0]),
                    f64::from(placed[1]),
                    f64::from(placed[2]),
                ];
                if let Some(slot) = e.anchor {
                    // Carried with the anchor: where it stands now less
                    // where it stood at load, and the circle about it.
                    let following = &self.following[slot];
                    let from = following.anchor.placed;
                    let now = if following.scroll.moved {
                        [
                            following.scroll.at[0] as f32,
                            0.0,
                            -(following.scroll.at[1] as f32),
                        ]
                    } else {
                        from
                    };
                    for k in 0..3 {
                        at[k] += f64::from(now[k] - from[k]);
                    }
                }
                if let Some(orbit) = e.orbit.as_ref().filter(|o| o.switch != 0) {
                    #[allow(clippy::cast_precision_loss)]
                    let seconds = runtime.tick as f32 / crate::scene::TICKS_PER_SECOND;
                    let [x, y, z] = emitter::orbit_offset(orbit.radius, orbit.period, seconds);
                    // The original's axes into the simulation's: `z` turned.
                    at[0] += f64::from(x);
                    at[1] += f64::from(y);
                    at[2] -= f64::from(z);
                }
                if let Some(moving) = e.path_task.and_then(|i| runtime.path_tasks.get(i)) {
                    if moving.unposed {
                        return None;
                    }
                    at = moving.carried.apply(at);
                }
                #[allow(clippy::cast_possible_truncation)]
                Some(Vector3 {
                    x: at[0] as f32,
                    y: at[1] as f32,
                    z: at[2] as f32,
                })
            }
        }
    }

    /// Let a task's voice go (`0x1000759C`).
    fn release(&mut self, index: usize, host: &mut SoundHost) {
        if let Some(slot) = self.live[index].slot.take() {
            host.emitter_close(slot);
            self.slots[slot] = None;
        }
    }

    /// **One pass**, as the task walk runs each task once a frame: the
    /// anchors follow the listener, then every task in load order places,
    /// levels, pans and pitches its voice, or lets it go. `held` holds every
    /// voice where it is (the mission menu, the pause key, a lost focus).
    pub fn update(
        &mut self,
        host: &mut SoundHost,
        runtime: &MissionRuntime,
        listener: Listener,
        held: bool,
    ) {
        host.set_emitters_held(held);
        if held {
            return;
        }
        // **The library's placed loops** (lane sfxc; Enhanced's library with
        // its loops on, else none): a task whose sound it replaces, and every
        // vehicle alive whose chassis has an engine and carries no such task.
        let mut placed = Vec::new();
        if self.enabled {
            self.pass(host, runtime, listener, &mut placed);
        }
        for actor in &runtime.ai {
            if actor.mech.destroyed {
                continue;
            }
            let Some(pool) = self
                .chassis
                .get(actor.actor_index)
                .and_then(|chassis| host.vehicle_pool(chassis))
            else {
                continue;
            };
            // The helicopter carries its own rotor task (`helicptr`): where
            // the library plays that, the task is its engine.
            let own_task = self.live.iter().any(|l| {
                l.source == Source::Actor(actor.actor_index)
                    && host.task_pool(&l.task.sound).is_some()
            });
            if !own_task {
                #[allow(clippy::cast_possible_truncation)]
                placed.push(Placed {
                    key: Key::Vehicle(actor.actor_index as u32),
                    pool,
                    at: actor.mech.position,
                    range_units: VEHICLE_RANGE_UNITS,
                });
            }
        }
        for &(index, donor) in &self.traffic {
            let Some(task) = runtime.path_tasks.get(index) else {
                continue;
            };
            let Some(pool) = host.vehicle_pool(donor) else {
                continue;
            };
            if task.unposed
                || task.hidden_by.iter().any(|handle| {
                    runtime.world.flags(*handle).is_some_and(|flags| {
                        flags.contains(mercs_sim::sensors::ContactFlags::DESTRUCTION_B)
                    })
                })
            {
                continue;
            }
            // Use the carried node, including the served pose, as drawn.
            let load = task.load_inverse.orthogonal_inverse();
            #[allow(clippy::cast_possible_truncation)]
            let [x, y, z] = crate::incline::path(task, &runtime.support)
                .apply(load.apply([0.0; 3]))
                .map(|v| v as f32);
            placed.push(Placed {
                key: Key::Traffic(index),
                pool,
                at: Vector3 { x, y, z },
                range_units: VEHICLE_RANGE_UNITS,
            });
        }
        host.hold_placed(&placed, listener.position, listener.heading_degrees);
    }

    /// The runner's own pass over its tasks; a task the library plays in its
    /// sound's place is added to `placed` rather than given a voice.
    fn pass(
        &mut self,
        host: &mut SoundHost,
        runtime: &MissionRuntime,
        listener: Listener,
        placed: &mut Vec<Placed>,
    ) {
        // The scripted blocks' anchors, from the frame (`0x1002330A`), on the
        // listener's position in the original's axes, truncated.
        #[allow(clippy::cast_possible_truncation)]
        let (x, z) = (listener.position.x as i32, (-listener.position.z) as i32);
        for following in &mut self.following {
            if let Some(tile) = following.tile {
                following.scroll.update(&tile, x, z);
            }
        }
        for index in 0..self.live.len() {
            if !self.live[index].passed_once {
                self.live[index].passed_once = true;
                continue;
            }
            if self.live[index].removed {
                continue;
            }
            if self.live[index]
                .scenery
                .is_some_and(|scenery| standing_destroyed(runtime, scenery))
            {
                self.release(index, host);
                self.live[index].removed = true;
                continue;
            }
            if !self.live[index].task.is_on() {
                self.release(index, host);
                continue;
            }
            let Some(at) = self.position(&self.live[index], runtime) else {
                self.release(index, host);
                continue;
            };
            if let Some(pool) = host.task_pool(&self.live[index].task.sound) {
                self.release(index, host);
                #[allow(clippy::cast_possible_truncation)]
                placed.push(Placed {
                    key: Key::Task(index as u32),
                    pool,
                    at,
                    range_units: self.live[index].task.range_units(),
                });
                continue;
            }
            let (dx, dy, dz) = (
                at.x - listener.position.x,
                at.y - listener.position.y,
                at.z - listener.position.z,
            );
            let distance = (dx * dx + dy * dy + dz * dz).sqrt();
            if !classic_audible(self.live[index].task.range_units(), distance) {
                self.release(index, host);
                continue;
            }
            if self.live[index].slot.is_none() {
                let Some(slot) = self.slots.iter().position(Option::is_none) else {
                    self.waited += 1;
                    continue;
                };
                let resource = match self.live[index].sound {
                    Some((resource, SoundClass::Riff)) => resource,
                    Some((resource, SoundClass::Sflx)) if self.sflx => resource,
                    _ => continue,
                };
                if !host.emitter_open(slot, mercs_audio::Kind::Effects, resource) {
                    continue;
                }
                self.slots[slot] = Some(index);
                self.live[index].slot = Some(slot);
            }
            let Some(volume) = classic_emitter_volume(distance, FULL_EFFECTS_LEVEL) else {
                self.release(index, host);
                continue;
            };
            let pan = host.pan_for(listener.position, listener.heading_degrees, at);
            let rate = classic_emitter_rate(self.draw());
            if let Some(slot) = self.live[index].slot {
                host.emitter_set(slot, volume, pan, rate);
                self.live[index].played_passes += 1;
            }
        }
    }
}

impl SoundTasks {
    /// **A mission's runner**: its world's tasks bound (`mercs_app::
    /// sound_tasks::bind`), and every actor whose chassis carries its own,
    /// by the actor's index; the chassis is read from `resources`, the
    /// archive's `BWD` group by folded name.
    #[must_use]
    pub fn for_mission(
        archive: &[u8],
        scene: &str,
        closure: &mercs_assets::mission_runtime::Closure,
        world: &mercs_app::world::MissionWorld,
        resources: &std::collections::BTreeMap<String, Vec<u8>>,
        actor_chassis: &[String],
    ) -> Self {
        if !enabled() {
            let mut tasks = Self::new(scene, SceneSoundTasks::default(), &[]);
            tasks.chassis = actor_chassis.to_vec();
            return tasks;
        }
        let bound = mercs_app::sound_tasks::bind(archive, closure, world);
        let names = mercs_app::sound_tasks::sound_names(archive);
        let mut carried = Vec::new();
        for (actor, chassis) in actor_chassis.iter().enumerate() {
            let Some(content) = resources.get(&mercs_formats::bwd_graph::fold_name(chassis)) else {
                continue;
            };
            for (_, task) in mercs_app::sound_tasks::sound_tasks_of(content) {
                let sound = names.get(&task.sound.to_ascii_uppercase()).copied();
                carried.push((actor, task, sound));
            }
        }
        let mut tasks = Self::new(scene, bound, &carried);
        tasks.chassis = actor_chassis.to_vec();
        for (i, path) in world.path_tasks.iter().enumerate() {
            if let Some(donor) = traffic_engine(&path.resource, path.key)
                && !tasks.bound.emitters.iter().any(|e| e.path_task == Some(i))
            {
                tasks.traffic.push((i, donor));
            }
        }
        // Each world task's node, as a collider of the world, for whether
        // its object stands.
        for live in &mut tasks.live {
            if let Source::World(index) = live.source {
                let e = &tasks.bound.emitters[index];
                let resource = e.resource.to_ascii_uppercase();
                live.scenery = world
                    .scenery_keys
                    .iter()
                    .position(|(owner, key)| *owner == resource && *key == e.node_key);
            }
        }
        tasks
    }
}

/// The known cars, trucks and hovercraft in ADR 0235. Never infer an
/// engine from motion alone (other tasks include taxiing aircraft).
fn traffic_engine(resource: &str, key: i16) -> Option<&'static str> {
    match (resource, key) {
        (
            "BET2ARE2" | "BET2ARE3" | "MED1ARE2" | "MED1ARE3" | "MED1ARE4" | "MED1ARE5"
            | "MED1ARE6" | "MED1ARE7",
            1,
        ) => Some("TANKB"),
        ("WOL2ARE2" | "WOL4ARE2", 1) => Some("SAVANNA"),
        _ => None,
    }
}

/// **Whether the static object a collider stands for is destroyed**: its
/// contact carries the removal's bit, which the runtime sets on it and on
/// every registered child it takes with it.
fn standing_destroyed(runtime: &MissionRuntime, scenery: usize) -> bool {
    runtime
        .scenery_statics
        .get(scenery)
        .copied()
        .flatten()
        .and_then(|placed| runtime.world.flags(placed.handle))
        .is_some_and(|flags| flags.contains(mercs_sim::sensors::ContactFlags::DESTRUCTION_B))
}

/// **Where a headset's head hears from**: the two eyes' mean place against
/// the frame's eye, and their mean forward.
#[must_use]
pub fn head_of(eyes: &[crate::views::View]) -> Option<(crate::Vec3, crate::Vec3)> {
    if eyes.is_empty() {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let n = eyes.len() as f32;
    let mean = |f: &dyn Fn(&crate::views::View) -> crate::Vec3| {
        let sum = eyes.iter().fold([0.0f32; 3], |s, e| {
            let v = f(e);
            [s[0] + v.x, s[1] + v.y, s[2] + v.z]
        });
        crate::Vec3::new(sum[0] / n, sum[1] / n, sum[2] / n)
    };
    Some((mean(&|e| e.offset), mean(&|e| e.forward)))
}

impl crate::Client {
    /// **Where the sound tasks are heard from**: the camera this frame, as
    /// the original hears them from its camera record; in a headset, the
    /// head (its place about the cockpit eye and its facing).
    fn sound_listener(&self, view: crate::ViewMode) -> Listener {
        let placement = self.placement(view);
        let (eye, forward) = match self.heard_head {
            Some((offset, forward)) if view == crate::ViewMode::Cockpit => (
                crate::Vec3::new(
                    placement.eye.x + offset.x,
                    placement.eye.y + offset.y,
                    placement.eye.z + offset.z,
                ),
                forward,
            ),
            _ => (placement.eye, placement.forward()),
        };
        Listener {
            position: Vector3 {
                x: eye.x,
                y: eye.y,
                z: eye.z,
            },
            // The heading `camera::direction` builds the forward from.
            heading_degrees: forward.x.atan2(forward.z).to_degrees(),
        }
    }

    /// **The sound tasks' pass this frame**, heard from `view`'s camera and
    /// held while `held`; and the thunder's (`falls::thunder`, W8) and the
    /// trees' falls (`dressing::fall_sound`, item 10), heard from the same
    /// place and held the same way.
    pub(crate) fn hear_sound_tasks(&mut self, view: crate::ViewMode, held: bool) {
        // Each part timed under `MERCS_LIT_SPLIT` (item 17: a flight's dips
        // of 25 to 90 ms were in this pass).
        crate::lit_split::skip();
        let listener = self.sound_listener(view);
        // Sample once per presented frame, after all local or network steps.
        let runtime = &self.sim.runtime;
        let flying = self.net.as_ref().map_or_else(
            || runtime.mission_end.reason().is_none(),
            |net| net.local_pilot_flying(),
        );
        self.sound.set_incoming(
            flying && mercs_app::hud::incoming_active(runtime, &self.group_teams),
            held,
        );
        self.sound_tasks
            .update(&mut self.sound, &self.sim.runtime, listener, held);
        crate::lit_split::mark("sound: tasks");
        self.hear_thunder(listener, held);
        crate::lit_split::mark("sound: thunder");
        self.hear_tree_falls(listener, held);
        crate::lit_split::mark("sound: tree falls");
        self.hear_rock_breaks(listener, held);
        crate::lit_split::mark("sound: rock breaks");
        let cockpit = view == crate::ViewMode::Cockpit;
        self.hear_metal_falls(listener, held, cockpit);
        crate::lit_split::mark("sound: metal falls");
        self.hear_wading(listener, held, cockpit);
        crate::lit_split::mark("sound: wading");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_formats::sound_task::parse_sound_task;

    #[test]
    fn only_identified_traffic_borrows_ground_engines() {
        assert_eq!(traffic_engine("BET2ARE3", 1), Some("TANKB"));
        for n in 2..=7 {
            assert_eq!(traffic_engine(&format!("MED1ARE{n}"), 1), Some("TANKB"));
        }
        assert_eq!(traffic_engine("WOL4ARE2", 1), Some("SAVANNA"));
        assert_eq!(traffic_engine("MED1ARE2", 2), None);
        assert_eq!(traffic_engine("BIG1ARE2", 1), None);
    }

    #[test]
    fn the_pitch_draws_cover_the_table_and_repeat_per_scene() {
        let mut a = SoundTasks::new("wol1scn1", SceneSoundTasks::default(), &[]);
        let mut b = SoundTasks::new("wol1scn1", SceneSoundTasks::default(), &[]);
        let draws: Vec<u32> = (0..200).map(|_| a.draw()).collect();
        assert!(draws.iter().all(|d| *d < 10));
        for value in 0..10 {
            assert!(draws.contains(&value), "every entry drawn: {value}");
        }
        let again: Vec<u32> = (0..200).map(|_| b.draw()).collect();
        assert_eq!(draws, again, "the same scene draws the same pitches");
    }

    #[test]
    fn a_mission_says_which_tasks_run() {
        let task = parse_sound_task("0;150000,helicptr,1").expect("a task");
        let tasks = SoundTasks::new(
            "bet1scn1",
            SceneSoundTasks::default(),
            &[(3, task, Some((687, SoundClass::Riff)))],
        );
        let line = tasks.describe("bet1scn1");
        if enabled() {
            assert!(
                line.contains("1 running: helicptr (687) on actor 3, range 150000 m"),
                "{line}"
            );
        }
        assert_eq!(
            SoundTasks::new("tra1scn1", SceneSoundTasks::default(), &[]).describe("tra1scn1"),
            if enabled() {
                "sound tasks: tra1scn1: none"
            } else {
                "sound tasks: tra1scn1: off (MERCS_SOUND_TASKS=off)"
            }
        );
    }
}
