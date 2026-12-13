//! **The slope pull's proposal on the game's own ramps** (ADR 0174,
//! *proposed*; a diagnostic, ignored, it needs the archive). Nothing in the
//! simulation calls [`mercs_sim::slope_pull`]: this census flies its law
//! beside the simulation, over the ground the simulation stands on.
//!
//! `what_the_slope_pull_would_do`: for each preset of `MERCS_SLOPE_PRESETS`
//! (default `enhanced,classic`; Enhanced carries the relief, Classic the
//! original's flat floor and its placed objects) and each mission scene
//! (`MERCS_RAMP_SCENES`, default every one), the ramps of the walk's census
//! ([`super::ramps::census`], the same 15 m or more at 8 to 40 degrees),
//! each walked up and down at full and half throttle by four chassis
//! (`MERCS_SLOPE_CHASSIS`, default the Commando, Crab, Catapult and
//! Atlas) under three laws:
//!
//! - **proposal**: [`slope_pull::pulled_command`] with the full heading
//!   slope ([`slope_pull::heading_slope`]), a tick at a time, the drive's
//!   own response;
//! - **16-bit, 1 tick**: the original's term at one tick a frame, its own
//!   slope ([`slope_pull::classic16_slope`], the heading's `x` missing);
//! - **16-bit, 3 ticks**: the same at 60 frames a second, a ninth of the
//!   pull less a tick's (`(tau - 3) / (9 tau)` of it).
//!
//! The ground's unit normal at each metre is the support's heights a metre
//! either way in `x` and `z`. A walk enters a ramp at its flat speed and its
//! time is stepped a metre at a time (the drive's exponential over the
//! metre's time at its midpoint speed); a walk the pull brings under a
//! twentieth of a unit a tick is a stall. Printed: per scene, its gravity,
//! its ramps, the share of 36 rays' 2 km past the limit along the ray, and the
//! time for each chassis to walk the 36 rays out and back at full throttle
//! against the flat (the AI's and the player's travel over the scene);
//! over every scene, per slope band, the settled speeds the proposal gives at
//! gravity one and the ramps' measured mean speed against flat, and the
//! share of ramp metres where the 16-bit slope pulls the other way from the
//! true one.

use super::ramps::{METRE, Ramp, archive, census, list};
use mercs_sim::movement::{
    SIGNED_SPEED_RAMP_TICKS, Vector3, classic_commanded_speed, classic_displayed_speed,
    classic_movement_capacity,
};
use mercs_sim::slope_pull::{
    CLASSIC_SLOPE_LIMIT, classic16_slope, heading_slope, pull_per_tick, pulled_command,
};

/// The bands of a ramp's mean slope, degrees.
const BANDS: [(f32, f32); 6] = [
    (8.0, 12.0),
    (12.0, 16.0),
    (16.0, 20.0),
    (20.0, 25.0),
    (25.0, 30.0),
    (30.0, 41.0),
];
/// The laws walked: the proposal, the 16-bit build at one tick and at three.
const LAWS: [&str; 3] = ["proposal", "16-bit 1 tick", "16-bit 3 ticks"];
/// Full and half throttle.
const THROTTLES: [f32; 2] = [1.0, 0.5];
/// The original's clock, ticks a second.
const HZ: f32 = 182.017;

/// `SPA1PLT1`, the one planet record authoring `+0x34` (6553, 0.1): the
/// space map's (an archive scan of every `PLNT`; the census reads no planet).
fn limit_for(scene: &str) -> f32 {
    if scene.to_ascii_lowercase().starts_with("spa1") {
        mercs_sim::slope_pull::slope_limit(6553)
    } else {
        CLASSIC_SLOPE_LIMIT
    }
}

fn build(
    bytes: &[u8],
    path: &str,
    scene: &str,
    chassis: &str,
    classic: bool,
) -> Option<crate::Client> {
    let ruleset = if classic {
        mercs_campaign::ruleset::Ruleset::CLASSIC
    } else {
        crate::campaign::resolved_ruleset(None)
    };
    crate::campaign::pin_ruleset(Some(ruleset));
    let built = crate::build_mission(
        bytes,
        path,
        &[scene.to_owned()],
        Some(chassis.to_owned()),
        None,
        crate::audio::SoundHost::null(bytes),
    );
    crate::campaign::pin_ruleset(None);
    built.map(|b| b.client)
}

/// The ground's unit normal at `(x, z)`, from the heights a metre either way.
fn normal(height: &dyn Fn(f32, f32) -> f32, x: f32, z: f32) -> Vector3 {
    let hx = (height(x + METRE, z) - height(x - METRE, z)) / (2.0 * METRE);
    let hz = (height(x, z + METRE) - height(x, z - METRE)) / (2.0 * METRE);
    let len = (hx * hx + 1.0 + hz * hz).sqrt();
    Vector3 {
        x: -hx / len,
        y: 1.0 / len,
        z: -hz / len,
    }
}

/// The pull a tick under `law` on a metre whose true heading slope is
/// `s` and whose 16-bit slope is `s16`.
fn pull(law: usize, gravity: f32, s: f32, s16: f32, limit: f32) -> f32 {
    let tau = SIGNED_SPEED_RAMP_TICKS;
    match law {
        0 => pull_per_tick(gravity, s, limit),
        1 => pull_per_tick(gravity, s16, limit),
        _ => pull_per_tick(gravity, s16, limit) * (tau - 3.0) / (9.0 * tau),
    }
}

/// Ticks to walk `metres` (each a metre's `(s, s16)`) at command `command`,
/// entering at it; `None` for a stall.
fn walk(metres: &[(f32, f32)], command: f32, gravity: f32, limit: f32, law: usize) -> Option<f32> {
    let tau = SIGNED_SPEED_RAMP_TICKS;
    let keep = 1.0 - 1.0 / tau;
    let mut v = command;
    let mut ticks = 0.0;
    for &(s, s16) in metres {
        let goal = if law == 0 {
            pulled_command(command, pull(law, gravity, s, s16, limit), tau)
        } else {
            // The original keeps no side of zero.
            command + pull(law, gravity, s, s16, limit) * tau
        };
        if v < 0.05 {
            return None;
        }
        let first = METRE / v;
        let middle = goal + (v - goal) * keep.powf(first / 2.0);
        if middle < 0.05 {
            return None;
        }
        let dt = METRE / middle;
        ticks += dt;
        v = goal + (v - goal) * keep.powf(dt);
    }
    Some(ticks)
}

fn median(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return f32::NAN;
    }
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

fn kph(units_a_tick: f32) -> i32 {
    classic_displayed_speed(Vector3 {
        x: 0.0,
        y: 0.0,
        z: units_a_tick,
    })
}

/// What one preset's census gathers: per band, chassis, throttle, way (up,
/// down) and law, each ramp's flat time over its time (its mean speed's
/// share of flat), and the stalls; the true and 16-bit slopes' disagreeing
/// metres; the ramps' mean slopes' sines per band.
struct Gathered {
    share: Vec<Vec<f32>>,
    stalls: Vec<u32>,
    metres: u64,
    opposed: u64,
    sines: Vec<Vec<f32>>,
    ramps: usize,
    km: f32,
}

fn slot(
    band: usize,
    chassis: usize,
    throttle: usize,
    way: usize,
    law: usize,
    chassis_n: usize,
) -> usize {
    ((((band * chassis_n + chassis) * THROTTLES.len() + throttle) * 2 + way) * LAWS.len()) + law
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "a diagnostic; needs an original MW2.PRJ in MERCS_PRJ"]
fn what_the_slope_pull_would_do() {
    let (bytes, path) = archive();
    let scenes = list("MERCS_RAMP_SCENES").unwrap_or_else(|| {
        mercs_assets::mission_runtime::mission_scenes(
            &mercs_assets::mission_runtime::bwd_resources(&bytes),
        )
    });
    let presets = list("MERCS_SLOPE_PRESETS")
        .unwrap_or_else(|| vec!["enhanced".to_owned(), "classic".to_owned()]);
    let chassis_names = list("MERCS_SLOPE_CHASSIS").unwrap_or_else(|| {
        ["commando", "crab", "catapult", "atlas"]
            .map(str::to_owned)
            .to_vec()
    });
    // Each chassis's movement, from a build of the first scene.
    let mut chassis: Vec<(String, i32)> = Vec::new();
    for name in &chassis_names {
        let movement = scenes.iter().find_map(|scene| {
            build(&bytes, &path, scene, name, false)
                .map(|c| c.sim.runtime.pilots[0].mech.spec.movement)
        });
        match movement {
            Some(m) => chassis.push((name.clone(), m)),
            None => println!("{name}: did not build"),
        }
    }
    let tau = SIGNED_SPEED_RAMP_TICKS;
    println!(
        "chassis (movement; full throttle at gravity one, units a tick / HUD kph): {}",
        chassis
            .iter()
            .map(|(n, m)| {
                let full = classic_commanded_speed(
                    1.0,
                    classic_movement_capacity(
                        *m,
                        mercs_sim::movement::ClassicGravity::MULTIPLIER_ONE,
                    ),
                );
                format!("{n} {m} ({full:.3} / {})", kph(full))
            })
            .collect::<Vec<_>>()
            .join(", ")
    );
    let cn = chassis.len();
    for preset in &presets {
        let classic = preset.eq_ignore_ascii_case("classic");
        let mut g = Gathered {
            share: vec![Vec::new(); BANDS.len() * cn * THROTTLES.len() * 2 * LAWS.len()],
            stalls: vec![0; BANDS.len() * cn * THROTTLES.len() * 2 * LAWS.len()],
            metres: 0,
            opposed: 0,
            sines: vec![Vec::new(); BANDS.len()],
            ramps: 0,
            km: 0.0,
        };
        // Travel over the rays, every scene: flat and pulled ticks a chassis.
        let mut travel = vec![(0.0_f64, 0.0_f64); cn];
        let mut ray_metres = 0_u64;
        let mut ray_active = 0_u64;
        println!("\n==== {preset}");
        for scene in &scenes {
            let Some(client) = build(&bytes, &path, scene, "catapult", classic) else {
                println!("{scene}: did not build");
                continue;
            };
            let mech = &client.sim.runtime.pilots[0].mech;
            let at = mech.position;
            let gravity = mech.gravity.magnitude();
            let pace = mech.pace_gravity();
            let limit = limit_for(scene);
            let support = &client.sim.runtime.support;
            let height = |x: f32, z: f32| support.height_below(x, z, 1.0e7);
            let (ramps, _, _) = census(&height, [at.x, at.z]);
            let commands: Vec<[f32; 2]> = chassis
                .iter()
                .map(|(_, m)| {
                    let capacity = classic_movement_capacity(*m, pace);
                    THROTTLES.map(|t| classic_commanded_speed(t, capacity))
                })
                .collect();
            for ramp in &ramps {
                let Some(band) = BANDS
                    .iter()
                    .position(|(lo, hi)| ramp.mean >= *lo && ramp.mean < *hi)
                else {
                    continue;
                };
                g.ramps += 1;
                g.km += ramp.length / METRE / 1000.0;
                g.sines[band].push(ramp.mean.to_radians().sin());
                let normals = sample(&height, ramp);
                let [ux, uz] = ramp.up;
                let up: Vec<(f32, f32)> = normals
                    .iter()
                    .map(|&n| (heading_slope(ux, uz, n), classic16_slope(uz, n)))
                    .collect();
                let down: Vec<(f32, f32)> = normals
                    .iter()
                    .rev()
                    .map(|&n| (heading_slope(-ux, -uz, n), classic16_slope(-uz, n)))
                    .collect();
                g.metres += 2 * up.len() as u64;
                g.opposed += up
                    .iter()
                    .chain(down.iter())
                    .filter(|(s, s16)| {
                        (s.abs() > limit && s16.abs() > limit && s.signum() != s16.signum())
                            || ((s.abs() > limit) != (s16.abs() > limit))
                    })
                    .count() as u64;
                for (c, command) in commands.iter().enumerate() {
                    for (t, &cmd) in command.iter().enumerate() {
                        let flat = up.len() as f32 * METRE / cmd;
                        for (w, metres) in [&up, &down].into_iter().enumerate() {
                            for law in 0..LAWS.len() {
                                let i = slot(band, c, t, w, law, cn);
                                match walk(metres, cmd, gravity, limit, law) {
                                    Some(ticks) => g.share[i].push(flat / ticks),
                                    None => g.stalls[i] += 1,
                                }
                            }
                        }
                    }
                }
            }
            // The rays: 36, 2 km out and back, full throttle, the proposal.
            let mut times = vec![(0.0_f64, 0.0_f64); cn];
            let (mut scene_metres, mut scene_active) = (0_u64, 0_u64);
            for ray in 0..36_u16 {
                let angle = f32::from(ray) * 10.0_f32.to_radians();
                let way = [angle.sin(), angle.cos()];
                let out: Vec<(f32, f32)> = (0..2_000_u16)
                    .map(|k| {
                        let d = f32::from(k) * METRE;
                        let n = normal(&height, at.x + way[0] * d, at.z + way[1] * d);
                        (heading_slope(way[0], way[1], n), classic16_slope(way[1], n))
                    })
                    .collect();
                scene_metres += out.len() as u64;
                scene_active += out.iter().filter(|(s, _)| s.abs() > limit).count() as u64;
                let back: Vec<(f32, f32)> = out.iter().rev().map(|&(s, _)| (-s, 0.0)).collect();
                for (c, command) in commands.iter().enumerate() {
                    let cmd = command[0];
                    let flat = 2.0 * out.len() as f32 * METRE / cmd;
                    let pulled = walk(&out, cmd, gravity, limit, 0)
                        .zip(walk(&back, cmd, gravity, limit, 0))
                        .map(|(a, b)| a + b);
                    times[c].0 += f64::from(flat);
                    // A stall is counted as the flat time (and is printed).
                    times[c].1 += f64::from(pulled.unwrap_or(flat));
                }
            }
            ray_metres += scene_metres;
            ray_active += scene_active;
            for (c, t) in times.iter().enumerate() {
                travel[c].0 += t.0;
                travel[c].1 += t.1;
            }
            println!(
                "{scene}: gravity {:.2}, {} ramps, rays past the limit {:.1}%, travel {}",
                gravity / mercs_sim::movement::CLASSIC_GRAVITY_MAGNITUDE,
                ramps.len(),
                scene_active as f32 / scene_metres.max(1) as f32 * 100.0,
                times
                    .iter()
                    .zip(&chassis)
                    .map(|(t, (n, _))| format!("{n} {:+.2}%", (t.1 / t.0 - 1.0) * 100.0))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
        println!(
            "\n---- {preset}: {} ramps, {:.0} km; ray metres past the limit {:.2}%; 16-bit slope against the true one on {:.1}% of ramp metres",
            g.ramps,
            g.km,
            ray_active as f32 / ray_metres.max(1) as f32 * 100.0,
            g.opposed as f32 / g.metres.max(1) as f32 * 100.0
        );
        println!(
            "travel over the rays, full throttle, proposal: {}",
            travel
                .iter()
                .zip(&chassis)
                .map(|(t, (n, _))| format!("{n} {:+.2}%", (t.1 / t.0 - 1.0) * 100.0))
                .collect::<Vec<_>>()
                .join(", ")
        );
        for (b, (lo, hi)) in BANDS.iter().enumerate() {
            let mut sines = g.sines[b].clone();
            if sines.is_empty() {
                println!("mean {lo:>2.0}-{hi:<2.0}: none");
                continue;
            }
            let s = median(&mut sines);
            let offset =
                pull_per_tick(mercs_sim::movement::CLASSIC_GRAVITY_MAGNITUDE, s, 0.0) * tau;
            println!(
                "mean {lo:>2.0}-{hi:<2.0}: {:>5} ramps, median {:.1} deg; settled at gravity one +-{offset:.3} u/tick ({:.0} u/s, {} HUD kph)",
                g.sines[b].len(),
                s.asin().to_degrees(),
                offset * HZ,
                kph(offset)
            );
            for (c, (name, m)) in chassis.iter().enumerate() {
                let one = mercs_sim::movement::ClassicGravity::MULTIPLIER_ONE;
                let mut row = format!("    {name:<9}");
                for (t, throttle) in THROTTLES.iter().enumerate() {
                    let cmd =
                        classic_commanded_speed(*throttle, classic_movement_capacity(*m, one));
                    let settled_up = pulled_command(cmd, -offset / tau, tau);
                    let settled_down = pulled_command(cmd, offset / tau, tau);
                    row += &format!(
                        " | {:.0}%: settled {}/{} HUD kph (flat {}, {:+.0}%/{:+.0}%), measured",
                        throttle * 100.0,
                        kph(settled_up),
                        kph(settled_down),
                        kph(cmd),
                        (settled_up / cmd - 1.0) * 100.0,
                        (settled_down / cmd - 1.0) * 100.0
                    );
                    for (law, law_name) in LAWS.iter().enumerate() {
                        if t == 1 && law > 0 {
                            continue;
                        }
                        let up = slot(b, c, t, 0, law, cn);
                        let down = slot(b, c, t, 1, law, cn);
                        let mu = median(&mut g.share[up].clone());
                        let md = median(&mut g.share[down].clone());
                        let stalls = g.stalls[up] + g.stalls[down];
                        row += &format!(
                            " {law_name}: up {:+.1}% down {:+.1}%{}",
                            (mu - 1.0) * 100.0,
                            (md - 1.0) * 100.0,
                            if stalls > 0 {
                                format!(" ({stalls} stalls)")
                            } else {
                                String::new()
                            }
                        );
                    }
                }
                println!("{row}");
            }
        }
    }
}

/// A ramp's metres from its foot up: the ground's unit normal at each.
fn sample(height: &dyn Fn(f32, f32) -> f32, ramp: &Ramp) -> Vec<Vector3> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (ramp.length / METRE) as usize;
    (0..n)
        .map(|k| {
            #[allow(clippy::cast_precision_loss)]
            let d = (k as f32 + 0.5) * METRE;
            normal(
                height,
                ramp.foot[0] + ramp.up[0] * d,
                ramp.foot[1] + ramp.up[1] * d,
            )
        })
        .collect()
}
