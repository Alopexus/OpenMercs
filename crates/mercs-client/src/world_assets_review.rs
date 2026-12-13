//! **The review of the world's remade assets in flight** (W4): sig2scn1
//! drawn by the GPU world from the same cameras with the archive's world and
//! with the remade packages, each structure standing and then destroyed, and
//! each terrain sheet from the player's place, written as sheets for the
//! owner. A test that runs only when `MERCS_WORLD_ASSETS_REVIEW_OUT` names a
//! new folder (it sets `MERCS_INSPECT` for its cameras, which no other test
//! may see), with `MERCS_PRJ` and the packages in `MERCS_WORLD_ASSETS_DIR`.
//!
//! The panels are the flight's own frames: the chase view's composition
//! moved to a camera by `MERCS_INSPECT`, with its HUD. A structure is
//! destroyed as a shot destroys it (a round with the damage to spare, fired
//! at its collider through the projectile pool, `combat_tests`'
//! `shoot_random_structure`), so its form shows where the runtime's reveal
//! puts it and burns as it burns.
//!
//! Checks it prints and asserts: **the anchor**, the archive's world drawn
//! twice from the first camera, matches to the pixel; **the remade differs**
//! from the archive's in every structure's panel, standing and destroyed,
//! and in every sheet's; every structure aimed at is destroyed.
use super::{Matched, SheetDraw, package_dirs, pair, roots};
use crate::resident_world::ResidentWorld;
use crate::test_switches::Environment;
use mercs_render::camera::ViewMode;
use mercs_render::raster::Framebuffer;
use mercs_sim::movement::Vector3;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A panel's size.
const W: u32 = 960;
const H: u32 = 540;
/// The Catapult's eye height, archive units.
const EYE: f32 = 1_100.0;

/// Abort, releasing the GPU, if a phase takes longer than two minutes.
struct Watchdog(std::sync::mpsc::Sender<()>);

fn watchdog(phase: &'static str) -> Watchdog {
    const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
    let (done, wait) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
            eprintln!(
                "world assets review, {phase}: no result in {LIMIT:?}; aborting to release the GPU"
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

/// One camera: an eye and the point it looks at, world axes.
#[derive(Clone, Copy, Debug)]
struct Camera {
    eye: [f32; 3],
    at: [f32; 3],
}

impl Camera {
    fn lever(self) -> String {
        format!(
            "@{},{},{},{},{},{}",
            self.eye[0], self.eye[1], self.eye[2], self.at[0], self.at[1], self.at[2]
        )
    }
}

/// What a row of the review shows.
struct Subject {
    name: String,
    /// The placement a shot destroys, for a structure.
    target: Option<(String, i16)>,
    cameras: Vec<Camera>,
}

/// The box round a run of faces' corners.
fn extent(faces: &[mercs_render::raster::Face]) -> ([f32; 3], [f32; 3]) {
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    for face in faces {
        for p in face.live_positions() {
            for (axis, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                low[axis] = low[axis].min(v);
                high[axis] = high[axis].max(v);
            }
        }
    }
    (low, high)
}

/// **The cameras on each remade structure and sheet**: a structure's first
/// placement (by the world's face order) seen from the side facing the
/// player's start, wide and at a Mech's eye; a sheet seen from the player's
/// start and from halfway to its nearest face, at a Mech's eye.
fn subjects(client: &crate::Client, matched: &Matched) -> Vec<Subject> {
    let player = client.runtime.pilots[0].mech.position;
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for substitute in &matched.substitutes {
        let poly = substitute.package.poly.clone();
        if !seen.insert(poly.clone()) {
            continue;
        }
        let Some(run) = client.world.placement_faces.get(&substitute.placement) else {
            continue;
        };
        let faces = &client.world.faces[run.clone()];
        if substitute.package.sheet {
            // The face nearest the player, by its centre.
            let nearest = faces
                .iter()
                .map(|face| {
                    let live = face.live_positions();
                    let n = live.len() as f32;
                    let c = live.iter().fold([0.0f32; 3], |a, p| {
                        [a[0] + p.x / n, a[1] + p.y / n, a[2] + p.z / n]
                    });
                    let d = (c[0] - player.x).hypot(c[2] - player.z);
                    (d, c)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, centre)) = nearest else {
                continue;
            };
            let at = [centre[0], centre[1].min(4_000.0), centre[2]];
            let from = [player.x, EYE, player.z];
            let half = [
                f32::midpoint(from[0], at[0]),
                EYE,
                f32::midpoint(from[2], at[2]),
            ];
            out.push(Subject {
                name: poly,
                target: None,
                cameras: vec![Camera { eye: from, at }, Camera { eye: half, at }],
            });
            continue;
        }
        // Wrecks are reviewed through the standing structure they replace.
        if substitute.package.poly.starts_with("SC") {
            continue;
        }
        let (low, high) = extent(faces);
        let centre = [
            f32::midpoint(low[0], high[0]),
            f32::midpoint(low[1], high[1]),
            f32::midpoint(low[2], high[2]),
        ];
        let radius = ((high[0] - low[0]).hypot(high[2] - low[2]) * 0.5).max(1_500.0);
        let toward = (player.z - centre[2]).atan2(player.x - centre[0]);
        let at_height = |h: f32, d: f32, turn: f32| {
            let a = toward + turn;
            [centre[0] + d * a.cos(), h, centre[2] + d * a.sin()]
        };
        let wide = Camera {
            eye: at_height(high[1].max(EYE) + radius * 0.6, radius * 2.4, 0.0),
            at: centre,
        };
        let close = Camera {
            eye: at_height(EYE, radius * 1.3, 0.6),
            at: [
                centre[0],
                f32::midpoint(low[1], high[1]).min(EYE),
                centre[2],
            ],
        };
        out.push(Subject {
            name: poly,
            target: Some(substitute.placement.clone()),
            cameras: vec![wide, close],
        });
    }
    out
}

/// One frame of the chase view's composition from `camera`, with the world
/// the device holds.
fn frame(
    environment: &mut Environment,
    client: &mut crate::Client,
    device: &mut crate::hardware::Hardware,
    camera: Camera,
    layer: &mut Framebuffer,
) -> Framebuffer {
    environment.set("MERCS_INSPECT", camera.lever());
    let stats = crate::compose_hardware(device, client, ViewMode::Chase, None, layer);
    assert!(
        matches!(stats, Ok(Some(_))),
        "the frame composes: {stats:?}"
    );
    device.read_back().expect("the frame reads back")
}

/// Every camera's frame with `world` held.
fn frames(
    environment: &mut Environment,
    client: &mut crate::Client,
    device: &mut crate::hardware::Hardware,
    world: ResidentWorld,
    cameras: &[Camera],
) -> (Vec<Framebuffer>, ResidentWorld) {
    let mut layer = Framebuffer::new(W, H);
    client.resident_world = Some(world);
    let out = cameras
        .iter()
        .map(|&camera| frame(environment, client, device, camera, &mut layer))
        .collect();
    (out, client.resident_world.take().expect("held"))
}

/// **Destroy a structure as a shot does**: a round with damage to spare,
/// fired at its collider from outside along whichever axis meets it first,
/// and the runtime stepped until the structure's contact carries its
/// destruction. Whether it was destroyed.
fn destroy(client: &mut crate::Client, key: &(String, i16)) -> bool {
    use mercs_sim::projectiles;
    let Some(index) = client.world.scenery_keys.iter().position(|k| k == key) else {
        return false;
    };
    let runtime = &mut client.runtime;
    let destroyed = |runtime: &mercs_sim::mission_runtime::MissionRuntime| {
        runtime.scenery_removed.contains(&index)
    };
    for _ in 0..6 {
        if destroyed(runtime) {
            return true;
        }
        let collider = runtime.scenery[index];
        let aims: Vec<Vector3> = match collider.polygons {
            Some(mesh) => runtime.scenery_polygons
                [mesh.start as usize..(mesh.start + mesh.count) as usize]
                .iter()
                .map(|t| Vector3 {
                    x: t.iter().map(|v| v.x).sum::<f32>() / 3.,
                    y: t.iter().map(|v| v.y).sum::<f32>() / 3.,
                    z: t.iter().map(|v| v.z).sum::<f32>() / 3.,
                })
                .collect(),
            None => vec![Vector3 {
                x: f32::midpoint(collider.min.x, collider.max.x),
                y: f32::midpoint(collider.min.y, collider.max.y),
                z: f32::midpoint(collider.min.z, collider.max.z),
            }],
        };
        let line = aims.into_iter().find_map(|to| {
            [
                Vector3 {
                    y: collider.max.y + 2_500.,
                    ..to
                },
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
            })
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
    destroyed(runtime)
}

/// Pixels differing in R, G or B.
fn differing(a: &Framebuffer, b: &Framebuffer) -> usize {
    a.colour
        .iter()
        .zip(&b.colour)
        .filter(|(a, b)| a[..3] != b[..3])
        .count()
}

/// Write a frame as PNG.
fn write(path: &Path, frame: &Framebuffer) {
    let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
    std::fs::write(path, png).expect("the panel writes");
}

/// Panels side by side, rows under each other.
fn sheet(rows: &[Vec<&Framebuffer>]) -> Framebuffer {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0) as u32;
    let mut out = Framebuffer::new(W * columns.max(1), H * rows.len().max(1) as u32);
    for (r, row) in rows.iter().enumerate() {
        for (c, panel) in row.iter().enumerate() {
            for y in 0..H {
                let from = (y * W) as usize;
                let to = ((r as u32 * H + y) * out.width + c as u32 * W) as usize;
                out.colour[to..to + W as usize]
                    .copy_from_slice(&panel.colour[from..from + W as usize]);
            }
        }
    }
    out
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs original MW2.PRJ, the GPU and the packages; MERCS_WORLD_ASSETS_REVIEW_OUT names a new folder"]
fn the_remade_world_assets_review() {
    let Ok(out) = std::env::var("MERCS_WORLD_ASSETS_REVIEW_OUT") else {
        eprintln!("MERCS_WORLD_ASSETS_REVIEW_OUT is not set; the review is not drawn");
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
    // Held for the review's run: it sets `MERCS_INSPECT` per camera, and
    // runs alone (see the module's account).
    let mut environment = Environment::hold();
    environment.set("MERCS_RESOLUTION", format!("{W}x{H}"));
    let arguments: Vec<String> = ["sig2scn1", "--mech", "catapult"]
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
    let crate::MissionBuild {
        mut client,
        closure,
        ..
    } = built;
    client.boot_watch.skip = true;
    client.eight_bit = false;
    let matched = Arc::new(pair(
        &bytes,
        &closure,
        &client.world,
        &SheetDraw::every(),
        &package_dirs(&roots()),
    ));
    for line in &matched.report {
        println!("review: {line}");
    }
    assert!(!matched.substitutes.is_empty(), "no package matched");
    let subjects = subjects(&client, &matched);
    let cameras: Vec<Camera> = subjects.iter().flat_map(|s| s.cameras.clone()).collect();
    let mut device = crate::hardware::Hardware::headless(W, H).expect("a hardware device");
    device.upload_images(&client.world.images);
    let floor = client.ground.face(0.0, 0.0, crate::GROUND_ALBEDO);
    let fan = crate::resident_world::fan();
    let upload = |device: &mut crate::hardware::Hardware, client: &crate::Client, remade: bool| {
        let _watch = watchdog("an upload");
        let mut world = ResidentWorld::of(&client.world, &client.reach, floor.as_ref());
        if remade {
            world = world.with_assets(&client.world, matched.clone());
        }
        assert!(
            world.upload(&client.world, floor.as_ref(), fan, device),
            "the world uploads"
        );
        world
    };
    let mut panels: Vec<[Vec<Framebuffer>; 2]> = Vec::new();
    for state in ["standing", "destroyed"] {
        if state == "destroyed" {
            let _watch = watchdog("the destruction");
            for subject in &subjects {
                if let Some(key) = &subject.target {
                    let done = destroy(&mut client, key);
                    println!(
                        "review: {} at {}#{} destroyed: {done}",
                        subject.name, key.0, key.1
                    );
                    assert!(done, "{} is destroyed", subject.name);
                }
            }
        }
        let original = upload(&mut device, &client, false);
        let (original_frames, original) = {
            let _watch = watchdog("the archive's frames");
            frames(
                &mut environment,
                &mut client,
                &mut device,
                original,
                &cameras,
            )
        };
        if state == "standing" {
            let (again, _) = frames(
                &mut environment,
                &mut client,
                &mut device,
                original,
                &cameras[..1],
            );
            let anchor = differing(&original_frames[0], &again[0]);
            println!("review: the anchor, the archive's world drawn twice: {anchor} pixels differ");
            assert_eq!(anchor, 0, "the anchor");
        }
        let remade = upload(&mut device, &client, true);
        let (remade_frames, _) = {
            let _watch = watchdog("the remade frames");
            frames(&mut environment, &mut client, &mut device, remade, &cameras)
        };
        panels.push([original_frames, remade_frames]);
    }
    // The sheets: per subject, its cameras' rows, each original | remade,
    // and for a structure destroyed beside them.
    let mut at = 0;
    let mut checks = Vec::new();
    for subject in &subjects {
        let mut rows: Vec<Vec<&Framebuffer>> = Vec::new();
        for k in 0..subject.cameras.len() {
            let i = at + k;
            let mut row = vec![&panels[0][0][i], &panels[0][1][i]];
            let standing = differing(&panels[0][0][i], &panels[0][1][i]);
            let mut line = format!(
                "{} camera {k}: standing, {standing} pixels differ",
                subject.name
            );
            let mut differ = standing > 0;
            if subject.target.is_some() {
                row.push(&panels[1][0][i]);
                row.push(&panels[1][1][i]);
                let destroyed = differing(&panels[1][0][i], &panels[1][1][i]);
                line.push_str(&format!("; destroyed, {destroyed}"));
                differ &= destroyed > 0;
            }
            println!("review: {line}");
            checks.push((line, differ));
            for (state, frames) in [("standing", &panels[0]), ("destroyed", &panels[1])] {
                if state == "destroyed" && subject.target.is_none() {
                    continue;
                }
                write(
                    &out.join(format!(
                        "{}-{k}-{state}-original.png",
                        subject.name.to_ascii_lowercase()
                    )),
                    &frames[0][i],
                );
                write(
                    &out.join(format!(
                        "{}-{k}-{state}-remade.png",
                        subject.name.to_ascii_lowercase()
                    )),
                    &frames[1][i],
                );
            }
            rows.push(row);
        }
        write(
            &out.join(format!("sheet-{}.png", subject.name.to_ascii_lowercase())),
            &sheet(&rows),
        );
        at += subject.cameras.len();
    }
    let lines: Vec<String> = subjects
        .iter()
        .map(|s| {
            format!(
                "{}: {}",
                s.name,
                s.cameras
                    .iter()
                    .map(|c| c.lever())
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        })
        .collect();
    std::fs::write(
        out.join("cameras.txt"),
        format!(
            "MERCS_INSPECT per camera; columns: archive standing, remade standing, archive destroyed, remade destroyed\n{}\n\n{}\n",
            lines.join("\n"),
            checks
                .iter()
                .map(|(l, ok)| format!("{} {l}", if *ok { "ok" } else { "FAIL" }))
                .collect::<Vec<_>>()
                .join("\n")
        ),
    )
    .expect("the cameras write");
    for (line, ok) in checks {
        assert!(ok, "the remade differs from the archive's: {line}");
    }
}

/// **What the remade world costs, alternated in one process** (W4's
/// measurement beside the standard run's, which other GPU work on a shared
/// machine scatters): sig2scn1 at 3840x2160 from the review's first camera
/// on each remade package, drawn by three devices in turn, each holding one
/// world: the archive's, the remade structures alone (the sheets left the
/// original's, as `MERCS_WORLD_ASSETS_SHEETS=never` leaves them), and every
/// package. Thirteen rounds of twenty frames of each, the first round to
/// warm; per frame the CPU's time to compose and submit it and the time
/// until the device is idle after it, and **the GPU's own frame span** from
/// the profile's timers (`hardware::gpu_timer`, the frame level with its
/// hold, so the GPU starts when the CPU has recorded the frame). Prints the
/// medians and each device's timer report. Runs only with
/// `MERCS_WORLD_ASSETS_COST=1` (it sets `MERCS_INSPECT` and the profile's
/// levers).
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs original MW2.PRJ, the GPU and the packages; MERCS_WORLD_ASSETS_COST=1; a measurement: run alone with --nocapture"]
fn the_remade_world_assets_cost() {
    if std::env::var("MERCS_WORLD_ASSETS_COST").is_err() {
        eprintln!("MERCS_WORLD_ASSETS_COST is not set; nothing measured");
        return;
    }
    const SIZE: (u32, u32) = (3840, 2160);
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive reads");
    // Held for the measurement's run, which runs alone (see the module's
    // account).
    let mut environment = Environment::hold();
    environment.set("MERCS_RESOLUTION", format!("{}x{}", SIZE.0, SIZE.1));
    environment.set("MERCS_SELFTEST_PROFILE", "1");
    environment.set(crate::hardware::gpu_timer::LEVEL_ENV, "frame");
    let arguments: Vec<String> = ["sig2scn1", "--mech", "catapult"]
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
    let crate::MissionBuild {
        mut client,
        closure,
        ..
    } = built;
    client.boot_watch.skip = true;
    client.eight_bit = false;
    let every = pair(
        &bytes,
        &closure,
        &client.world,
        &SheetDraw::every(),
        &package_dirs(&roots()),
    );
    let structures = Matched {
        substitutes: every
            .substitutes
            .iter()
            .filter(|s| !s.package.sheet)
            .cloned()
            .collect(),
        report: Vec::new(),
    };
    let cameras: Vec<Camera> = subjects(&client, &every)
        .iter()
        .map(|s| s.cameras[0])
        .collect();
    assert!(!cameras.is_empty(), "no package matched");
    let floor = client.ground.face(0.0, 0.0, crate::GROUND_ALBEDO);
    let fan = crate::resident_world::fan();
    let configs: [(&str, Option<Arc<Matched>>); 3] = [
        ("the archive's world", None),
        ("the remade structures", Some(Arc::new(structures))),
        ("every package", Some(Arc::new(every))),
    ];
    let mut held = Vec::new();
    for (name, assets) in &configs {
        let _watch = watchdog("an upload");
        let mut device =
            crate::hardware::Hardware::headless(SIZE.0, SIZE.1).expect("a hardware device");
        device.upload_images(&client.world.images);
        if let Some(remade) = &client.remade {
            remade
                .upload(&mut device)
                .expect("the device holds the remade Mechs");
        }
        let mut world = ResidentWorld::of(&client.world, &client.reach, floor.as_ref());
        if let Some(assets) = assets {
            world = world.with_assets(&client.world, assets.clone());
        }
        assert!(
            world.upload(&client.world, floor.as_ref(), fan, &mut device),
            "{name} uploads"
        );
        held.push((device, Some(world)));
    }
    let mut layer = Framebuffer::new(SIZE.0, SIZE.1);
    let mut times: Vec<(Vec<f64>, Vec<f64>)> = vec![Default::default(); configs.len()];
    for round in 0..13 {
        let _watch = watchdog("a round");
        for (k, (device, world)) in held.iter_mut().enumerate() {
            client.resident_world = world.take();
            for f in 0..if round == 0 { 10 } else { 20 } {
                let camera = cameras[f % cameras.len()];
                environment.set("MERCS_INSPECT", camera.lever());
                let began = std::time::Instant::now();
                let stats =
                    crate::compose_hardware(device, &client, ViewMode::Chase, None, &mut layer);
                assert!(matches!(stats, Ok(Some(_))), "the frame composes");
                let composed = began.elapsed().as_secs_f64() * 1e3;
                device.wait().expect("the device finishes");
                let idle = began.elapsed().as_secs_f64() * 1e3;
                device.gpu_timer_frame();
                if round > 0 {
                    times[k].0.push(composed);
                    times[k].1.push(idle);
                }
            }
            *world = client.resident_world.take();
        }
    }
    let median = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let mut medians = Vec::new();
    for ((name, _), (composed, idle)) in configs.iter().zip(&mut times) {
        let (c, i) = (median(composed), median(idle));
        println!(
            "world assets cost: {name}, {}x{}, {} cameras, median of 240 frames: {c:.2} ms composed, {i:.2} ms to idle",
            SIZE.0,
            SIZE.1,
            cameras.len()
        );
        medians.push(i);
    }
    println!(
        "world assets cost: to idle, the remade structures {:+.2} ms, every package {:+.2} ms, against the archive's world",
        medians[1] - medians[0],
        medians[2] - medians[0]
    );
    for ((name, _), (device, _)) in configs.iter().zip(&held) {
        for line in device.gpu_timer_report() {
            println!("world assets cost: {name}: {line}");
        }
    }
}
