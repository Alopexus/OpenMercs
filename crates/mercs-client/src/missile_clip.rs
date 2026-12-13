//! **`MERCS_SELFTEST_MISSILE_CLIP`: one missile salvo as a clip**, a
//! self-test instrument (wave 5's MC7, the missile rules' comparison for
//! the owner).
//!
//! With the self-test holding a hostile (`MERCS_SELFTEST_LOCK`), the player
//! is armed with an LRM 20 (slot 0) and a clan Streak SRM 6 (slot 1), every
//! AI is disarmed, the target is pinned down the player's aim facing it,
//! and one salvo is fired at a set frame; from just before it, the cockpit
//! and the chase view (and a side view off the line of fire) are written
//! every few frames as
//! `clip-<case>-<view>-<frame>.png` under `MERCS_RENDER_OUT`. The rule is
//! whatever the flight runs (`MERCS_MISSILE_AIM`), so one case run under
//! each rule gives the clips to compare. Nothing here runs without the
//! variable.
//!
//! - `lofted`: the target behind a crest of the ground relief (the middle
//!   of the first run of spots from 100 m out that a relief tile hides, as
//!   `lock_sight_probe`'s `behind`), a NARC beacon on it, the torso held at
//!   `MERCS_SELFTEST_MISSILE_CLIP_TILT` (40 by default, the controller's
//!   units: 20 degrees of aim) from the first frame: the owner's lofted
//!   shot, where the original's aim point can leave a salvo hovering.
//! - `streak`: a light Mech (`MERCS_SELFTEST_MISSILE_CLIP_TARGET`, 35
//!   tonnes by default) at 200 m in the open, the Streak's lock earned by
//!   the dwell: where the original's arrival bursts without damage.
//! - `open`: the held hostile at 400 m in the open, an ordinary LRM salvo.
//!
//! `MERCS_SELFTEST_MISSILE_CLIP_RANGE` (metres) moves the target of `streak`
//! and `open`; `MERCS_SELFTEST_MISSILE_CLIP_SPOT=<x>,<z>,<heading>,<metres>`
//! stands the player at a point (on the ground) facing a heading, the
//! target that far down the aim; `_FIRE` is the frame of the trigger (180),
//! `_EVERY` the frames between written frames (3), `_LENGTH` how many
//! frames after the trigger are written. Hold the Mech still with the
//! self-test's input: this sets the held input itself
//! ([`Clip::held`]).
//!
//! `MERCS_SELFTEST_MISSILE_CLIP_WEAPON=<catalog name>` arms slot 0 with
//! another weapon in the LRM 20's place (`ArrowIV`, `LLAS`, `AC20`, ...),
//! and `MERCS_SELFTEST_MISSILE_CLIP_SIDE=<metres>` stands the side view
//! that far off the line of fire, abeam the point a quarter of the way
//! back from the target and looking straight across: W9's frames of each
//! projectile drawn nose first, side on. `MERCS_SELFTEST_MISSILE_CLIP_SIDE_AT=<share>`
//! stands it at another share of the way back from the target (`1` beside
//! the player: the Panther's PPC leaving its barrel, 2026-11-16).
//!
//! `MERCS_SELFTEST_MISSILE_CLIP_WALK=<metres a second>,<degrees a second>`
//! moves the pinned target from a second after the trigger: across the
//! line of fire to the player's right at that pace, turning at that rate
//! (slid, not stridden: its place and facing are set each frame). A
//! flamer's fire riding a Mech as it moves and turns (ADR 0122's amendment
//! of 2026-11-05).
//!
//! `MERCS_SELFTEST_MISSILE_CLIP_SALVOS=<n>` (more than one) taps the
//! trigger through the clip's length (held nine frames, let go one) so
//! slot 0 fires again as soon as it is ready, and a line names the
//! mission tick each of its cycles opens on: the balance pass's cycles
//! seen in the client (ADR 0176). The launchers are paced as the
//! mission's weapons are (`MissionRuntime::weapon_pace`, the record's row by
//! its catalog index), on mounts that need no ammunition.
//!
//! `MERCS_SELFTEST_MISSILE_CLIP_OWN=1` arms slot 0 with the player's own
//! mount of that weapon where his Mech carries one (its body location kept,
//! so the shot leaves its own muzzle) rather than a bare one, and
//! `MERCS_SELFTEST_MISSILE_CLIP_JOIN=first|original` sets the runtime's
//! `MEK` join for the clip (`RULE` 98, ADR 0178): the Naga Prime's
//! (`--mech nga00std`) left Arrow IV from its left torso or its left arm.
//! The first launch's offset off the player is printed.

use mercs_app::input::ActionState;
use mercs_render::camera::ViewMode;
use mercs_render::raster::Framebuffer;
use mercs_sim::ai::{TargetFamily, TargetHandle};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::mission_runtime::lock_sight::SightBlock;
use mercs_sim::movement::Vector3;
use mercs_sim::weapons::{WeaponMount, WeaponSlot};

/// Which salvo the clip shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Case {
    Lofted,
    Streak,
    Open,
}

impl Case {
    fn name(self) -> &'static str {
        match self {
            Self::Lofted => "lofted",
            Self::Streak => "streak",
            Self::Open => "open",
        }
    }
}

/// What was pinned where, once found.
#[derive(Debug, Clone, Copy)]
struct Pinned {
    target: TargetHandle,
    target_ai: usize,
    target_at: Vector3,
    player_at: Vector3,
    heading: f32,
}

/// The clip: what it shows, when, and once set up, where everything is.
#[derive(Debug, Default)]
pub struct Clip {
    case: Option<Case>,
    tilt: f32,
    range: f32,
    target_tonnage: Option<i32>,
    spot: Option<[f32; 4]>,
    weapon: Option<String>,
    side: Option<f32>,
    side_at: Option<f32>,
    fire: u32,
    every: u32,
    length: u32,
    walk: Option<[f32; 2]>,
    own: bool,
    join: Option<mercs_sim::mek_join::MekJoin>,
    launched: bool,
    salvos: u32,
    opened: u32,
    was_firing: bool,
    peak_heat: f32,
    searched: bool,
    pinned: Option<Pinned>,
}

fn number<T: std::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok()?.trim().parse().ok()
}

/// The ground under `(x, z)`: the highest surface below a kilometre.
fn ground(runtime: &MissionRuntime, x: f32, z: f32) -> f32 {
    runtime.support.height_below(x, z, 100_000.0)
}

impl Clip {
    /// From `MERCS_SELFTEST_MISSILE_CLIP=lofted|streak|open`; idle without.
    pub fn from_env() -> Self {
        let case = std::env::var("MERCS_SELFTEST_MISSILE_CLIP")
            .ok()
            .and_then(|v| match v.trim().to_ascii_lowercase().as_str() {
                "lofted" => Some(Case::Lofted),
                "streak" => Some(Case::Streak),
                "open" => Some(Case::Open),
                _ => None,
            });
        let Some(case) = case else {
            return Self::default();
        };
        let spot = std::env::var("MERCS_SELFTEST_MISSILE_CLIP_SPOT")
            .ok()
            .and_then(|v| {
                let n: Vec<f32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                (n.len() == 4).then(|| [n[0], n[1], n[2], n[3]])
            });
        Self {
            case: Some(case),
            tilt: number("MERCS_SELFTEST_MISSILE_CLIP_TILT").unwrap_or(match case {
                Case::Lofted => 40.0,
                _ => 0.0,
            }),
            range: number::<f32>("MERCS_SELFTEST_MISSILE_CLIP_RANGE").unwrap_or(match case {
                Case::Streak => 200.0,
                _ => 400.0,
            }) * 100.0,
            target_tonnage: number("MERCS_SELFTEST_MISSILE_CLIP_TARGET")
                .or((case == Case::Streak).then_some(35)),
            spot,
            weapon: std::env::var("MERCS_SELFTEST_MISSILE_CLIP_WEAPON")
                .ok()
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty()),
            side: number::<f32>("MERCS_SELFTEST_MISSILE_CLIP_SIDE").map(|metres| metres * 100.0),
            side_at: number("MERCS_SELFTEST_MISSILE_CLIP_SIDE_AT"),
            fire: number("MERCS_SELFTEST_MISSILE_CLIP_FIRE").unwrap_or(180),
            every: number::<u32>("MERCS_SELFTEST_MISSILE_CLIP_EVERY")
                .unwrap_or(3)
                .max(1),
            length: number("MERCS_SELFTEST_MISSILE_CLIP_LENGTH").unwrap_or(match case {
                Case::Lofted => 300,
                Case::Streak => 120,
                Case::Open => 180,
            }),
            walk: std::env::var("MERCS_SELFTEST_MISSILE_CLIP_WALK")
                .ok()
                .and_then(|v| {
                    let n: Vec<f32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                    (n.len() == 2).then(|| [n[0], n[1]])
                }),
            own: std::env::var("MERCS_SELFTEST_MISSILE_CLIP_OWN").is_ok_and(|v| v.trim() == "1"),
            join: std::env::var("MERCS_SELFTEST_MISSILE_CLIP_JOIN")
                .ok()
                .and_then(|v| match v.trim().to_ascii_lowercase().as_str() {
                    "first" => Some(mercs_sim::mek_join::MekJoin::FirstMatch),
                    "original" => Some(mercs_sim::mek_join::MekJoin::Original),
                    _ => None,
                }),
            salvos: number("MERCS_SELFTEST_MISSILE_CLIP_SALVOS").unwrap_or(1),
            ..Self::default()
        }
    }

    /// **Where the pinned target stands and faces at `frame`**: pinned, or
    /// under [`Self::walk`] moved across the line of fire and turned from a
    /// second after the trigger.
    #[allow(clippy::cast_precision_loss)]
    fn target_pose(&self, runtime: &MissionRuntime, pinned: &Pinned, frame: u32) -> (Vector3, f32) {
        let facing = (pinned.heading + 180.0).rem_euclid(360.0);
        let from = self.fire + 60;
        let Some([pace, turn]) = self.walk.filter(|_| frame > from) else {
            return (pinned.target_at, facing);
        };
        let seconds = (frame - from) as f32 / 60.0;
        let (sin, cos) = pinned.heading.to_radians().sin_cos();
        let across = pace * 100.0 * seconds;
        let (x, z) = (
            pinned.target_at.x + cos * across,
            pinned.target_at.z - sin * across,
        );
        (
            Vector3 {
                x,
                y: ground(runtime, x, z),
                z,
            },
            (facing + turn * seconds).rem_euclid(360.0),
        )
    }

    /// **The self-test's held input for this frame**: standing still, the
    /// torso at the clip's tilt, the trigger held for a third of a second
    /// from the clip's frame (one cycle: neither launcher recycles that
    /// fast). As given without a clip.
    pub fn held(&self, frame: u32, held: ActionState) -> ActionState {
        if self.case.is_none() {
            return held;
        }
        ActionState {
            throttle: 0.0,
            turn: 0.0,
            torso_pan: 0.0,
            torso_tilt: self.tilt / mercs_app::controller::DEFAULT_TORSO_TILT_RANGE,
            fire: self.pinned.is_some()
                && ((self.fire..self.fire + 20).contains(&frame)
                    || (self.salvos > 1
                        && (self.fire..self.fire + self.length).contains(&frame)
                        && (frame - self.fire) % 10 != 9)),
            ..held
        }
    }

    /// One self-test frame: set the salvo up once a hostile is held, keep
    /// everything pinned, and write the clip's frames.
    pub fn frame(
        &mut self,
        client: &mut crate::Client,
        frame: u32,
        device: Option<&mut crate::hardware::Hardware>,
        layer: &mut Framebuffer,
    ) {
        let Some(case) = self.case else {
            return;
        };
        if !self.searched {
            let Some(target) = self.choose_target(&mut client.runtime) else {
                return;
            };
            self.searched = true;
            self.set_up(client, case, target);
        }
        let Some(pinned) = self.pinned else {
            return;
        };
        let runtime = &mut client.runtime;
        if let Some(index) = runtime.pilots[0].actor_index
            && let Some(Some(player)) = runtime.actor_handles.get(index).copied()
        {
            runtime.place_actor(player, pinned.player_at);
        }
        runtime.pilots[0].mech.heading_degrees = pinned.heading;
        let (target_at, facing) = self.target_pose(runtime, &pinned, frame);
        runtime.place_actor(pinned.target, target_at);
        runtime.ai[pinned.target_ai].mech.heading_degrees = facing;
        if case == Case::Lofted {
            runtime.ai[pinned.target_ai].mech.beacon = true;
        }
        hold_bystanders(runtime, &pinned);
        // Where the first launch left the player, once.
        if !self.launched {
            let source = runtime.player_shot_source();
            let at = runtime.pilots[0].mech.position;
            if let Some(shot) = runtime
                .projectiles
                .iter()
                .find(|shot| shot.source == source)
            {
                self.launched = true;
                let p = shot.position;
                println!(
                    "missile clip: frame {frame}, the first launch at ({:.0}, {:.0}, {:.0}) off the player, heading {:.1}",
                    p.x - at.x,
                    p.y - at.y,
                    p.z - at.z,
                    runtime.pilots[0].mech.heading_degrees
                );
            }
        }
        // Each cycle slot 0 opens, under the tapped trigger.
        let heat = runtime.pilots[0].mech.heat.current;
        self.peak_heat = self.peak_heat.max(heat);
        if let Some(slot) = runtime.pilots[0].mech.slots.first() {
            let firing = slot.phase == mercs_sim::weapons::SlotPhase::Firing;
            if firing && !self.was_firing && self.salvos > 1 {
                self.opened += 1;
                println!(
                    "missile clip: frame {frame} (the mission's tick {}): slot 0 ({} damage a shot, {} heat a shot, recycle {}) opens cycle {}, the player's heat {heat:.1} (its peak since the last {:.1})",
                    runtime.tick,
                    slot.mount.class.damage_per_projectile,
                    slot.mount.class.heat_per_shot,
                    slot.mount.class.recycle_ticks,
                    self.opened,
                    self.peak_heat
                );
                self.peak_heat = heat;
            }
            self.was_firing = firing;
        }
        // What the salvo is doing, a line every ten frames once it flies.
        if frame >= self.fire && frame % 10 == 0 {
            let source = runtime.player_shot_source();
            let origin = runtime.ai[pinned.target_ai].mech.classic_origin();
            let shots: Vec<(f32, f32, bool)> = runtime
                .projectiles
                .iter()
                .filter(|shot| shot.source == source)
                .map(|shot| {
                    let v = shot.velocity;
                    let p = shot.position;
                    let gap = ((p.x - origin.x).powi(2)
                        + (p.y - origin.y).powi(2)
                        + (p.z - origin.z).powi(2))
                    .sqrt();
                    (
                        (v.x * v.x + v.y * v.y + v.z * v.z).sqrt(),
                        gap,
                        shot.arrived.is_some(),
                    )
                })
                .collect();
            if !shots.is_empty() {
                let slowest = shots.iter().map(|s| s.0).fold(f32::INFINITY, f32::min);
                let nearest = shots.iter().map(|s| s.1).fold(f32::INFINITY, f32::min);
                println!(
                    "missile clip: frame {frame}, {} in flight, slowest {slowest:.1} units a tick, nearest {nearest:.0} from the body origin, {} arriving",
                    shots.len(),
                    shots.iter().filter(|s| s.2).count()
                );
            }
        }
        let first = self.fire.saturating_sub(2 * self.every);
        if frame < first || frame > self.fire + self.length || (frame - first) % self.every != 0 {
            return;
        }
        let Some(device) = device else {
            if frame == first {
                println!("missile clip: no hardware device, so no frames");
            }
            return;
        };
        for view in [ViewMode::Cockpit, ViewMode::Chase] {
            crate::selftest_hardware_frame(
                device,
                client,
                view,
                &format!("clip-{}-{view:?}-{frame:04}", case.name()),
                layer,
            );
        }
        // **And from the side**: a camera off the line of fire, level with
        // the target's flank, looking at the last stretch of the flight,
        // where a salvo strikes, bursts or hovers. Only for these frames;
        // the review camera is the self-test's own slot.
        client.review_camera = Some(side_camera(case, &pinned, self.side, self.side_at));
        crate::selftest_hardware_frame(
            device,
            client,
            ViewMode::Chase,
            &format!("clip-{}-Side-{frame:04}", case.name()),
            layer,
        );
        client.review_camera = None;
    }

    /// The hostile the clip shoots at: an AI Mech of the clip's tonnage
    /// (the nearest), else the one the self-test holds.
    fn choose_target(&self, runtime: &mut MissionRuntime) -> Option<TargetHandle> {
        if let Some(tonnage) = self.target_tonnage {
            let me = runtime.pilots[0].mech.position;
            return runtime
                .ai
                .iter()
                .filter(|actor| {
                    actor.mech.spec.actor_class == 1
                        && actor.mech.spec.tonnage == tonnage
                        && !actor.mech.destroyed
                })
                .filter_map(|actor| {
                    let handle = runtime.actor_handles.get(actor.actor_index).copied()??;
                    let at = actor.mech.position;
                    Some(((at.x - me.x).powi(2) + (at.z - me.z).powi(2), handle))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, handle)| handle);
        }
        runtime.pilots[0]
            .lock
            .filter(|handle| handle.family() == Some(TargetFamily::Actor))
    }

    fn set_up(&mut self, client: &mut crate::Client, case: Case, target: TargetHandle) {
        let runtime = &mut client.sim.runtime;
        let Some(target_ai) = runtime
            .ai
            .iter()
            .position(|actor| runtime.actor_handles.get(actor.actor_index) == Some(&Some(target)))
        else {
            println!("missile clip: the held target is not an AI Mech");
            return;
        };
        runtime.pilots[0].lock = Some(target);
        // The launchers, and nothing else firing.
        let first = self.weapon.as_deref().unwrap_or("LRM20");
        if mercs_sim::weapon_catalog::index_of(first).is_none() {
            println!("missile clip: no catalog weapon is named {first:?}");
        }
        // Paced as the mission's own weapons are (the catalog index picks
        // the record's row), the mount itself left without an index so it
        // needs no ammunition bin (a mount with one and no bin fires
        // nothing).
        let pace = runtime.weapon_pace;
        let own = runtime.pilots[0].mech.spec.weapons.clone();
        let keep = self.own;
        runtime.pilots[0].mech.spec.weapons = [first, "cSSRM6"]
            .into_iter()
            .filter_map(|name| {
                let index = mercs_sim::weapon_catalog::index_of(name)?;
                // `_OWN`: the Mech's own mount of it, location and all.
                if let Some(mount) = own
                    .iter()
                    .find(|mount| keep && mount.catalog_index == Some(index))
                {
                    return Some(*mount);
                }
                let class = mercs_sim::weapon_catalog::class(index)?;
                Some(WeaponMount::ungrouped(mercs_sim::weapons::paced(
                    class,
                    Some(index),
                    pace,
                )))
            })
            .collect();
        if let Some(join) = self.join {
            runtime.mek_join = join;
        }
        println!(
            "missile clip: armed {:?} under the join {:?}",
            runtime.pilots[0]
                .mech
                .spec
                .weapons
                .iter()
                .map(|m| (m.catalog_index, m.location, m.original_location))
                .collect::<Vec<_>>(),
            runtime.mek_join
        );
        runtime.pilots[0].mech.slots = runtime.pilots[0]
            .mech
            .spec
            .weapons
            .iter()
            .map(|mount| WeaponSlot::new(*mount))
            .collect();
        for actor in &mut runtime.ai {
            actor.mech.slots.clear();
        }
        // Too deep to break in one salvo, so the target lives through it.
        for section in &mut runtime.ai[target_ai].mech.sections {
            section.front_armor = section.front_armor.max(10_000.0);
            section.rear_armor = section.rear_armor.max(10_000.0);
        }
        let found = match self.spot {
            Some([x, z, heading, metres]) => {
                let from = Vector3 {
                    x,
                    y: ground(runtime, x, z),
                    z,
                };
                runtime.pilots[0].mech.position = from;
                runtime.pilots[0].mech.heading_degrees = heading;
                let at = down_the_aim(runtime, from, metres * 100.0);
                Some((from, heading, at))
            }
            None => search(runtime, target, case, self.range),
        };
        let Some((player_at, heading, target_at)) = found else {
            println!("missile clip: no {} spot found on any heading", case.name());
            return;
        };
        self.pinned = Some(Pinned {
            target,
            target_ai,
            target_at,
            player_at,
            heading,
        });
        client
            .controller
            .select_weapon(Some(usize::from(case == Case::Streak)));
        // The opening fade still darkens the first seconds; step it out so
        // the clip is seen at full light.
        if let Some(palette) = &mut client.palette {
            let mut steps = 0;
            while palette.fading() && steps < 100_000 {
                palette.frame(client.sim.runtime.tick, 1);
                steps += 1;
            }
        }
        client.opening_fade.step_out();
        let runtime = &client.sim.runtime;
        let mech = &runtime.ai[target_ai].mech;
        let range = ((target_at.x - player_at.x).powi(2) + (target_at.z - player_at.z).powi(2))
            .sqrt()
            / 100.0;
        println!(
            "missile clip: {} under {:?}: the player at ({:.0}, {:.0}, {:.0}) heading {heading:.0}, the target ({} t, body origin {:.0} over its feet) {range:.0} m down the aim at ({:.0}, {:.0}, {:.0}), tilt {}, the trigger at frame {}",
            case.name(),
            runtime.missile_aim,
            player_at.x,
            player_at.y,
            player_at.z,
            mech.spec.tonnage,
            mech.spec.vertical_extent - mech.spec.rest_height,
            target_at.x,
            target_at.y,
            target_at.z,
            self.tilt,
            self.fire
        );
    }
}

/// **The side view's camera**: 80 m to the right of the line of fire,
/// abeam the point a quarter of the way back from the target, looking at
/// the point a tenth of the way back; for the lofted shot, whose salvo
/// climbs, 160 m off and higher, looking a quarter of the way back. `side`
/// (units) stands it that far off the line **abeam**, at 8 m, looking
/// straight across the line at the point a quarter of the way back: a
/// shot crosses the frame side on; `at` another share of the way back.
fn side_camera(
    case: Case,
    pinned: &Pinned,
    side: Option<f32>,
    at: Option<f32>,
) -> mercs_render::camera::Placement {
    use mercs_render::math::Vec3;
    let (p, t) = (pinned.player_at, pinned.target_at);
    let (dx, dz) = (t.x - p.x, t.z - p.z);
    let length = (dx * dx + dz * dz).sqrt().max(1.0);
    let (ux, uz) = (dx / length, dz / length);
    // The right of the line, looking down it.
    let (rx, rz) = (uz, -ux);
    let (off, up, look_up, back) = match (case, side) {
        (_, Some(off)) => (off, 800.0, 800.0, at.unwrap_or(0.25)),
        (Case::Lofted, None) => (16_000.0, 4_000.0, 3_000.0, 0.25),
        _ => (8_000.0, 1_500.0, 500.0, 0.1),
    };
    let short = length * if side.is_some() { back } else { 0.25 };
    // Its height off the line between them where `at` stands it (beside the
    // player, the player's), else off the target's.
    let base = match at {
        Some(_) if side.is_some() => t.y + (p.y - t.y) * back,
        _ => t.y,
    };
    let eye = Vec3::new(
        t.x - ux * short + rx * off,
        base + up,
        t.z - uz * short + rz * off,
    );
    let look = Vec3::new(
        t.x - ux * length * back,
        base + look_up,
        t.z - uz * length * back,
    );
    mercs_render::camera::Placement::at(eye, look)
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

/// **Find the clip's spot from where the player stands**, turning ten
/// degrees at a time from one step round (the self-test checks that the
/// Mech turned): for `lofted`, the middle of the first run of spots from
/// 100 m out, within 450 m, that a relief tile hides; otherwise the spot
/// `range` down the aim, its sight line clear.
fn search(
    runtime: &mut MissionRuntime,
    target: TargetHandle,
    case: Case,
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
        if case != Case::Lofted {
            let at = down_the_aim(runtime, from, range);
            runtime.place_actor(target, at);
            if runtime.lock_sight_blocked(0, target).is_none() {
                return Some((from, heading, at));
            }
            continue;
        }
        let mut run: Vec<Vector3> = Vec::new();
        for d in (10_000..=45_000).step_by(200) {
            #[allow(clippy::cast_precision_loss)]
            let at = down_the_aim(runtime, from, d as f32);
            runtime.place_actor(target, at);
            let relief = matches!(runtime.lock_sight_blocked(0, target), Some(SightBlock::Scenery(index))
                if runtime.relief.as_ref().is_some_and(|r| r.is_relief(index)));
            if relief {
                run.push(at);
            } else if !run.is_empty() {
                break;
            }
        }
        if !run.is_empty() {
            return Some((from, heading, run[run.len() / 2]));
        }
    }
    runtime.pilots[0].mech.heading_degrees = start;
    None
}
