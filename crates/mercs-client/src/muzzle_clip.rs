//! **`MERCS_SELFTEST_MUZZLE_CLIP=<chassis>`: an AI weapon with no muzzle of
//! its own, firing**, a self-test instrument (round eleven's muzzle-rule,
//! `RULE` 97, ADR 0177).
//!
//! The nearest AI actor on that chassis (`tankb`, the Armored Scout;
//! `tankc`, the SRM Carrier) keeps only the weapons whose location its
//! chassis authors no muzzle for, and is pinned
//! `MERCS_SELFTEST_MUZZLE_CLIP_RANGE` metres (60) down the player's aim
//! with a clear sight line, facing him; every other AI actor is disarmed
//! and held far behind, and both Mechs are armoured too deep to break. The
//! player fires one medium laser at it at `_FIRE` (frame 120) to wake it,
//! and it fights back. From its first shot, the chase view and a side view
//! level with it (`_SIDE` metres off, 25) are written every `_EVERY`
//! frames (2) for `_LENGTH` frames (40) as `muzzle-<chassis>-<view>-<frame>.png`
//! under `MERCS_RENDER_OUT`, and each of its shots' starting points is
//! printed against its posed muzzles and the stand-in height. The rule is
//! the flight's (`MissionRuntime::missing_muzzles`): one run with the rule
//! and one under `MERCS_MISSING_MUZZLES=stand-in` give the pair to
//! compare; `_RULE=borrowed|stand-in` sets it for the clip alone. Nothing
//! here runs without the variable.

use mercs_app::input::ActionState;
use mercs_render::camera::ViewMode;
use mercs_render::raster::Framebuffer;
use mercs_sim::ai::TargetHandle;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::weapons::{WeaponMount, WeaponSlot};

/// What was pinned where, once found.
#[derive(Debug, Clone, Copy)]
struct Pinned {
    target: TargetHandle,
    target_ai: usize,
    target_at: Vector3,
    player_at: Vector3,
    heading: f32,
}

/// The clip: whose weapons, when, and once set up, where everything is.
#[derive(Debug, Default)]
pub struct Clip {
    chassis: Option<String>,
    range: f32,
    side: f32,
    fire: u32,
    every: u32,
    length: u32,
    searched: bool,
    pinned: Option<Pinned>,
    first_shot: Option<u32>,
    printed: usize,
    rule: Option<mercs_sim::missing_muzzles::MissingMuzzles>,
}

fn number<T: std::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok()?.trim().parse().ok()
}

/// The ground under `(x, z)`: the highest surface below a kilometre.
fn ground(runtime: &MissionRuntime, x: f32, z: f32) -> f32 {
    runtime.support.height_below(x, z, 100_000.0)
}

/// The point `d` units down the player's aim from `from`, on the ground.
fn down_the_aim(runtime: &MissionRuntime, from: Vector3, d: f32) -> Vector3 {
    let aim = runtime.pilots[0].mech.aim_direction();
    let flat = (aim.x * aim.x + aim.z * aim.z).sqrt().max(1e-6);
    let (x, z) = (from.x + aim.x / flat * d, from.z + aim.z / flat * d);
    Vector3 {
        x,
        y: ground(runtime, x, z),
        z,
    }
}

impl Clip {
    /// From `MERCS_SELFTEST_MUZZLE_CLIP=<chassis>`; idle without.
    pub fn from_env() -> Self {
        let Some(chassis) = std::env::var("MERCS_SELFTEST_MUZZLE_CLIP")
            .ok()
            .map(|v| v.trim().to_ascii_lowercase())
            .filter(|v| !v.is_empty())
        else {
            return Self::default();
        };
        Self {
            chassis: Some(chassis),
            range: number::<f32>("MERCS_SELFTEST_MUZZLE_CLIP_RANGE").unwrap_or(60.0) * 100.0,
            side: number::<f32>("MERCS_SELFTEST_MUZZLE_CLIP_SIDE").unwrap_or(25.0) * 100.0,
            fire: number("MERCS_SELFTEST_MUZZLE_CLIP_FIRE").unwrap_or(120),
            every: number::<u32>("MERCS_SELFTEST_MUZZLE_CLIP_EVERY")
                .unwrap_or(2)
                .max(1),
            length: number("MERCS_SELFTEST_MUZZLE_CLIP_LENGTH").unwrap_or(40),
            rule: std::env::var("MERCS_SELFTEST_MUZZLE_CLIP_RULE")
                .ok()
                .and_then(|v| match v.trim() {
                    "borrowed" => Some(mercs_sim::missing_muzzles::MissingMuzzles::Borrowed),
                    "stand-in" => Some(mercs_sim::missing_muzzles::MissingMuzzles::StandIn),
                    _ => None,
                }),
            ..Self::default()
        }
    }

    /// **The self-test's held input for this frame**: standing still, the
    /// trigger held for a third of a second from the clip's frame. As
    /// given without a clip.
    pub fn held(&self, frame: u32, held: ActionState) -> ActionState {
        if self.chassis.is_none() {
            return held;
        }
        ActionState {
            throttle: 0.0,
            turn: 0.0,
            torso_pan: 0.0,
            torso_tilt: 0.0,
            fire: self.pinned.is_some() && (self.fire..self.fire + 20).contains(&frame),
            ..held
        }
    }

    /// One self-test frame: set the clip up once, keep everything pinned,
    /// print the actor's shots and write the clip's frames.
    pub fn frame(
        &mut self,
        client: &mut crate::Client,
        frame: u32,
        device: Option<&mut crate::hardware::Hardware>,
        layer: &mut Framebuffer,
    ) {
        let Some(chassis) = self.chassis.clone() else {
            return;
        };
        if !self.searched {
            self.searched = true;
            self.set_up(client, &chassis);
        }
        let Some(pinned) = self.pinned else {
            return;
        };
        let runtime = &mut client.sim.runtime;
        if let Some(index) = runtime.pilots[0].actor_index
            && let Some(Some(player)) = runtime.actor_handles.get(index).copied()
        {
            runtime.place_actor(player, pinned.player_at);
        }
        runtime.pilots[0].mech.heading_degrees = pinned.heading;
        runtime.place_actor(pinned.target, pinned.target_at);
        hold_bystanders(runtime, &pinned);
        self.print_shots(runtime, &pinned, frame);
        let Some(first) = self.first_shot else {
            return;
        };
        if frame > first + self.length || (frame - first) % self.every != 0 {
            return;
        }
        let Some(device) = device else {
            if frame == first {
                println!("muzzle clip: no hardware device, so no frames");
            }
            return;
        };
        crate::selftest_hardware_frame(
            device,
            client,
            ViewMode::Chase,
            &format!("muzzle-{chassis}-Chase-{frame:04}"),
            layer,
        );
        client.review_camera = Some(side_camera(&pinned, self.side));
        crate::selftest_hardware_frame(
            device,
            client,
            ViewMode::Chase,
            &format!("muzzle-{chassis}-Side-{frame:04}"),
            layer,
        );
        client.review_camera = None;
    }

    /// Each of the actor's shots once, where it started: its position
    /// carried back over its flight to its first tick, off the actor's
    /// position, beside its posed muzzles and the stand-in height.
    fn print_shots(&mut self, runtime: &MissionRuntime, pinned: &Pinned, frame: u32) {
        let source = runtime.ai_shot_source(pinned.target_ai);
        let at = runtime.ai[pinned.target_ai].mech.position;
        let shots: Vec<Vector3> = runtime
            .projectiles
            .iter()
            .filter(|shot| shot.source == source)
            .map(|shot| {
                #[allow(clippy::cast_precision_loss)]
                let t = shot.elapsed_ticks as f32;
                // Moved `v + a/2` a tick, `v` gaining `a`: back to the start.
                let back = |p: f32, v: f32, a: f32| p - (v - a * t) * t - 0.5 * a * t * t;
                Vector3 {
                    x: back(shot.position.x, shot.velocity.x, shot.acceleration.x) - at.x,
                    y: back(shot.position.y, shot.velocity.y, shot.acceleration.y) - at.y,
                    z: back(shot.position.z, shot.velocity.z, shot.acceleration.z) - at.z,
                }
            })
            .collect();
        if shots.is_empty() {
            // Until it fires, a line a second: has he fired, is it up, what
            // is it doing.
            if self.first_shot.is_none() && frame >= self.fire && frame % 60 == 0 {
                let actor = &runtime.ai[pinned.target_ai];
                let armour: f32 = actor.mech.sections.iter().map(|s| s.front_armor).sum();
                println!(
                    "muzzle clip: frame {frame}, the player fired {} (running {}), it: state {} running {} armour {armour:.0}, {} slots",
                    runtime.pilots[0].report.fired,
                    runtime.pilots[0].mech.power.running(),
                    actor.rules.state,
                    actor.mech.power.running(),
                    actor.mech.slots.len()
                );
            }
            return;
        }
        if self.first_shot.is_none() {
            self.first_shot = Some(frame);
            let handle = u32::from(pinned.target.0);
            let muzzles: Vec<String> = (0..runtime.ai[pinned.target_ai].mech.slots.len())
                .filter_map(|slot| {
                    let m = runtime.posed_muzzle(handle, slot)?;
                    Some(format!(
                        "slot {slot} ({:.0}, {:.0}, {:.0})",
                        m.x - at.x,
                        m.y - at.y,
                        m.z - at.z
                    ))
                })
                .collect();
            println!(
                "muzzle clip: its first shot at frame {frame} under {:?}; its posed muzzles off its position {muzzles:?}; the stand-in (0, {:.0}, 0)",
                runtime.missing_muzzles,
                runtime.stand_ins().muzzle_height
            );
        }
        if self.printed < 12 && frame % 4 == 0 {
            self.printed += 1;
            let list: Vec<String> = shots
                .iter()
                .map(|s| format!("({:.0}, {:.0}, {:.0})", s.x, s.y, s.z))
                .collect();
            println!(
                "muzzle clip: frame {frame}, {} of its shots in flight, started off its position at {list:?}",
                shots.len()
            );
        }
    }

    fn set_up(&mut self, client: &mut crate::Client, chassis: &str) {
        let chosen = {
            let runtime = &client.sim.runtime;
            let me = runtime.pilots[0].mech.position;
            runtime
                .ai
                .iter()
                .enumerate()
                .filter(|(_, actor)| {
                    !actor.mech.destroyed
                        && client
                            .actor_chassis
                            .get(actor.actor_index)
                            .is_some_and(|name| name.eq_ignore_ascii_case(chassis))
                })
                .filter_map(|(k, actor)| {
                    let handle = runtime.actor_handles.get(actor.actor_index).copied()??;
                    let at = actor.mech.position;
                    Some(((at.x - me.x).powi(2) + (at.z - me.z).powi(2), k, handle))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, k, handle)| (k, handle))
        };
        let Some((target_ai, target)) = chosen else {
            println!("muzzle clip: no live AI actor on {chassis} here");
            return;
        };
        let runtime = &mut client.sim.runtime;
        if let Some(rule) = self.rule {
            runtime.missing_muzzles = rule;
        }
        runtime.pilots[0].lock = Some(target);
        // The player's one medium laser, to wake it.
        runtime.pilots[0].mech.spec.weapons = mercs_sim::weapon_catalog::index_of("MLAS")
            .and_then(mercs_sim::weapon_catalog::class)
            .map(WeaponMount::ungrouped)
            .into_iter()
            .collect();
        runtime.pilots[0].mech.slots = runtime.pilots[0]
            .mech
            .spec
            .weapons
            .iter()
            .map(|mount| WeaponSlot::new(*mount))
            .collect();
        for (k, actor) in runtime.ai.iter_mut().enumerate() {
            if k != target_ai {
                actor.mech.slots.clear();
            }
        }
        // **Its weapons with no muzzle of their own**, alone.
        let origins = runtime
            .actor_muzzles
            .get(runtime.ai[target_ai].actor_index)
            .copied()
            .flatten();
        let unmuzzled = |mount: &WeaponMount| {
            origins.is_none_or(|o| {
                !matches!(
                    o.muzzle_source(
                        mount.location,
                        mercs_sim::missing_muzzles::MissingMuzzles::Borrowed
                    ),
                    mercs_sim::missing_muzzles::MuzzleSource::Own(_)
                )
            })
        };
        let mech = &mut runtime.ai[target_ai].mech;
        let kept: Vec<String> = mech
            .slots
            .iter()
            .filter(|slot| unmuzzled(&slot.mount))
            .map(|slot| format!("{:?}@{:?}", slot.mount.catalog_index, slot.mount.location))
            .collect();
        // The mounts too, in step: a shot names its mount by its slot's
        // index.
        mech.slots.retain(|slot| unmuzzled(&slot.mount));
        mech.spec.weapons.retain(|mount| unmuzzled(mount));
        // Too deep to break, both of them.
        for section in runtime.ai[target_ai]
            .mech
            .sections
            .iter_mut()
            .chain(runtime.pilots[0].mech.sections.iter_mut())
        {
            section.front_armor = section.front_armor.max(10_000.0);
            section.rear_armor = section.rear_armor.max(10_000.0);
        }
        let Some((player_at, heading, target_at)) = search(runtime, target, self.range) else {
            println!("muzzle clip: no clear spot found on any heading");
            return;
        };
        self.pinned = Some(Pinned {
            target,
            target_ai,
            target_at,
            player_at,
            heading,
        });
        runtime.ai[target_ai].mech.heading_degrees = (heading + 180.0).rem_euclid(360.0);
        client.controller.select_weapon(Some(0));
        // The opening fade still darkens the first seconds; step it out.
        if let Some(palette) = &mut client.palette {
            let mut steps = 0;
            while palette.fading() && steps < 100_000 {
                palette.frame(client.sim.runtime.tick, 1);
                steps += 1;
            }
        }
        client.opening_fade.step_out();
        println!(
            "muzzle clip: {chassis} AI {target_ai} keeps {kept:?}, {:.0} m down the aim at ({:.0}, {:.0}, {:.0}); the player at ({:.0}, {:.0}, {:.0}) heading {heading:.0}; the wake-up shot at frame {}",
            self.range / 100.0,
            target_at.x,
            target_at.y,
            target_at.z,
            player_at.x,
            player_at.y,
            player_at.z,
            self.fire
        );
    }
}

/// **The side view's camera**: `side` units to the right of the line of
/// fire, abeam the actor, 4 m up, looking across at it 3 m up.
fn side_camera(pinned: &Pinned, side: f32) -> mercs_render::camera::Placement {
    use mercs_render::math::Vec3;
    let (p, t) = (pinned.player_at, pinned.target_at);
    let (dx, dz) = (p.x - t.x, p.z - t.z);
    let length = (dx * dx + dz * dz).sqrt().max(1.0);
    let (ux, uz) = (dx / length, dz / length);
    let (rx, rz) = (uz, -ux);
    // A little toward the player, so the shot's first stretch is in view.
    let ahead = 800.0;
    let eye = Vec3::new(
        t.x + ux * ahead + rx * side,
        t.y + 400.0,
        t.z + uz * ahead + rz * side,
    );
    let look = Vec3::new(t.x + ux * ahead, t.y + 300.0, t.z + uz * ahead);
    mercs_render::camera::Placement::at(eye, look)
}

/// Every AI actor but the target, held 500 m behind the player and apart.
fn hold_bystanders(runtime: &mut MissionRuntime, pinned: &Pinned) {
    let h = (pinned.heading + 180.0).to_radians();
    let others: Vec<TargetHandle> = runtime
        .ai
        .iter()
        .enumerate()
        .filter(|(k, _)| *k != pinned.target_ai)
        .filter_map(|(_, actor)| runtime.actor_handles.get(actor.actor_index).copied()?)
        .collect();
    for (k, handle) in others.into_iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let back = 50_000.0 + 3_000.0 * k as f32;
        let (x, z) = (
            pinned.player_at.x + h.sin() * back,
            pinned.player_at.z + h.cos() * back,
        );
        let at = Vector3 {
            x,
            y: ground(runtime, x, z),
            z,
        };
        runtime.place_actor(handle, at);
    }
}

/// **A clear spot `range` down the aim** from where the player stands,
/// turning ten degrees at a time from one step round.
fn search(
    runtime: &mut MissionRuntime,
    target: TargetHandle,
    range: f32,
) -> Option<(Vector3, f32, Vector3)> {
    let start = runtime.pilots[0].mech.heading_degrees;
    let from = {
        let p = runtime.pilots[0].mech.position;
        Vector3 {
            y: ground(runtime, p.x, p.z),
            ..p
        }
    };
    for turn in 1..=36 {
        #[allow(clippy::cast_precision_loss)]
        let heading = (start + 10.0 * turn as f32).rem_euclid(360.0);
        runtime.pilots[0].mech.heading_degrees = heading;
        let at = down_the_aim(runtime, from, range);
        runtime.place_actor(target, at);
        if runtime.lock_sight_blocked(0, target).is_none() {
            return Some((from, heading, at));
        }
    }
    runtime.pilots[0].mech.heading_degrees = start;
    None
}
