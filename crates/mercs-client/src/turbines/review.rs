//! **The turbines' review** (W8): `iva1scn1`'s first turbine drawn from in
//! front of its blades at a run of ticks, by the GPU world and by the CPU
//! stage, standing and then destroyed as a shot destroys it, with the
//! lever's control; written as frames for the owner. A test that runs only
//! when `MERCS_TURBINES_REVIEW_OUT` names a new folder, with `MERCS_PRJ`.
//!
//! Checks it prints and asserts: the six blades are bound, each to a static;
//! **the anchor**, a frame drawn twice matches to the pixel; **turning**,
//! pixels change between two ticks a few frames apart that do not change
//! between the same two ticks with the blades stood still (the sky's clouds
//! and the radar's sweep move with the tick as well), in both world
//! renderers; **the control** (`MERCS_TURBINES=off`'s rule) differs from
//! turning at one tick; **destroyed**, the turbine and both its blades carry
//! the removal's bit and nothing of theirs turns.

use std::path::{Path, PathBuf};

use mercs_render::camera::{Placement, ViewMode};
use mercs_render::math::Vec3;
use mercs_render::raster::Framebuffer;
use mercs_sim::movement::Vector3;
use mercs_sim::sensors::ContactFlags;

use crate::resident_world::ResidentWorld;
use crate::test_switches::Environment;

/// A frame's size.
const W: u32 = 960;
const H: u32 = 540;

/// Abort, releasing the GPU, if a phase takes longer than two minutes.
struct Watchdog(std::sync::mpsc::Sender<()>);

fn watchdog(phase: &'static str) -> Watchdog {
    const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
    let (done, wait) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
            eprintln!(
                "turbines review, {phase}: no result in {LIMIT:?}; aborting to release the GPU"
            );
            std::process::abort();
        }
    });
    Watchdog(done)
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

/// Pixels differing in R, G or B.
fn differing(a: &Framebuffer, b: &Framebuffer) -> usize {
    a.colour
        .iter()
        .zip(&b.colour)
        .filter(|(a, b)| a[..3] != b[..3])
        .count()
}

fn write(path: &Path, frame: &Framebuffer) {
    let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
    std::fs::write(path, png).expect("the frame writes");
}

/// **Destroy a static as a shot does**: a round with damage to spare, fired
/// at its collider from outside along whichever axis meets it first, and the
/// runtime stepped until its collider is removed (`world_assets_review`'s
/// way).
fn destroy(client: &mut crate::Client, key: &(String, i16)) -> bool {
    use mercs_sim::projectiles;
    let Some(index) = client.world.scenery_keys.iter().position(|k| k == key) else {
        return false;
    };
    let runtime = &mut client.runtime;
    for _ in 0..6 {
        if runtime.scenery_removed.contains(&index) {
            return true;
        }
        let collider = runtime.scenery[index];
        let to = Vector3 {
            x: f32::midpoint(collider.min.x, collider.max.x),
            y: f32::midpoint(collider.min.y, collider.max.y),
            z: f32::midpoint(collider.min.z, collider.max.z),
        };
        let line = [
            Vector3 {
                x: collider.min.x - 2_500.,
                ..to
            },
            Vector3 {
                x: collider.max.x + 2_500.,
                ..to
            },
            Vector3 {
                z: collider.min.z - 2_500.,
                ..to
            },
            Vector3 {
                z: collider.max.z + 2_500.,
                ..to
            },
            Vector3 {
                y: collider.max.y + 2_500.,
                ..to
            },
        ]
        .into_iter()
        .find_map(|from| {
            let beyond = Vector3 {
                x: to.x + (to.x - from.x) * 0.01,
                y: to.y + (to.y - from.y) * 0.01,
                z: to.z + (to.z - from.z) * 0.01,
            };
            let nearest = runtime
                .scenery
                .iter()
                .enumerate()
                .filter(|(i, _)| !runtime.scenery_removed.contains(i))
                .filter_map(|(i, c)| {
                    projectiles::segment_hit(from, beyond, c, &runtime.scenery_polygons)
                        .map(|h| (i, h.distance))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            nearest.filter(|(i, _)| *i == index).map(|_| (from, beyond))
        });
        let Some((from, to)) = line else {
            return false;
        };
        runtime.projectiles.spawn(projectiles::Spawn {
            position: from,
            velocity: Vector3 {
                x: (to.x - from.x) / 10.,
                y: (to.y - from.y) / 10.,
                z: (to.z - from.z) / 10.,
            },
            acceleration: Vector3::default(),
            damage: 1_000_000.,
            heat_payload: 0.,
            source: runtime.player_shot_source(),
            impact_effect: -1,
            lifetime_ticks: 200,
            cadence_remainder: 0,
            weapon_type: 0,
            streak: false,
            carries_light: false,
            target: None,
        });
        for _ in 0..15 {
            runtime.step(&mercs_sim::mech::MechInput::default());
        }
    }
    runtime.scenery_removed.contains(&index)
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs original MW2.PRJ and the GPU; MERCS_TURBINES_REVIEW_OUT names a new folder"]
fn the_turbines_turn_and_stop_review() {
    let Ok(out) = std::env::var("MERCS_TURBINES_REVIEW_OUT") else {
        eprintln!("MERCS_TURBINES_REVIEW_OUT is not set; the review is not drawn");
        return;
    };
    let out = PathBuf::from(out);
    assert!(
        !out.exists(),
        "{} exists: the review writes a new folder",
        out.display()
    );
    std::fs::create_dir_all(&out).expect("the folder is made");
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive reads");
    let mut environment = Environment::hold();
    environment.set("MERCS_RESOLUTION", format!("{W}x{H}"));
    environment.remove(super::LEVER);
    // Nothing else that moves with the tick: iva1's snow is a function of
    // the mission's time, and the control compares two ticks.
    environment.set("MERCS_FALLS", "none");
    let arguments: Vec<String> = ["iva1scn1", "--mech", "catapult"]
        .map(String::from)
        .to_vec();
    let built = {
        let _watch = watchdog("the mission");
        crate::build_mission(
            &bytes,
            &path,
            &arguments,
            Some("catapult".to_owned()),
            None,
            crate::audio::SoundHost::null(&bytes),
        )
        .expect("the mission builds")
    };
    let mut client = built.client;
    client.boot_watch.skip = true;
    client.eight_bit = false;

    let blades = &client.turbines.blades;
    for blade in blades {
        println!(
            "turbines review: {}#{} {:?} a {} s, static {:?}, {} face runs",
            blade.resource,
            blade.key,
            blade.task.degrees,
            blade.task.ticks_per_period() / 181.0,
            blade.handle,
            blade.ranges.len()
        );
    }
    assert_eq!(blades.len(), 6, "six blades");
    assert!(
        blades.iter().all(|b| b.handle.is_some()),
        "each blade is a static"
    );
    assert!(client.turbines.enabled);

    // In front of turbine 4's blades: along blade 6's axle, 45 m out and a
    // little to the side and below, looking at its hub.
    let first = blades.iter().find(|b| b.key == 6).expect("blade 6");
    let hub = first.frame.apply([0.0, 0.0, 0.0]);
    let axle = [
        first.frame.rows[0][2],
        first.frame.rows[1][2],
        first.frame.rows[2][2],
    ];
    let side = [axle[2], 0.0, -axle[0]];
    let eye = [
        hub[0] + axle[0] * 4_500.0 + side[0] * 1_200.0,
        hub[1] - 900.0,
        hub[2] + axle[2] * 4_500.0 + side[2] * 1_200.0,
    ];
    let v = |p: [f64; 3]| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
    println!("turbines review: hub {hub:?}, axle {axle:?}, eye {eye:?}");
    client.review_camera = Some(Placement::at(v(eye), v(hub)));

    let mut device = crate::hardware::Hardware::headless(W, H).expect("a hardware device");
    device.upload_images(&client.world.images);
    let floor = client.ground.face(0.0, 0.0, crate::GROUND_ALBEDO);
    let fan = crate::resident_world::fan();
    let mut layer = Framebuffer::new(W, H);
    let mut draw = |client: &crate::Client, device: &mut crate::hardware::Hardware| {
        let _watch = watchdog("a frame");
        let stats = crate::compose_hardware(device, client, ViewMode::Chase, None, &mut layer);
        assert!(
            matches!(stats, Ok(Some(_))),
            "the frame composes: {stats:?}"
        );
        device.read_back().expect("the frame reads back")
    };
    // A run of ticks: a frame every 8 ticks (44 ms), 12 of them.
    let start = client.runtime.tick.max(0);
    let ticks: Vec<i32> = (0..12).map(|k| start + 181 + 8 * k).collect();
    let mut lines = Vec::new();
    for renderer in ["gpu", "cpu"] {
        if renderer == "gpu" {
            let _watch = watchdog("the upload");
            let world = ResidentWorld::of(&client.world, &client.reach, floor.as_ref());
            assert!(
                world.upload(&client.world, floor.as_ref(), fan, &mut device),
                "the world uploads"
            );
            client.resident_world = Some(world);
        } else {
            client.resident_world = None;
        }
        let mut frames = Vec::new();
        for (k, tick) in ticks.iter().enumerate() {
            client.runtime.tick = *tick;
            let frame = draw(&client, &mut device);
            write(&out.join(format!("{renderer}-turning-{k:02}.png")), &frame);
            frames.push(frame);
        }
        // The control: the lever's rule stands them still. The sky's clouds
        // and the radar's sweep move with the tick too, so what is the
        // blades' own is what changes between two ticks turning and not
        // between the same two ticks standing still.
        client.turbines.enabled = false;
        client.runtime.tick = ticks[0];
        let still_a = draw(&client, &mut device);
        let anchor = differing(&still_a, &draw(&client, &mut device));
        client.runtime.tick = ticks[1];
        let still_b = draw(&client, &mut device);
        client.turbines.enabled = true;
        write(&out.join(format!("{renderer}-still-00.png")), &still_a);
        write(&out.join(format!("{renderer}-still-01.png")), &still_b);
        let still = differing(&still_a, &still_b);
        let turned = differing(&frames[0], &frames[1]);
        let blades_only = frames[0]
            .colour
            .iter()
            .zip(&frames[1].colour)
            .zip(still_a.colour.iter().zip(&still_b.colour))
            .filter(|((t0, t1), (s0, s1))| t0[..3] != t1[..3] && s0[..3] == s1[..3])
            .count();
        let against_still = differing(&frames[0], &still_a);
        let line = format!(
            "turbines review: {renderer}: the anchor (standing still, one tick drawn twice) {anchor} px; 8 ticks apart: turning {turned} px differ, standing still {still} px (the sky and the radar), {blades_only} px that change turning and not standing still; turning against standing still at the first tick {against_still} px"
        );
        println!("{line}");
        lines.push(line);
        assert_eq!(anchor, 0, "{renderer}: the anchor");
        assert!(blades_only > 0, "{renderer}: the blades turn");
        assert!(against_still > 0, "{renderer}: the lever stands them still");
    }
    client.resident_world = None;

    // Destroyed: the turbine, and its blades with it.
    client.runtime.tick = ticks[ticks.len() - 1];
    let key = ("IVA1ARE1".to_string(), 4i16);
    let done = {
        let _watch = watchdog("the destruction");
        destroy(&mut client, &key)
    };
    println!("turbines review: IVA1ARE1#4 destroyed: {done}");
    assert!(done, "the turbine is destroyed");
    let destroyed = |handle| {
        client
            .runtime
            .world
            .flags(handle)
            .is_some_and(|f: ContactFlags| f.contains(ContactFlags::DESTRUCTION_B))
    };
    let on_four: Vec<_> = client
        .turbines
        .blades
        .iter()
        .filter(|b| b.key == 6 || b.key == 8)
        .map(|b| (b.key, b.handle.is_some_and(destroyed)))
        .collect();
    println!("turbines review: turbine 4's blades destroyed with it: {on_four:?}");
    assert!(
        on_four.iter().all(|(_, gone)| *gone),
        "both blades go with the turbine"
    );
    let turning_now = client.turbines.turning(&client.runtime).count();
    println!("turbines review: blades still turning: {turning_now} (of 6)");
    assert_eq!(turning_now, 4, "the other two turbines' four turn on");
    let mut wrecked = Vec::new();
    {
        let world = ResidentWorld::of(&client.world, &client.reach, floor.as_ref());
        assert!(
            world.upload(&client.world, floor.as_ref(), fan, &mut device),
            "the world uploads"
        );
        client.resident_world = Some(world);
    }
    let after = client.runtime.tick;
    for k in 0..6 {
        // The wreck's pieces fly on with the steps; the blades turn no more.
        for _ in 0..8 {
            client.runtime.step(&mercs_sim::mech::MechInput::default());
        }
        let frame = draw(&client, &mut device);
        write(&out.join(format!("gpu-wreck-{k:02}.png")), &frame);
        wrecked.push(frame);
    }
    let line =
        format!("turbines review: destroyed from tick {after}: 6 frames, 8 ticks apart, written");
    println!("{line}");
    lines.push(line);
    std::fs::write(out.join("review.txt"), lines.join("\n") + "\n").expect("the summary writes");
}

/// **The six blades' speeds** (W9, the owner's Q7 of stage 3: blade 26 at
/// 120 degrees a second): each blade's turn over one second (181 ticks),
/// summed tick by tick from the turn the client draws, printed and
/// asserted (90 or 120, blade 26 at 120 as corrected and at 1,201 as
/// authored), and each turbine drawn from in front of its blades by the GPU
/// world over that second, 12 frames 15 ticks apart, and over a sixth of it
/// for the fast blade, 12 frames 2 ticks apart; turbine 22 (blades 24 and
/// 26) as corrected and as authored. Runs only when
/// `MERCS_TURBINES_SPEEDS_OUT` names a new folder, with `MERCS_PRJ`.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs original MW2.PRJ and the GPU; MERCS_TURBINES_SPEEDS_OUT names a new folder"]
fn the_six_blades_speeds_review() {
    let Ok(out) = std::env::var("MERCS_TURBINES_SPEEDS_OUT") else {
        eprintln!("MERCS_TURBINES_SPEEDS_OUT is not set; the review is not drawn");
        return;
    };
    let out = PathBuf::from(out);
    assert!(!out.exists(), "{} exists: a new folder", out.display());
    std::fs::create_dir_all(&out).expect("the folder is made");
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive reads");
    let mut environment = Environment::hold();
    environment.set("MERCS_RESOLUTION", format!("{W}x{H}"));
    environment.remove(super::LEVER);
    environment.remove(mercs_app::spin_tasks::AUTHORED_LEVER);
    environment.set("MERCS_FALLS", "none");
    let arguments: Vec<String> = ["iva1scn1", "--mech", "catapult"]
        .map(String::from)
        .to_vec();
    let built = {
        let _watch = watchdog("the mission");
        crate::build_mission(
            &bytes,
            &path,
            &arguments,
            Some("catapult".to_owned()),
            None,
            crate::audio::SoundHost::null(&bytes),
        )
        .expect("the mission builds")
    };
    let mut client = built.client;
    client.boot_watch.skip = true;
    client.eight_bit = false;
    let start = client.runtime.tick.max(0) + 181;

    // One second's turn of each blade, summed over single ticks so a fast
    // turn is not folded by the modulo.
    let second = |client: &crate::Client| -> Vec<(i16, f64)> {
        client
            .turbines
            .blades
            .iter()
            .map(|blade| {
                let ticks = blade.task.ticks_per_period();
                let mut total = 0.0;
                for t in 0..181i64 {
                    let a = mercs_sim::spin_motion::classic_spin_degrees(
                        blade.task.degrees,
                        ticks,
                        i64::from(start) + t,
                    )[2];
                    let b = mercs_sim::spin_motion::classic_spin_degrees(
                        blade.task.degrees,
                        ticks,
                        i64::from(start) + t + 1,
                    )[2];
                    total += (b - a).rem_euclid(360.0);
                }
                (blade.key, total)
            })
            .collect()
    };
    let corrected = second(&client);
    let mut lines = vec![format!(
        "blade speeds, as corrected (degrees a second): {corrected:?}; {}",
        client.turbines.describe("iva1scn1").unwrap_or_default()
    )];
    for (key, speed) in &corrected {
        let want = match key {
            6 | 17 | 26 => 120.0,
            _ => 90.0,
        };
        assert!((speed - want).abs() < 0.01, "blade {key}: {speed}");
    }
    let twenty_six = client
        .turbines
        .blades
        .iter()
        .position(|b| b.key == 26)
        .expect("blade 26");
    let meant = client.turbines.blades[twenty_six].task.clone();
    let authored = mercs_formats::spin_task::parse_spin_task("26;0,0,1201.0").expect("a task");
    client.turbines.blades[twenty_six].task = authored.clone();
    let as_authored = second(&client);
    lines.push(format!(
        "blade speeds, as authored (MERCS_SPIN_TASKS=authored): {as_authored:?}"
    ));
    let fast = as_authored.iter().find(|(k, _)| *k == 26).expect("26").1;
    assert!((fast - 1201.0).abs() < 0.01, "blade 26 as authored: {fast}");
    client.turbines.blades[twenty_six].task = meant.clone();
    for line in &lines {
        println!("turbines speeds: {line}");
    }

    let mut device = crate::hardware::Hardware::headless(W, H).expect("a hardware device");
    device.upload_images(&client.world.images);
    let floor = client.ground.face(0.0, 0.0, crate::GROUND_ALBEDO);
    let fan = crate::resident_world::fan();
    {
        let _watch = watchdog("the upload");
        let world = ResidentWorld::of(&client.world, &client.reach, floor.as_ref());
        assert!(
            world.upload(&client.world, floor.as_ref(), fan, &mut device),
            "the world uploads"
        );
        client.resident_world = Some(world);
    }
    let mut layer = Framebuffer::new(W, H);
    let mut draw = |client: &crate::Client, device: &mut crate::hardware::Hardware| {
        let _watch = watchdog("a frame");
        let stats = crate::compose_hardware(device, client, ViewMode::Chase, None, &mut layer);
        assert!(
            matches!(stats, Ok(Some(_))),
            "the frame composes: {stats:?}"
        );
        device.read_back().expect("the frame reads back")
    };
    let v = |p: [f64; 3]| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
    // Each turbine from in front of its first blade, 45 m out along the
    // axle, a little to the side and below.
    for (turbine, front) in [(4, 6), (13, 17), (22, 26)] {
        let blade = client
            .turbines
            .blades
            .iter()
            .find(|b| b.key == front)
            .expect("the blade");
        let hub = blade.frame.apply([0.0, 0.0, 0.0]);
        let axle = [
            blade.frame.rows[0][2],
            blade.frame.rows[1][2],
            blade.frame.rows[2][2],
        ];
        let side = [axle[2], 0.0, -axle[0]];
        let eye = [
            hub[0] - axle[0] * 4_500.0 + side[0] * 1_200.0,
            hub[1] - 900.0,
            hub[2] - axle[2] * 4_500.0 + side[2] * 1_200.0,
        ];
        client.review_camera = Some(Placement::at(v(eye), v(hub)));
        let runs: Vec<(&str, bool)> = if turbine == 22 {
            vec![("corrected", false), ("authored", true)]
        } else {
            vec![("as-read", false)]
        };
        for (label, authored_26) in runs {
            if authored_26 {
                client.turbines.blades[twenty_six].task = authored.clone();
            }
            for (span, step) in [("second", 15), ("sixth", 2)] {
                for k in 0..12 {
                    client.runtime.tick = start + step * k;
                    let frame = draw(&client, &mut device);
                    write(
                        &out.join(format!("turbine{turbine}-{label}-{span}-{k:02}.png")),
                        &frame,
                    );
                }
            }
            if authored_26 {
                client.turbines.blades[twenty_six].task = meant.clone();
            }
        }
    }
    client.resident_world = None;
    std::fs::write(out.join("speeds.txt"), lines.join("\n") + "\n").expect("the summary writes");
}
