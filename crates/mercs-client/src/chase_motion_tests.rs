//! **How the outside camera moves beside walls and among buildings**, frame
//! by frame: a Mech walked and turned beside the archive's own scenery, the
//! camera following it at 60 and at 180 frames a second, its distance and
//! its place measured; the same walk in the open is the control.
use crate::{Vec3, chase};
use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::Track;
use mercs_sim::mission_runtime::MissionRuntime;

/// One tick of a walk: the Mech's eye point and its aim ray.
type Pose = (Vec3, Vec3);

/// What a camera's flight over a walk measured, in world units (a
/// centimetre): how often its distance turned from growing to shrinking or
/// back by more than 2 cm a frame, the largest move of the camera about the
/// Mech from one frame to the next, the largest change of its distance a
/// frame inward and outward, the shortest and the mean distance, and the
/// frames its eye stood in or behind geometry.
#[derive(Debug, Default, Clone, Copy)]
struct Motion {
    frames: usize,
    reversals: usize,
    step: f32,
    inward: f32,
    outward: f32,
    nearest: f32,
    mean: f32,
    behind: usize,
    inside: usize,
}

/// The camera's distances and offsets over `poses`, a frame every `every`
/// ticks, the first second (out of the cockpit) left out.
fn fly(runtime: &MissionRuntime, extent: f32, poses: &[Pose], every: usize) -> (Motion, Vec<f32>) {
    let mut track = Track::default();
    track.size(extent);
    let mut last: Option<(Vec3, f32, f32)> = None;
    let mut heading = 0_i32;
    let mut out = Motion {
        nearest: f32::MAX,
        ..Motion::default()
    };
    let mut distances = Vec::new();
    let mut eye = poses[0].0;
    let ground = |x: f32, z: f32, y: f32| runtime.support.height_at(x, z, y);
    for tick in (0..poses.len()).step_by(every) {
        let (at, ray) = poses[tick];
        chase::follow(&mut track, runtime, at, ray, every as f32, 0.0, eye);
        eye = track.placement(at, 0.0, &ground).eye;
        if tick < 181 {
            continue;
        }
        let offset = eye.minus(at);
        let distance = offset.length();
        // The Mech itself follows a drop of up to a metre in one tick: the
        // camera stays where it is, and the distance changes by the Mech's
        // step, not by the camera's.
        if let Some((before, was, stood)) = last
            && (at.y - stood).abs() < 50.0
        {
            let change = distance - was;
            let step = offset.minus(before).length();
            if step > 300.0 && std::env::var_os("MERCS_CHASE_TRACE").is_some() {
                println!(
                    "chase: step {step:.0} at tick {tick}, every {every}: {before:?} to {offset:?}, the Mech's eye {at:?}, the ground under it {:.0}, met {:?}",
                    ground(eye.x, eye.z, eye.y),
                    chase::met(runtime, at, eye, distance)
                );
            }
            out.step = out.step.max(step);
            out.inward = out.inward.max(-change);
            out.outward = out.outward.max(change);
            if change.abs() > 2.0 {
                let now = change.signum() as i32;
                if heading != 0 && now != heading {
                    out.reversals += 1;
                }
                heading = now;
            }
        }
        last = Some((offset, distance, at.y));
        out.frames += 1;
        out.nearest = out.nearest.min(distance);
        out.mean += distance;
        out.behind += usize::from(chase::behind_scenery(runtime, at, eye));
        out.inside += usize::from(chase::inside_scenery(runtime, at, eye));
        distances.push(distance);
    }
    out.mean /= out.frames.max(1) as f32;
    (out, distances)
}

/// **A walk beside the archive's buildings, the camera measured**: for each
/// scene, eight of its buildings (10 to 90 m across, over 12 m tall) and
/// four of its thin uprights, the Mech set 14 m off a face, walked along it
/// for five seconds, turned about for six, and walked away turning; then the
/// same in the open. `MERCS_CHASE_SCENES` names the scenes,
/// `MERCS_CHASE_TRACE` a folder for each walk's distances, a line a frame.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_camera_beside_walls_and_among_buildings() {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("MW2.PRJ");
    let scenes = std::env::var("MERCS_CHASE_SCENES").unwrap_or("bet2scn1,wol1scn1".to_owned());
    let trace = std::env::var_os("MERCS_CHASE_TRACE").map(std::path::PathBuf::from);
    for scene in scenes.split(',') {
        let sound = crate::audio::SoundHost::null(&bytes);
        let crate::MissionBuild { mut client, .. } =
            crate::build_mission(&bytes, &path, &[scene.to_owned()], None, None, sound)
                .unwrap_or_else(|| panic!("{scene} builds"));
        let idle = ActionState::default();
        while !client.runtime.pilots[0].mech.power.running() {
            Simulation::step(&mut client, &idle);
        }
        let extent = client.player_extent();
        let sizes: Vec<([f32; 3], [f32; 2], bool)> = client
            .runtime
            .scenery
            .iter()
            .map(|t| {
                (
                    [t.max.x - t.min.x, t.max.y - t.min.y, t.max.z - t.min.z],
                    [(t.min.x + t.max.x) / 2.0, (t.min.z + t.max.z) / 2.0],
                    t.polygons.is_some(),
                )
            })
            .collect();
        let across = |s: &[f32; 3]| (s[0].min(s[2]), s[0].max(s[2]));
        let class = |s: &[f32; 3]| {
            let (thin, wide) = across(s);
            match (thin, wide, s[1]) {
                (_, wide, tall)
                    if (1_000.0..9_000.0).contains(&wide) && thin > 600.0 && tall > 1_200.0 =>
                {
                    "building"
                }
                (_, wide, tall) if wide < 400.0 && tall > 800.0 => "upright",
                (thin, _, tall) if thin < 150.0 && tall > 200.0 => "fence",
                _ => "other",
            }
        };
        let mut counts = std::collections::BTreeMap::<&str, usize>::new();
        for (s, _, _) in &sizes {
            *counts.entry(class(s)).or_default() += 1;
        }
        println!("chase: {scene}: extent {extent:.0}, scenery {counts:?}");
        let pick = |wanted: &str, n: usize| -> Vec<(String, [f32; 2], f32)> {
            let all: Vec<_> = sizes.iter().filter(|(s, ..)| class(s) == wanted).collect();
            let every = (all.len() / n).max(1);
            all.iter()
                .step_by(every)
                .take(n)
                .map(|(s, at, polygons)| {
                    (
                        format!(
                            "{wanted} {:.0} by {:.0} by {:.0} m{}",
                            s[0] / 100.0,
                            s[2] / 100.0,
                            s[1] / 100.0,
                            if *polygons { ", a mesh" } else { "" }
                        ),
                        [at[0] + s[0] / 2.0 + 1_400.0, at[1] - s[2] / 2.0],
                        0.0,
                    )
                })
                .collect()
        };
        let mut starts = pick("building", 8);
        starts.extend(pick("upright", 4));
        starts.extend(pick("fence", 2));
        // The control: the place of a coarse grid about the scene's scenery
        // farthest from any of it.
        let start = client.runtime.pilots[0].mech.position;
        let open = (-20..=20)
            .flat_map(|i| (-20..=20).map(move |j| (i, j)))
            .map(|(i, j)| [start.x + i as f32 * 5_000.0, start.z + j as f32 * 5_000.0])
            .map(|p| {
                let near = client
                    .runtime
                    .scenery
                    .iter()
                    .filter(|t| t.max.y - t.min.y > 300.0 && t.max.x - t.min.x < 30_000.0)
                    .map(|t| {
                        let dx = (t.min.x - p[0]).max(p[0] - t.max.x).max(0.0);
                        let dz = (t.min.z - p[1]).max(p[1] - t.max.z).max(0.0);
                        dx.hypot(dz)
                    })
                    .fold(f32::MAX, f32::min);
                (p, near)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .expect("a grid");
        starts.push((format!("OPEN, {:.0} m clear", open.1 / 100.0), open.0, 0.0));
        let mut total = [Motion::default(); 2];
        for (n, (name, [x, z], heading)) in starts.iter().enumerate() {
            let mech = &mut client.sim.runtime.pilots[0].mech;
            mech.position.x = *x;
            mech.position.z = *z;
            mech.heading_degrees = *heading;
            let mut poses = Vec::new();
            for tick in 0..18 * 181 {
                let second = tick as f32 / 181.0;
                let (throttle, turn) = match second {
                    s if s < 1.0 => (0.0, 0.0),
                    s if s < 6.0 => (0.6, 0.0),
                    s if s < 12.0 => (0.0, 1.0),
                    _ => (0.5, -0.4),
                };
                let actions = ActionState {
                    throttle,
                    turn,
                    ..ActionState::default()
                };
                Simulation::step(&mut client, &actions);
                let (at, _) = client.outside_subject();
                let aim = client.runtime.pilots[0].mech.aim_direction();
                let ray = Vec3::new(aim.x, aim.y, aim.z);
                let ray = Vec3::new(
                    ray.x * crate::RETICLE_REACH,
                    ray.y * crate::RETICLE_REACH,
                    ray.z * crate::RETICLE_REACH,
                );
                poses.push((at, ray));
            }
            for (k, every) in [3_usize, 1].into_iter().enumerate() {
                let (m, distances) = fly(&client.runtime, extent, &poses, every);
                println!(
                    "chase: {scene} {n:2} {name:36} {:3} fps: reversals {:3}, largest step {:6.1}, in {:6.1}, out {:6.1}, nearest {:6.0}, mean {:6.0}, behind {}, inside {}",
                    181 / every,
                    m.reversals,
                    m.step,
                    m.inward,
                    m.outward,
                    m.nearest,
                    m.mean,
                    m.behind,
                    m.inside
                );
                if !name.starts_with("OPEN") {
                    let t = &mut total[k];
                    t.frames += m.frames;
                    t.reversals += m.reversals;
                    t.step = t.step.max(m.step);
                    t.inward = t.inward.max(m.inward);
                    t.outward = t.outward.max(m.outward);
                    t.behind += m.behind;
                    t.inside += m.inside;
                }
                if let Some(folder) = &trace {
                    let lines: String = distances.iter().map(|d| format!("{d:.1}\n")).collect();
                    let file = format!("{scene}-{n:02}-{}.txt", 181 / every);
                    std::fs::write(folder.join(file), lines).expect("the trace");
                }
            }
        }
        println!("chase: {scene} ALL WALKS 60 fps {:?}", total[0]);
        println!("chase: {scene} ALL WALKS 180 fps {:?}", total[1]);
        for (t, fps) in total.iter().zip([60.0, 180.0]) {
            assert_eq!(t.inside + t.behind, 0, "{scene}: in or behind geometry");
            // It turned back 190 times in one walk at 60 frames a second and
            // 900 at 180, and went out at 400 m a second.
            let walks = starts.len() - 1;
            assert!(
                t.reversals < 8 * walks,
                "{scene}: {} reversals",
                t.reversals
            );
            assert!(
                t.outward * fps < 3_000.0,
                "{scene}: out {} a frame",
                t.outward
            );
        }
    }
}
