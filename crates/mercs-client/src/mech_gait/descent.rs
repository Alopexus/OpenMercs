//! **A recorded flight's walk, frame by frame** (lane catapult-descent,
//! round twelve; a diagnostic, ignored: it needs the archive and a flight).
//!
//! `a_flight_s_walk_frame_by_frame`: the flight `MERCS_DESCENT_FLIGHT` names
//! replayed as `--replay` flies it (its ruleset, relief recipe and remade
//! sheets pinned, its actions driving the steps), and the player's planted
//! walk stepped at `MERCS_DESCENT_FPS` presented frames a second (default
//! 144, the owner's monitor: each frame steps the ticks the mission's clock
//! has reached, one or two at 181 a second), each frame of the player's Mech
//! written to `MERCS_DESCENT_OUT` (a CSV, one row a frame, from
//! `MERCS_DESCENT_FROM` to `MERCS_DESCENT_TO` seconds of the flight): the
//! drive (the speed along the heading as the walk was fed it, the HUD's
//! kph, the throttle's command and the slope pull's shift, the throttle
//! ramp, the run share, the support, the slope of the face under it along
//! the heading and of the ground over 4 m), and per leg its stance, plant
//! and clamp, its joints as drawn (hip, knee, ankle, foot, world), its
//! sole's heel and toe (world) and the ground under its sole's middle; the
//! pelvis and the ground under the origin. The tuning is the levers'
//! (`MERCS_MECH_GAIT_*`), so a lever's change replays on the same flight.
//! At the end it prints whether every checkpoint matched (a replay that
//! drifted walked somewhere else).
//!
//! `MERCS_DESCENT_FRAMES=<dir>` with `MERCS_DESCENT_SHOTS=<t>,<t>...`
//! (seconds of the flight) also writes the client's own hardware frames
//! from beside the Mech over `MERCS_DESCENT_SHOT_SPAN` seconds (default 1)
//! from each, every `MERCS_DESCENT_FRAME_EVERY` presented frames (default
//! 4), which needs a GPU: `MERCS_DESCENT_SIDE=left|right` the side it is
//! seen from (default left), `MERCS_DESCENT_SHOT_DISTANCE` its distance in
//! legs (default 4).

use super::Walker;
use super::ramps::{Frames, METRE, archive, list};
use mercs_assets::gait::posed;
use std::fmt::Write as _;
use std::io::Write as _;

fn number(name: &str) -> Option<f64> {
    std::env::var(name).ok().and_then(|v| v.trim().parse().ok())
}

/// Per leg, its sole's heel and toe: a part and a rest point on it.
type SoleEnds = [Option<[(usize, [f32; 3]); 2]>; 2];

/// The soles of the player's remade Mech, split by leg (the parts below
/// each knee), and their heel and toe (the rest points furthest back and
/// furthest forward).
fn sole_ends(client: &crate::Client, legs: &[mercs_assets::gait::LegRig; 2]) -> SoleEnds {
    let soles = client
        .remade
        .as_ref()
        .and_then(|m| m.gait_hinges(client.player_chassis.as_str()))
        .map(|(_, soles)| soles.to_vec())
        .unwrap_or_default();
    [0, 1].map(|l| {
        let mine: Vec<(usize, [f32; 3])> = soles
            .iter()
            .copied()
            .filter(|(part, _)| legs[l].below_knee.contains(part))
            .collect();
        let by_z = |a: &&(usize, [f32; 3]), b: &&(usize, [f32; 3])| a.1[2].total_cmp(&b.1[2]);
        let heel = mine.iter().min_by(by_z).copied()?;
        let toe = mine.iter().max_by(by_z).copied()?;
        Some([heel, toe])
    })
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "a diagnostic; needs an original MW2.PRJ in MERCS_PRJ and a flight in MERCS_DESCENT_FLIGHT"]
#[allow(
    clippy::too_many_lines,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation
)]
fn a_flight_s_walk_frame_by_frame() {
    use mercs_app::input::ActionState;
    use mercs_app::runner::Simulation as _;
    // A diagnostic with nothing to replay passes, so the archive suites,
    // which run every ignored test, don't count it as a failure.
    let (Ok(file), Ok(out)) = (
        std::env::var("MERCS_DESCENT_FLIGHT"),
        std::env::var("MERCS_DESCENT_OUT"),
    ) else {
        println!("no MERCS_DESCENT_FLIGHT and MERCS_DESCENT_OUT: nothing to replay");
        return;
    };
    let (bytes, path) = archive();
    let fps = number("MERCS_DESCENT_FPS").unwrap_or(144.0);
    let from = number("MERCS_DESCENT_FROM").unwrap_or(0.0);
    let to = number("MERCS_DESCENT_TO").unwrap_or(f64::MAX);
    let flight =
        crate::flight_record::Flight::load(std::path::Path::new(&file)).expect("the flight loads");
    let end = flight.end_tick;
    let sound = crate::audio::SoundHost::null(&bytes);
    let mut built =
        crate::replay_mission(&bytes, &path, flight, sound).expect("the flight's mission builds");
    let client = &mut built.client;
    client.mech_gaits.tuning = Some(super::tuning_from_env());
    let tps = f64::from(mercs_assets::gait::seed::TICKS_PER_SECOND);
    let chassis = client.player_chassis.clone();
    println!("replaying {file}: the player's {chassis}, {fps} frames a second, {from} to {to} s");

    // The frames from beside the Mech.
    let shots: Vec<f64> = list("MERCS_DESCENT_SHOTS")
        .map(|l| l.iter().filter_map(|t| t.parse().ok()).collect())
        .unwrap_or_default();
    let span = number("MERCS_DESCENT_SHOT_SPAN").unwrap_or(1.0);
    let every = number("MERCS_DESCENT_FRAME_EVERY").unwrap_or(4.0) as u32;
    let right = std::env::var("MERCS_DESCENT_SIDE").is_ok_and(|v| v.trim() == "right");
    let legs_out = number("MERCS_DESCENT_SHOT_DISTANCE").unwrap_or(4.0) as f32;
    let mut frames = std::env::var("MERCS_DESCENT_FRAMES")
        .ok()
        .filter(|_| !shots.is_empty())
        .map(|dir| Frames::new(dir.into(), 1));

    let mut csv = std::io::BufWriter::new(std::fs::File::create(&out).expect("the CSV opens"));
    let mut header = String::from(
        "t,tick,x,y,z,heading,hud,along,drift,turn,commanded,shift,ramp,run_share,supported,jets,face_s,slope4,dt",
    );
    for leg in ["l", "r"] {
        for c in ["down", "plant", "clamped"] {
            let _ = write!(header, ",{leg}_{c}");
        }
        for p in ["hip", "knee", "ankle", "foot", "heel", "toe", "hold"] {
            for a in ["x", "y", "z"] {
                let _ = write!(header, ",{leg}_{p}_{a}");
            }
        }
        let _ = write!(header, ",{leg}_ground");
    }
    header.push_str(",pelvis_x,pelvis_y,pelvis_z,ground");
    writeln!(csv, "{header}").expect("the CSV writes");

    let idle = ActionState::default();
    let mut presented: u64 = 0;
    let mut rows = 0_u64;
    let mut shot_frames: [u32; 64] = [0; 64];
    while client.sim.runtime.tick < end {
        client.step(&idle);
        let tick = f64::from(client.runtime.tick);
        // A frame presented once the mission's clock reaches it.
        if tick < ((presented + 1) as f64) * tps / fps {
            continue;
        }
        presented += 1;
        let time = tick / tps;
        let eye = client.placement(crate::ViewMode::Chase).eye;
        client.step_mech_gaits(time, eye);
        if time < from || time > to {
            continue;
        }
        let Some(rig) = client
            .mech_gaits
            .rigs
            .iter()
            .find(|((c, _), rig)| c.eq_ignore_ascii_case(&chassis) && rig.is_some())
            .and_then(|(_, rig)| rig.clone())
        else {
            continue;
        };
        let Some(model) = client.models.get(&chassis) else {
            continue;
        };
        let lift = model.feet_offset();
        let mech = &client.sim.runtime.pilots[0].mech;
        let support = &client.sim.runtime.support;
        let ground = |x: f32, z: f32| support.height_below(x, z, 1.0e7);
        let (sin, cos) = mech.heading_degrees.to_radians().sin_cos();
        let at = [mech.position.x, mech.position.y, mech.position.z];
        let world = |v: [f32; 3]| {
            [
                at[0] + v[0] * cos + v[2] * sin,
                at[1] + v[1] + lift,
                at[2] - v[0] * sin + v[2] * cos,
            ]
        };
        let fed = client.mech_gaits.fed(Walker::Player);
        let face = {
            let q = mech.support_query();
            let forward = mech.forward();
            support.normal_at(q.x, q.z, q.y).map_or(0.0, |n| {
                mercs_sim::slope_pull::heading_slope(forward.x, forward.z, n)
            })
        };
        let slope4 = {
            let a = ground(at[0] + sin * 2.0 * METRE, at[2] + cos * 2.0 * METRE);
            let b = ground(at[0] - sin * 2.0 * METRE, at[2] - cos * 2.0 * METRE);
            ((a - b) / (4.0 * METRE)).atan().to_degrees()
        };
        let mut row = format!(
            "{time:.5},{tick},{:.2},{:.2},{:.2},{:.3},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.4},{:.4},{},{},{face:.5},{slope4:.3},{:.5}",
            at[0],
            at[1],
            at[2],
            mech.heading_degrees,
            mercs_sim::movement::classic_displayed_speed(mercs_sim::movement::Vector3 {
                x: mech.motion_x.velocity,
                y: mech.motion_y.velocity,
                z: mech.motion_z.velocity,
            }),
            fed.map_or(f32::NAN, |f| f.speed),
            fed.map_or(f32::NAN, |f| f.drift),
            fed.map_or(f32::NAN, |f| f.turn_rate),
            (mech.commanded_speed() - mech.slope_shift) * tps as f32,
            mech.slope_shift * tps as f32,
            mech.throttle_ramp.current,
            super::run_share(mech.throttle_ramp.current),
            u8::from(mech.supported),
            u8::from(mech.jets_firing),
            fed.map_or(f32::NAN, |f| f.dt),
        );
        let pose = client.mech_gaits.pose(Walker::Player, &chassis);
        let ends = sole_ends(client, &rig.rig.legs);
        #[allow(clippy::needless_range_loop)]
        for l in 0..2 {
            let frame = fed.map(|f| f.frame);
            let _ = write!(
                row,
                ",{},{},{}",
                frame.map_or(0, |f| u8::from(f.down[l])),
                frame.map_or(0, |f| u8::from(f.plants[l])),
                frame.map_or(0, |f| u8::from(f.clamped[l])),
            );
            let leg = &rig.rig.legs[l];
            let mut points: Vec<[f32; 3]> = pose.map_or_else(Vec::new, |p| {
                leg.posed_points(p).into_iter().map(world).collect()
            });
            // hip, knee, ankle, foot: a leg with no ankle repeats its knee.
            while points.len() < 4 && !points.is_empty() {
                let at = points.len() - 1;
                points.insert(at, points[at - 1]);
            }
            let tips =
                ends[l].map(|e| e.map(|(part, p)| pose.map(|pose| world(posed(pose, part, p)))));
            let heel = tips.and_then(|t| t[0]);
            let toe = tips.and_then(|t| t[1]);
            let nan = [f32::NAN; 3];
            for p in points
                .iter()
                .copied()
                .chain(std::iter::repeat(nan))
                .take(4)
                .chain([heel.unwrap_or(nan), toe.unwrap_or(nan)])
                .chain([frame.map_or(nan, |f| f.footholds[l])])
            {
                let _ = write!(row, ",{:.2},{:.2},{:.2}", p[0], p[1], p[2]);
            }
            let mid = match (heel, toe) {
                (Some(h), Some(t)) => ground((h[0] + t[0]) * 0.5, (h[2] + t[2]) * 0.5),
                _ => f32::NAN,
            };
            let _ = write!(row, ",{mid:.2}");
        }
        let pelvis = pose.map_or([f32::NAN; 3], |p| {
            let legs = &rig.rig.legs;
            let hips =
                [0, 1].map(|l| world(posed(p, legs[l].joints[0].part, legs[l].joints[0].rest)));
            [0, 1, 2].map(|c| (hips[0][c] + hips[1][c]) * 0.5)
        });
        let _ = write!(
            row,
            ",{:.2},{:.2},{:.2},{:.2}",
            pelvis[0],
            pelvis[1],
            pelvis[2],
            ground(at[0], at[2])
        );
        writeln!(csv, "{row}").expect("the CSV writes");
        rows += 1;
        // The frames from beside the Mech: across its heading, a few legs
        // out, at its hips' height.
        if let Some(f) = frames.as_mut() {
            for (k, &t) in shots.iter().enumerate().take(64) {
                if time >= t && time < t + span {
                    let n = shot_frames[k];
                    shot_frames[k] += 1;
                    if n % every.max(1) == 0 {
                        let side = if right { [-cos, sin] } else { [cos, -sin] };
                        let leg = rig.rig.legs[0].chain_length();
                        f.shoot(
                            client,
                            &format!("{t:.1}"),
                            n / every.max(1),
                            side,
                            leg * legs_out,
                            leg * 1.0,
                        );
                    }
                }
            }
        }
    }
    csv.flush().expect("the CSV writes");
    let playback = client.flight_playback.as_ref();
    println!(
        "{rows} frames written to {out}; {presented} presented; the replay's checkpoints: {} matched, drifted at {:?}",
        playback.map_or(0, |p| p.matched),
        playback.and_then(|p| p.diverged_at),
    );
    if let Some(f) = &frames {
        println!("{} stills written under {}", f.written, f.dir.display());
    }
}
