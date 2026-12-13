//! **Shots at a realigned hull, as pictures** (wave 5, A5; the owner's Q1,
//! "they should follow the drawn hull"; `mercs_app::world_repairs`).
//!
//! `--probe hull-shot <scene>` takes each hull named in `MERCS_HULL_SHOT`
//! (`RESOURCE#key`, comma-separated; `sig2scn1`'s two `V_BFLEEF` vehicles
//! and `mcc4are1`'s by default), locks it, and fires the player's weapons
//! at three points along the drawn hull, across it from 15 m: 1 m in
//! from each end and at its middle, at 1.5 m over its floor. The points are
//! taken from the hull's own wreck, which the archive authors where the
//! vehicle stands under every option, so a run with the correction and one
//! without (`MERCS_WORLD_REALIGN=off`) aim at the same three points.
//!
//! **The instrument is the shots themselves**, the first unguided weapon's,
//! its bins topped up before each burst: each live projectile of the
//! player's is sighted every tick, inside the hull's footprint under its
//! roof, or past its far side within its length and under its roof. A
//! shot that stops on the hull is never seen past it. Once the hull is
//! destroyed its colliders go, and nothing after is counted. Corrected, no
//! shot passes the drawn hull; as authored (the control), the hull and its
//! collider stand 7.23 m along, so the nose's point is open ground and its
//! shots pass, as they passed through wave 4's drawing-only hull there
//! (that case a live flight cannot select; `mercs-app`'s `world_repairs`
//! test holds it).
//!
//! Frames go to `MERCS_RENDER_OUT`: the desktop cockpit with its HUD
//! (`hull-<n>-<point>-<k>.png`), four a point.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::ViewMode;
use mercs_render::raster::Framebuffer;
use mercs_sim::movement::Vector3;

use crate::hardware::{Hardware, TextureFilter};
use crate::{Client, compose_hardware};

/// The hulls the probe fires at by default.
const DEFAULT_HULLS: &str = "SIG2ARE1#50,SIG2ARE1#62,MCC4ARE1#19";
/// How far from the hull's near side the player stands, world units: 15 m,
/// so on `sig2scn1` the player stands between the two vehicles, not on the
/// other one.
const STANDOFF: f32 = 1_500.0;
/// How high over the hull's floor the shots are aimed.
const AIM_HEIGHT: f32 = 150.0;
/// How far in from each end the end points are.
const END_INSET: f32 = 100.0;
/// Ticks of fire at each point, and the frames written over them.
const FIRE_TICKS: i32 = 240;
const FRAMES: i32 = 4;

/// One point fired at.
#[derive(Debug, Clone)]
pub struct Aim {
    pub hull: String,
    pub point: &'static str,
    /// Sightings of the player's shots inside the hull's footprint, and past
    /// its far side on the line of fire.
    pub on_hull: usize,
    pub past: usize,
    /// The tick of the burst the hull was destroyed at, if it was: its
    /// colliders go then, so nothing after is counted.
    pub destroyed_at: Option<i32>,
}

/// What the probe found.
#[derive(Debug, Default)]
pub struct Outcome {
    pub aims: Vec<Aim>,
    pub written: usize,
    /// Whether the world was built with the realignment (its moved
    /// placements listed in `MissionWorld::realigned`).
    pub realigned: bool,
}

/// The world box of a placement's drawn faces.
fn drawn_box(client: &Client, pair: &(String, i16)) -> Option<([f32; 3], [f32; 3])> {
    let range = client.world.placement_faces.get(pair)?.clone();
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for face in &client.world.faces[range] {
        for corner in &face.positions[..face.corners] {
            for (axis, value) in [corner.x, corner.y, corner.z].into_iter().enumerate() {
                lo[axis] = lo[axis].min(value);
                hi[axis] = hi[axis].max(value);
            }
        }
    }
    (lo[0] <= hi[0]).then_some((lo, hi))
}

/// The footprint the vehicle stands on: its wreck's drawn box (the stub's
/// children), which the archive authors at the vehicle's frame.
fn footprint(client: &Client, resource: &str, key: i16) -> Option<([f32; 3], [f32; 3])> {
    let placed = client
        .placed_statics
        .iter()
        .find(|p| p.resource == resource && p.placement_key == key)?;
    let stub = placed.destroyed_placement_key;
    let mut out: Option<([f32; 3], [f32; 3])> = None;
    for (child, parent) in &client.world.placement_parents {
        if child.0 != resource || *parent != stub {
            continue;
        }
        let Some((lo, hi)) = drawn_box(client, child) else {
            continue;
        };
        out = Some(match out {
            None => (lo, hi),
            Some((a, b)) => (
                [0, 1, 2].map(|i| a[i].min(lo[i])),
                [0, 1, 2].map(|i| b[i].max(hi[i])),
            ),
        });
    }
    out
}

/// **Run the probe.** `Err` says why nothing could be fired.
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let folder = std::env::var("MERCS_RENDER_OUT")
        .ok()
        .map(std::path::PathBuf::from);
    if let Some(folder) = &folder {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let wanted = std::env::var("MERCS_HULL_SHOT").unwrap_or_else(|_| DEFAULT_HULLS.to_owned());
    let hulls: Vec<(String, i16)> = wanted
        .split(',')
        .filter_map(|item| {
            let (resource, key) = item.trim().split_once('#')?;
            Some((resource.to_ascii_uppercase(), key.trim().parse().ok()?))
        })
        .filter(|pair| client.world.placement_faces.contains_key(pair))
        .collect();
    if hulls.is_empty() {
        return Err(format!("none of {wanted} is placed in this mission"));
    }
    let mut out = Outcome {
        realigned: !client.world.realigned.is_empty(),
        ..Outcome::default()
    };
    println!(
        "hull shot: {} hulls, the world {}",
        hulls.len(),
        if out.realigned {
            "realigned, its volumes with it"
        } else {
            "as authored"
        }
    );
    let size = crate::frame_size();
    let mut device = folder
        .as_ref()
        .and_then(|_| Hardware::headless_filtered(size.0, size.1, TextureFilter::from_env()).ok());
    let mut resident = device
        .as_mut()
        .and_then(|device| super::target_review::hold(client, device));
    let mut layer = Framebuffer::new(size.0, size.1);
    let source = client.runtime.player_shot_source();
    let spawn = client.runtime.pilots[0].mech.position;
    // The first unguided weapon, its bins topped up before every burst so
    // each has shots: a rocket or bolt flies straight at the point.
    let unguided = client.runtime.pilots[0]
        .mech
        .spec
        .weapons
        .iter()
        .position(|mount| !mount.class.guided);
    client.controller.select_weapon(unguided);
    println!("hull shot: firing weapon {unguided:?}");
    for (n, (resource, key)) in hulls.iter().enumerate() {
        let Some((lo, hi)) = footprint(client, resource, *key) else {
            println!("hull shot: {resource}#{key} has no wreck to aim by");
            continue;
        };
        let top = drawn_box(client, &(resource.clone(), *key)).map_or(hi[1], |(_, h)| h[1]);
        let handle = client
            .placed_statics
            .iter()
            .find(|p| &p.resource == resource && p.placement_key == *key)
            .map(|p| p.handle);
        // The hull's colliders, parallel in the world and the runtime.
        let colliders: Vec<usize> = client
            .world
            .scenery_keys
            .iter()
            .enumerate()
            .filter(|(_, pair)| &pair.0 == resource && pair.1 == *key)
            .map(|(i, _)| i)
            .collect();
        // Along its length and across it.
        let long_x = hi[0] - lo[0] >= hi[2] - lo[2];
        let (along, across) = if long_x { (0, 2) } else { (2, 0) };
        let mid = [0, 1, 2].map(|i| (lo[i] + hi[i]) / 2.0);
        // Fire from the side nearer the spawn.
        let side = if [spawn.x, spawn.y, spawn.z][across] < mid[across] {
            -1.0
        } else {
            1.0
        };
        let near = if side < 0.0 { lo[across] } else { hi[across] };
        let far = if side < 0.0 { hi[across] } else { lo[across] };
        let y = lo[1].max(0.0) + AIM_HEIGHT;
        for (point, at) in [
            ("nose", lo[along] + END_INSET),
            ("middle", mid[along]),
            ("tail", hi[along] - END_INSET),
        ] {
            let mut aim = [0.0f32; 3];
            aim[along] = at;
            aim[across] = mid[across];
            aim[1] = y;
            let mut stand = aim;
            stand[across] = near + side * STANDOFF;
            let ground = client
                .runtime
                .support
                .height_below(stand[0], stand[2], y + 2_000.0);
            let at_player = Vector3 {
                x: stand[0],
                y: ground,
                z: stand[2],
            };
            let target = Vector3 {
                x: aim[0],
                y: aim[1],
                z: aim[2],
            };
            let runtime = &mut client.runtime;
            runtime.pilots[0].mech.position = at_player;
            runtime.pilots[0].mech.integrated_position = at_player;
            runtime.pilots[0].previous_position = at_player;
            runtime.pilots[0].mech.heading_degrees = (target.x - at_player.x)
                .atan2(target.z - at_player.z)
                .to_degrees();
            runtime.pilots[0].mech.motion_x.velocity = 0.0;
            runtime.pilots[0].mech.motion_y.velocity = 0.0;
            runtime.pilots[0].mech.motion_z.velocity = 0.0;
            runtime.pilots[0].mech.supported = true;
            runtime.pilots[0].cockpit_view = true;
            runtime.pilots[0].lock = handle;
            let mut sighted = Aim {
                hull: format!("{resource}#{key}"),
                point,
                on_hull: 0,
                past: 0,
                destroyed_at: None,
            };
            for bin in &mut client.runtime.pilots[0].mech.ammunition {
                bin.rounds = bin.rounds.max(1_000);
            }
            let fire = ActionState {
                fire: true,
                ..ActionState::default()
            };
            for tick in 0..FIRE_TICKS + 120 {
                // **Aim the torso down at the point** from the cockpit eye,
                // before every step, so the convergence takes the point
                // under the crosshair.
                let eye = client.placement(ViewMode::Cockpit).eye;
                let level = (target.x - eye.x).hypot(target.z - eye.z).max(1.0);
                let pitch = (target.y - eye.y).atan2(level).to_degrees();
                client.runtime.pilots[0].mech.torso_tilt_ramp.current =
                    pitch / mercs_sim::movement::TORSO_TILT_PRESENTATION_SCALE;
                client.runtime.pilots[0].mech.torso_pan_ramp.current = 0.0;
                let actions = if tick < FIRE_TICKS {
                    fire
                } else {
                    ActionState::default()
                };
                client.step(&actions);
                client.leave_cockpit_due();
                if sighted.destroyed_at.is_none()
                    && colliders
                        .iter()
                        .any(|i| client.runtime.scenery_removed.contains(i))
                {
                    sighted.destroyed_at = Some(tick);
                }
                if sighted.destroyed_at.is_some() {
                    continue;
                }
                for shot in client.runtime.projectiles.iter() {
                    if shot.source != source {
                        continue;
                    }
                    let p = [shot.position.x, shot.position.y, shot.position.z];
                    let under = p[1] <= top + 100.0;
                    let inside = (lo[0] - 50.0..=hi[0] + 50.0).contains(&p[0])
                        && (lo[2] - 50.0..=hi[2] + 50.0).contains(&p[2])
                        && under;
                    let beyond = (p[across] - far) * -side > 100.0;
                    let within = (lo[along]..=hi[along]).contains(&p[along]);
                    if inside {
                        sighted.on_hull += 1;
                    } else if beyond && within && under {
                        sighted.past += 1;
                    }
                }
                if let (Some(device), Some(folder)) = (device.as_mut(), folder.as_ref())
                    && tick % (FIRE_TICKS / FRAMES) == FIRE_TICKS / FRAMES - 1
                    && tick < FIRE_TICKS
                {
                    client.resident_world = resident.take();
                    let drawn =
                        compose_hardware(device, client, ViewMode::Cockpit, None, &mut layer)
                            .and_then(|d| {
                                d.ok_or_else(|| "the device skipped the frame".to_owned())
                            })
                            .and_then(|_| device.read_back());
                    resident = client.resident_world.take();
                    if let Ok(frame) = drawn {
                        let k = tick / (FIRE_TICKS / FRAMES);
                        out.written += usize::from(super::target_review::write(
                            &folder.join(format!("hull-{n}-{point}-{k}.png")),
                            &frame,
                            None,
                        ));
                    }
                }
            }
            println!(
                "hull shot: {} {point} at ({:.0}, {:.0}, {:.0}) from ({:.0}, {:.0}, {:.0}): {} sightings on the hull, {} past it{}",
                sighted.hull,
                target.x,
                target.y,
                target.z,
                at_player.x,
                at_player.y,
                at_player.z,
                sighted.on_hull,
                sighted.past,
                sighted.destroyed_at.map_or(String::new(), |t| format!(
                    ", the hull destroyed at tick {t}"
                ))
            );
            out.aims.push(sighted);
        }
    }
    client.resident_world = resident;
    Ok(out)
}
