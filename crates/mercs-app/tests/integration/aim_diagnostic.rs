#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! Where the player's shots go against the reticle, on a real chassis in a
//! real scene: the instrument for the owner's report that the weapons'
//! alignment with the crosshair is completely off.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-app --test integration aim_diagnostic:: -- --ignored --nocapture
//! ```
//!
//! The client's reticle is a point `RETICLE_REACH` out from the cockpit eye
//! along `MechState::aim_direction`, projected through the frame. So the
//! question "does a shot go to the crosshair" is, in world terms: where does
//! the projectile cross the plane through that point perpendicular to the aim,
//! and how far from the point is it, sideways and up? This stands the player
//! on a scene, holds a few aims, fires every carried weapon in turn, and
//! reports that per weapon — at fighting range, mid-range and the reach — with
//! the muzzle's own offset from the eye separated out, since a parallel shot
//! from a muzzle beside the eye keeps that offset for its whole flight and the
//! rest of the miss is the fall or a fault.
//!
//! `MERCS_SCENE` picks the scene (`lut4scn1` by default). `MERCS_AIMS` picks
//! the held aims as `pan:tilt` pairs in the input's own degrees (the tilt the
//! ramp carries, of which the torso is drawn and fires at half), for example
//! `0:0,20:0,0:30`.
//!
//! **`MERCS_CONVERGENCE=classic` runs it on the recovered aim**, which it
//! defaults to here. It was written against parallel fire, where
//! `velocity_off_aim` was `0.000°` for every weapon; since 2026-09-19 the
//! recovered path converges on the aim distance (ADR 0018, *What the creator
//! does*), so that column is each muzzle's angle to the aim-distance point.
//! `MERCS_CONVERGENCE=converged` runs the shipped policy, where the angle
//! each muzzle needs to reach the convergence point is exactly the thing to
//! read — a couple of degrees on an arm at fighting range, a tenth
//! of one when the aim ray meets nothing. See ADR 0018.

use std::collections::HashMap;

use crate::common::archive;
use mercs_app::geometry::{cockpit_eye, measure_actors};
use mercs_app::world;
use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::mission_runtime as assembly;
use mercs_render::camera::{self, ViewMode, ViewSubject};
use mercs_render::math::Vec3;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::movement::Vector3;
use mercs_sim::weapons::WeaponClass;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins() -> StandIns {
    StandIns {
        place_player_at_spawn: false,
        // **The recovered aim by default**, the aim distance along the aim;
        // `MERCS_CONVERGENCE` runs it on the shipped policy instead. See
        // ADR 0018.
        convergence: if std::env::var("MERCS_CONVERGENCE")
            .is_ok_and(|value| value.eq_ignore_ascii_case("converged"))
        {
            mercs_sim::convergence::Convergence::Converged
        } else {
            mercs_sim::convergence::Convergence::Classic
        },
        ..crate::common::stand_ins()
    }
}

/// The client's reticle reach, `mercs-client`'s `RETICLE_REACH`.
const RETICLE_REACH: f32 = 20_000.0;
/// The client's cockpit eye where the chassis authors no aim node,
/// `mercs-client`'s `EYE_HEIGHT_FRACTION` of the model's height above the
/// feet. Mirrored rather than imported because the client is a binary; a
/// change there wants a change here.
const EYE_HEIGHT_FRACTION: f32 = 0.9;
/// The distances the miss is reported at: a fighting range, a long one, and
/// the reticle's own reach.
const REPORT_DISTANCES: [f32; 3] = [3_000.0, 10_000.0, RETICLE_REACH];
/// Ticks the torso ramps are given to settle on a new aim.
const SETTLE_TICKS: u32 = 400;
/// The longest a shot is followed; the slowest class covers the reach in
/// 286 ticks at 70 a tick.
const FOLLOW_TICKS: u32 = 600;

fn dot(a: Vector3, b: Vector3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn sub(a: Vector3, b: Vector3) -> Vector3 {
    Vector3 {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}

fn length(v: Vector3) -> f32 {
    dot(v, v).sqrt()
}

/// The frame the miss is reported in: `right` is the screen's right as the
/// renderer's `look_at` builds it (forward crossed with `+Y`), `up` is the
/// screen's up, both perpendicular to the aim.
struct AimFrame {
    eye: Vector3,
    aim: Vector3,
    right: Vector3,
    up: Vector3,
}

impl AimFrame {
    fn new(eye: Vector3, aim: Vector3) -> Self {
        let world_up = Vector3 {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        };
        let right = Vector3 {
            x: aim.y * world_up.z - aim.z * world_up.y,
            y: aim.z * world_up.x - aim.x * world_up.z,
            z: aim.x * world_up.y - aim.y * world_up.x,
        };
        let scale = 1.0 / length(right).max(1e-6);
        let right = Vector3 {
            x: right.x * scale,
            y: right.y * scale,
            z: right.z * scale,
        };
        let up = Vector3 {
            x: right.y * aim.z - right.z * aim.y,
            y: right.z * aim.x - right.x * aim.z,
            z: right.x * aim.y - right.y * aim.x,
        };
        Self {
            eye,
            aim,
            right,
            up,
        }
    }

    /// A world point as (along the aim, right, up) from the eye.
    fn coordinates(&self, point: Vector3) -> (f32, f32, f32) {
        let from_eye = sub(point, self.eye);
        (
            dot(from_eye, self.aim),
            dot(from_eye, self.right),
            dot(from_eye, self.up),
        )
    }
}

/// One crossing of a report plane: the perpendicular miss there, in units,
/// and as the angle the eye sees it at.
#[derive(Clone, Copy)]
struct Crossing {
    right: f32,
    up: f32,
}

impl Crossing {
    fn describe(self, distance: f32) -> String {
        let degrees = |offset: f32| (offset / distance).atan().to_degrees();
        format!(
            "right {:+.0} up {:+.0} ({:+.2}°, {:+.2}°)",
            self.right,
            self.up,
            degrees(self.right),
            degrees(self.up)
        )
    }
}

fn parse_aims() -> Vec<(f32, f32)> {
    match std::env::var("MERCS_AIMS") {
        Ok(text) => text
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .map(|pair| {
                let (pan, tilt) = pair.split_once(':').expect("pan:tilt");
                (
                    pan.trim().parse().expect("a pan in degrees"),
                    tilt.trim().parse().expect("a tilt in input degrees"),
                )
            })
            .collect(),
        Err(_) => vec![
            (0.0, 0.0),
            (0.0, 30.0),
            (0.0, -20.0),
            (30.0, 0.0),
            (-30.0, 20.0),
        ],
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn where_the_shots_go_against_the_reticle() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "lut4scn1".to_string());
    let closure = assembly::closure_of(&resources, &scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins()).expect("assembles");
    let models: HashMap<String, ChassisModel> = measure_actors(&bytes, &mut runtime, &report);
    let scene_world = world::assemble(&bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);

    // Every AI is parked so nothing moves or shoots; the only projectiles in
    // the pool are the player's.
    for actor in &mut runtime.ai {
        actor.rules.state = mercs_sim::ai::UNASSIGNED_STATE;
        actor.input = MechInput::default();
    }

    let model = models
        .get(&report.player_chassis)
        .expect("the player's chassis decodes");
    let eye = cockpit_eye(model);
    let player_source = runtime.player_shot_source();
    println!(
        "convergence: {:?} (MERCS_CONVERGENCE=converged for the shipped policy),          minimum {:.0} units",
        runtime.stand_ins().convergence,
        runtime.stand_ins().convergence_minimum
    );
    println!(
        "scene {scene}: player {} at ({:.0}, {:.0}, {:.0}) heading {:.1}, body pitch {:.1}; model height {:.0}, feet offset {:.0}; aim node {:?} about pivot {:?}; gravity {:.4} a tick²",
        report.player_chassis,
        runtime.pilots[0].mech.position.x,
        runtime.pilots[0].mech.position.y,
        runtime.pilots[0].mech.position.z,
        runtime.pilots[0].mech.heading_degrees,
        runtime.pilots[0].mech.pitch_degrees,
        model.height(),
        model.feet_offset(),
        eye.map(|e| e.origin),
        eye.and_then(|e| e.pivot),
        runtime.pilots[0].mech.gravity.magnitude()
    );
    let weapons: Vec<(usize, String, Option<u8>)> = runtime.pilots[0]
        .mech
        .spec
        .weapons
        .iter()
        .enumerate()
        .map(|(slot, mount)| {
            let name = mount
                .catalog_index
                .and_then(mercs_sim::weapon_catalog::entry_at)
                .map_or_else(|| "?".to_string(), |record| record.name.to_string());
            (slot, name, mount.location)
        })
        .collect();
    for (slot, name, location) in &weapons {
        let class = &runtime.pilots[0].mech.spec.weapons[*slot].class;
        println!(
            "  slot {slot}: {name} at location {location:?}, speed {:.0}, lifetime {} ticks, falls {}, {} a cycle",
            class.projectile_speed,
            class.lifetime_ticks,
            class.falls_under_gravity,
            class.projectiles_per_cycle
        );
    }

    for (pan, tilt) in parse_aims() {
        let hold = MechInput {
            torso_pan: pan,
            torso_tilt: tilt,
            ..MechInput::default()
        };
        for _ in 0..SETTLE_TICKS {
            runtime.step(&hold);
        }
        let mech = &runtime.pilots[0].mech;
        let aim = mech.aim_direction();
        // The eye exactly as the client places it: the aim node composed
        // with the torso's pan and tilt, then the camera's body pitch and
        // leg heading.
        let articulation = mech.torso_articulation();
        let eye_offset = eye.map_or(
            Vector3 {
                x: 0.0,
                y: model.height() * EYE_HEIGHT_FRACTION,
                z: 0.0,
            },
            |e| e.offset(mech.torso_pan_ramp.current, articulation.pitch),
        );
        let placed = camera::place(
            ViewSubject {
                view_pitch_share: camera::CLASSIC_VIEW_PITCH_SHARE,
                position: Vec3::new(mech.position.x, mech.position.y, mech.position.z),
                heading_degrees: mech.heading_degrees,
                torso_heading_degrees: mech.torso_heading_degrees(),
                torso_pitch_degrees: articulation.pitch,
                body_pitch_degrees: mech.pitch_degrees,
                chase_heading_degrees: mech.heading_degrees,
                eye_offset: Vec3::new(eye_offset.x, eye_offset.y, eye_offset.z),
                glance_degrees: 0.0,
                look_pitch_degrees: 0.0,
            },
            ViewMode::Cockpit,
            0.0,
            0.0,
        );
        let eye = Vector3 {
            x: placed.eye.x,
            y: placed.eye.y,
            z: placed.eye.z,
        };
        let frame = AimFrame::new(eye, aim);
        println!(
            "\naim pan {pan:+.0} tilt {tilt:+.0}: ramps pan {:+.2} tilt {:+.2}, torso heading {:.2}, drawn pitch {:+.2}; aim direction ({:.4}, {:.4}, {:.4}); body pitch {:+.1}",
            mech.torso_pan_ramp.current,
            mech.torso_tilt_ramp.current,
            mech.torso_heading_degrees(),
            mech.torso_articulation().pitch,
            aim.x,
            aim.y,
            aim.z,
            mech.pitch_degrees
        );

        for (slot, name, location) in &weapons {
            // Wait for the pool to empty, so every live projectile is this shot's.
            let mut waited = 0;
            while runtime.projectiles.live() > 0 && waited < 1_000 {
                runtime.step(&hold);
                waited += 1;
            }
            if runtime.projectiles.live() > 0 {
                println!("  slot {slot} {name}: the pool never emptied; skipped");
                continue;
            }

            // The muzzle the runtime composes for this shot, as it composes it.
            let mech = &runtime.pilots[0].mech;
            let muzzle = runtime.pilots[0]
                .actor_index
                .and_then(|index| runtime.actor_muzzles.get(index).copied().flatten())
                .and_then(|origins| {
                    origins.offset(
                        *location,
                        mech.torso_heading_degrees(),
                        mech.heading_degrees,
                        mech.torso_articulation().pitch,
                    )
                })
                .map(|o| Vector3 {
                    x: mech.position.x + o.x,
                    y: mech.position.y + o.y,
                    z: mech.position.z + o.z,
                });
            let muzzle_line = match muzzle {
                Some(m) => {
                    let (along, right, up) = frame.coordinates(m);
                    format!("muzzle from the eye: ahead {along:+.0} right {right:+.0} up {up:+.0}")
                }
                None => "muzzle: the stand-in height".to_string(),
            };

            // Fire once: hold the trigger until the cycle emits, then release.
            let fire = MechInput {
                fire: true,
                selected_weapon: Some(*slot),
                ..hold
            };
            let mut fired_tick = None;
            for tick in 0..2_000 {
                runtime.step(&fire);
                if !runtime.pilots[0].mech.last_shots.is_empty() {
                    fired_tick = Some(tick);
                    break;
                }
            }
            let Some(fired_tick) = fired_tick else {
                println!("  slot {slot} {name}: never fired in 2,000 ticks");
                continue;
            };
            let shot = runtime.pilots[0].mech.last_shots[0];
            let speed = length(shot.velocity);
            let cosine = (dot(shot.velocity, aim) / speed.max(1e-6)).clamp(-1.0, 1.0);
            let velocity_off_aim = cosine.acos().to_degrees();

            // Follow the leading projectile until it is gone or the reach is past.
            let mut crossings: [Option<Crossing>; 3] = [None; 3];
            let mut previous: Option<(f32, f32, f32)> = runtime
                .projectiles
                .iter()
                .filter(|p| p.source == player_source)
                .map(|p| frame.coordinates(p.position))
                .max_by(|a, b| a.0.total_cmp(&b.0));
            let first = previous;
            let mut last = previous;
            let mut ticks_followed = 0;
            for _ in 0..FOLLOW_TICKS {
                runtime.step(&hold);
                ticks_followed += 1;
                let current = runtime
                    .projectiles
                    .iter()
                    .filter(|p| p.source == player_source)
                    .map(|p| frame.coordinates(p.position))
                    .max_by(|a, b| a.0.total_cmp(&b.0));
                let (Some(from), Some(to)) = (previous, current) else {
                    break;
                };
                for (index, distance) in REPORT_DISTANCES.iter().enumerate() {
                    if crossings[index].is_none() && from.0 < *distance && to.0 >= *distance {
                        let t = (distance - from.0) / (to.0 - from.0).max(1e-6);
                        crossings[index] = Some(Crossing {
                            right: from.1 + (to.1 - from.1) * t,
                            up: from.2 + (to.2 - from.2) * t,
                        });
                    }
                }
                last = current;
                previous = current;
                if to.0 >= RETICLE_REACH {
                    break;
                }
            }

            println!(
                "  slot {slot} {name} (location {location:?}), fired after {fired_tick} ticks held; {muzzle_line}; velocity {:.1} a tick, {velocity_off_aim:.3}° off the aim",
                speed
            );
            if let Some((along, right, up)) = first {
                println!("    after one tick: ahead {along:+.0} right {right:+.0} up {up:+.0}");
            }
            for (index, distance) in REPORT_DISTANCES.iter().enumerate() {
                match crossings[index] {
                    Some(crossing) => {
                        println!("    at {distance:>6.0}: {}", crossing.describe(*distance))
                    }
                    None => println!("    at {distance:>6.0}: not reached"),
                }
            }
            match last {
                Some((along, right, up)) if along < RETICLE_REACH => println!(
                    "    gone after {ticks_followed} ticks at ahead {along:+.0} right {right:+.0} up {up:+.0} (struck something or expired)"
                ),
                _ => {}
            }
        }
    }
}
