//! **The tracked view's regression cases** (N07): small motion at a large
//! world coordinate, an origin boundary, and the two eyes' consistency with
//! the runtime's, on `vr_head::compose` and the draw's eye arithmetic
//! (`views::View`, `terrain_tiles`). No GPU and no archive.

use super::*;
use crate::views;
use crate::vr_head::{self, HeadFrames};
use mercs_render::camera::direction;
use mercs_xr::session::frame_loop::{HeadPose, StandIn};

/// A head at `x` metres along the reference's right, turned `yaw`
/// degrees left and rolled `roll` right.
fn head_at(x: f32, yaw: f32, roll: f32) -> [EyeView; EYES] {
    StandIn::eyes_at(
        HeadPose {
            yaw_degrees: yaw,
            pitch_degrees: 0.0,
            roll_degrees: roll,
            position: [x, 0.0, 0.0],
        },
        1.0,
    )
}

fn rest_reference() -> Pose {
    let rest = head_at(0.0, 0.0, 0.0);
    vr_head::reference_of(&Pose::between(&rest[0], &rest[1]))
}

/// The spacing of `f32` values about `v`.
fn ulp(v: f32) -> f32 {
    f32::from_bits(v.abs().to_bits() + 1) - v.abs()
}

/// **Small motion survives the path at a large world coordinate**
/// (N07's first regression case): a head creeping 0.05 mm a frame along
/// its right for 400 frames, composed about a frame's eye 164,677 units
/// from the origin (`tra1scn1`'s, where `never-subtract-world-points`
/// found the old quantised direction). Every frame moves the eyes'
/// offsets by its 0.005 units, and the `f64` eye by exactly as much:
/// the offsets are carried, never derived from two world points. The
/// `f32` absolute eye is held to the anchor's spacing (0.0156 units,
/// 0.16 mm), the bound the draw's absolute paths inherit, and a
/// millimetre still moves it. **The control**: that `f32` absolute eye
/// itself, which holds still on many of the creep's frames.
#[test]
fn small_motion_survives_the_path_at_a_large_coordinate() {
    let anchor = Vec3::new(164_677.3, 812.25, -98_123.7);
    let forward = direction(37.0, -2.0);
    let frames = HeadFrames::plain(forward);
    let reference = rest_reference();
    let rects = views::side_by_side(8, 8);
    let mut last: Option<[View; EYES]> = None;
    let mut frozen32 = 0;
    let spacing = ulp(anchor.x).max(ulp(anchor.z));
    assert!((spacing - 0.015_625).abs() < 1e-9, "{spacing}");
    for frame in 0..=400_u16 {
        let x = f32::from(frame) * 5.0e-5;
        let (views, _) = vr_head::compose(&frames, &reference, &head_at(x, 0.0, 0.0), None, rects);
        for view in &views {
            // The f32 eye is the exact sum rounded once.
            let eye = view.eye_of(anchor);
            let exact = view.eye_f64(anchor);
            for (got, want) in [eye.x, eye.y, eye.z].iter().zip(exact) {
                assert!(
                    (f64::from(*got) - want).abs() <= f64::from(spacing) / 2.0,
                    "{got} against {want}"
                );
            }
        }
        if let Some(before) = last {
            for (now, then) in views.iter().zip(&before) {
                let moved = now.offset.minus(then.offset).length();
                assert!((moved - 0.005).abs() < 2e-5, "frame {frame}: {moved}");
                let exact = now.eye_f64(anchor);
                let was = then.eye_f64(anchor);
                let moved64 = ((exact[0] - was[0]).powi(2)
                    + (exact[1] - was[1]).powi(2)
                    + (exact[2] - was[2]).powi(2))
                .sqrt();
                assert!((moved64 - f64::from(moved)).abs() < 1e-9);
                if now.eye_of(anchor) == then.eye_of(anchor) {
                    frozen32 += 1;
                }
            }
        }
        last = Some(views);
    }
    // 0.005 units a frame against a 0.0156 spacing: many absolute f32
    // eyes hold still between two frames (and an offset derived from
    // them would too), which is why the eyes are drawn from the offset.
    println!("vr_trace: the f32 absolute eye held still in {frozen32} of 800 eye-frames");
    assert!(frozen32 > 100, "{frozen32}");
    // A millimetre moves every stage, the f32 eye included.
    let (a, _) = vr_head::compose(&frames, &reference, &head_at(0.0, 0.0, 0.0), None, rects);
    let (b, _) = vr_head::compose(&frames, &reference, &head_at(0.001, 0.0, 0.0), None, rects);
    let moved = b[0].eye_of(anchor).minus(a[0].eye_of(anchor)).length();
    assert!((moved - 0.1).abs() <= 2.0 * spacing, "{moved}");
    // The draw's paths about the eye take the offset itself: a world
    // run's rows are moved by it to the bit.
    let rows = [
        [1.0, 0.0, 0.0, 5.0],
        [0.0, 1.0, 0.0, 6.0],
        [0.0, 0.0, 1.0, 7.0],
    ];
    let about = b[0].about_view(rows);
    assert_eq!(about[0][3], 5.0 - b[0].offset.x);
    assert_eq!(about[2][3], 7.0 - b[0].offset.z);
}

/// **No jump at an origin boundary** (N07's second case): the relief
/// ground rebases about the eye's whole unit (`terrain_tiles::anchor`),
/// so its anchor changes as the eye crosses a unit; a tile vertex's
/// place against the eye, as the ground's draw takes it, stays the exact
/// world difference on both sides, and moves by the eye's own motion
/// across it. And the `f32` absolute eye stays within half its spacing
/// of the exact one either side of `2^17`, where that spacing doubles.
#[test]
fn no_jump_at_an_origin_boundary() {
    use crate::terrain_tiles::{TileId, anchor, eye_from};
    let tile = TileId::holding(0, 131_000.0, -98_000.0);
    let (vx, vz) = tile.vertex(3, 5);
    let mut last: Option<[f64; 3]> = None;
    for x in [-0.003, -0.001, 0.001, 0.003_f64] {
        let eye = [131_007.0 + x, 812.25, -98_011.0 - x];
        let base = anchor(eye);
        let origin = tile.origin_from(base);
        let from = eye_from(base, eye);
        let step = tile.step() as f64;
        // Vertex (3, 5) less the eye, as the device composes it.
        let drawn = [
            f64::from(origin[0]) + 3.0 * step - f64::from(from[0]),
            f64::from(origin[1]) - f64::from(from[1]),
            f64::from(origin[2]) + 5.0 * step - f64::from(from[2]),
        ];
        let exact = [vx - eye[0], -eye[1], vz - eye[2]];
        for (d, e) in drawn.iter().zip(exact) {
            assert!((d - e).abs() < 1e-4, "{x}: {drawn:?} against {exact:?}");
        }
        if let Some(before) = last {
            let moved = (drawn[0] - before[0]).abs();
            assert!((moved - 0.002).abs() < 1e-4, "{x}: {moved}");
        }
        last = Some(drawn);
    }
    // Either side of 2^17 the absolute eye rounds within its spacing.
    let forward = direction(0.0, 0.0);
    let reference = rest_reference();
    for at in [131_071.99_f32, 131_072.01] {
        let anchor = Vec3::new(at, 812.25, at);
        let (views, _) = vr_head::compose(
            &HeadFrames::plain(forward),
            &reference,
            &head_at(0.0123, 0.0, 0.0),
            None,
            views::side_by_side(8, 8),
        );
        for view in &views {
            let eye = view.eye_of(anchor);
            let exact = view.eye_f64(anchor);
            // Within half the spacing where the eye itself lands.
            assert!((f64::from(eye.x) - exact[0]).abs() <= f64::from(ulp(eye.x)) / 2.0);
            assert!((f64::from(eye.z) - exact[2]).abs() <= f64::from(ulp(eye.z)) / 2.0);
        }
    }
}

/// **The two eyes stay consistent with the runtime's** (N07's third
/// case): for a head turned, rolled and leant, the composed eyes stand
/// as far apart as the located ones (in world units), the line between
/// them is the located one turned into the world, each eye's turn is
/// its own, and one eye's axes seen from the other's are the runtime's
/// own relation between them: the picture the compositor reprojects is
/// the pose it was handed, both eyes alike.
#[test]
fn the_two_eyes_stay_consistent_with_the_runtimes() {
    let forward = direction(-63.0, 4.0);
    let frames = HeadFrames::plain(forward);
    let reference = rest_reference();
    let world = View::desktop((1, 1), forward, 1.0);
    for (x, yaw, roll) in [(0.0, 0.0, 0.0), (0.04, 30.0, 0.0), (-0.07, -85.0, 15.0)] {
        let mut eyes = head_at(x, yaw, roll);
        // A runtime's eyes need not share an orientation: cant the
        // right one by a degree, as a headset's displays may be.
        eyes[1].orientation = mercs_xr::session::frame_loop::product(
            eyes[1].orientation,
            mercs_xr::session::frame_loop::quaternion_yaw_pitch(-1_f32.to_radians(), 0.0),
        );
        let (views, lean) =
            vr_head::compose(&frames, &reference, &eyes, None, views::side_by_side(8, 8));
        let raw_apart: [f32; 3] =
            std::array::from_fn(|i| eyes[1].position[i] - eyes[0].position[i]);
        let apart = views[1].offset.minus(views[0].offset);
        let raw_length = raw_apart.iter().map(|c| c * c).sum::<f32>().sqrt();
        assert!(
            (apart.length() - raw_length * views::UNITS_PER_METRE).abs() < 1e-4,
            "{x} {yaw} {roll}"
        );
        // The located line between the eyes, against the reference.
        let inverse = [
            -reference.orientation[0],
            -reference.orientation[1],
            -reference.orientation[2],
            reference.orientation[3],
        ];
        let local = mercs_xr::session::frame_loop::rotate(inverse, raw_apart)
            .map(|c| c * views::UNITS_PER_METRE);
        // In the world's axes: right, up, and back along the frame.
        let r = world.rotation().0;
        let expected = Vec3::new(
            r[0] * local[0] + r[4] * local[1] + r[8] * local[2],
            r[1] * local[0] + r[5] * local[1] + r[9] * local[2],
            r[2] * local[0] + r[6] * local[1] + r[10] * local[2],
        );
        assert!(
            apart.minus(expected).length() < 1e-4,
            "{apart:?} against {expected:?}"
        );
        // Each eye's turn is its own located orientation's.
        for (stage, eye) in lean.eyes.iter().zip(&eyes) {
            let back = mercs_xr::session::frame_loop::product(reference.orientation, stage.turn);
            let same = (0..4)
                .map(|i| back[i] * eye.orientation[i])
                .sum::<f32>()
                .abs();
            assert!((same - 1.0).abs() < 1e-5);
        }
        // The right eye's forward seen in the left eye's axes is the
        // runtime's relation between them.
        let seen = |view: &View, v: Vec3| {
            let r = view.rotation().0;
            [
                r[0] * v.x + r[1] * v.y + r[2] * v.z,
                r[4] * v.x + r[5] * v.y + r[6] * v.z,
                r[8] * v.x + r[9] * v.y + r[10] * v.z,
            ]
        };
        let composed = seen(&views[0], views[1].forward);
        let relation = mercs_xr::session::frame_loop::rotate(
            [
                -eyes[0].orientation[0],
                -eyes[0].orientation[1],
                -eyes[0].orientation[2],
                eyes[0].orientation[3],
            ],
            mercs_xr::session::frame_loop::rotate(eyes[1].orientation, [0.0, 0.0, -1.0]),
        );
        for (c, r) in composed.iter().zip(relation) {
            assert!((c - r).abs() < 1e-5, "{composed:?} against {relation:?}");
        }
    }
}

/// **A GPU test that hangs is aborted** after two minutes rather than left
/// holding the GPU (`hardware::world`'s tests).
struct Watchdog(std::sync::mpsc::Sender<()>);

fn watchdog(test: &'static str) -> Watchdog {
    const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
    let (done, wait) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
            eprintln!("{test}: no result in {LIMIT:?}; aborting to release the GPU");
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

/// The eye's side in the motion test: small, so forty frames are quick.
const MOTION_EYE: u32 = 512;

/// **`sig2scn1` from the remade Catapult's cockpit**, powered and past the
/// start-up, a second in, under `ruleset` (as `vr_frames`' eye tests fly).
fn motion_flight(
    bytes: &[u8],
    path: &str,
    ruleset: mercs_campaign::ruleset::Ruleset,
) -> crate::Client {
    use mercs_app::input::ActionState;
    use mercs_app::runner::Simulation;
    let arguments: Vec<String> = ["sig2scn1", "--mech", "catapult"]
        .map(String::from)
        .to_vec();
    let mut ruleset = ruleset;
    ruleset.presentation.mech_models = mercs_campaign::ruleset::MechModels::Remade;
    crate::campaign::pin_ruleset(Some(ruleset));
    let built = crate::build_mission(
        bytes,
        path,
        &arguments,
        Some("catapult".to_owned()),
        None,
        crate::audio::SoundHost::null(bytes),
    );
    crate::campaign::pin_ruleset(None);
    let mut client = built.expect("the mission builds").client;
    client.boot_watch.skip = true;
    client.runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
    for _ in 0..181 {
        client.step(&ActionState::default());
        client.leave_cockpit_due();
    }
    client.eight_bit = false;
    client
}

/// The two eyes side by side drawn for `views`, read back.
fn motion_frame(
    client: &crate::Client,
    device: &mut crate::hardware::Hardware,
    views: &[View; EYES],
) -> mercs_render::raster::Framebuffer {
    use mercs_render::camera::ViewMode;
    assert_eq!(device.begin_frame(client.background), Ok(true));
    let size = device.size();
    let mut laps = crate::Laps::new(None);
    crate::compose_world_views(device, size, client, ViewMode::Cockpit, views, &mut laps);
    device.read_back().expect("the frame reads back")
}

/// The head's three motions in [`a_creeping_head_moves_the_picture_on_every_frame`].
const MOTIONS: [&str; 3] = ["still", "creep", "snapped"];

/// **A creeping head moves the picture on every frame** (N07, the drawn
/// half of the small-motion case): `sig2scn1` from the remade Catapult's
/// cockpit, both eyes side by side through the world's passes as a VR frame
/// draws them, the head creeping 0.2 mm and 0.004 degrees a frame for 40
/// frames, under both presets and both world renderers. Every frame must
/// differ from the one before in RGB. **The controls**: the head held still
/// draws the same picture every frame, to the pixel; and the same creep with
/// the eyes snapped to whole world units (centimetres) and the turn held,
/// the owner's "integer" impression made literal, leaves most frames
/// unchanged, which this test would therefore see.
/// `MERCS_VR_MOTION_OUT=<folder>` writes each frame's left eye.
#[test]
#[ignore = "needs original MW2.PRJ and the GPU"]
fn a_creeping_head_moves_the_picture_on_every_frame() {
    use mercs_campaign::ruleset::Ruleset;
    use mercs_render::camera::ViewMode;
    const FRAMES: u16 = 40;
    // The dash's radar map is drawn on a thread: not waited for, it arrives
    // under a still head and is a picture of its own.
    let _maps = crate::radar_map::wait_on_this_thread();
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive reads");
    let out = std::env::var("MERCS_VR_MOTION_OUT").ok();
    for (preset, ruleset) in [
        ("enhanced", Ruleset::ENHANCED),
        ("classic", Ruleset::CLASSIC),
    ] {
        let _watchdog = watchdog("a_creeping_head_moves_the_picture_on_every_frame");
        let mut client = motion_flight(&bytes, &path, ruleset);
        let Ok(mut device) = crate::hardware::Hardware::headless(2 * MOTION_EYE, MOTION_EYE) else {
            eprintln!("no hardware device; skipped");
            return;
        };
        device.upload_images(&client.world.images);
        client
            .remade
            .as_ref()
            .expect("the Catapult is drawn remade")
            .upload(&mut device)
            .expect("the device holds the remade Mechs");
        let floor = client.ground.face(0.0, 0.0, crate::GROUND_ALBEDO);
        let world =
            crate::resident_world::ResidentWorld::of(&client.world, &client.reach, floor.as_ref());
        assert!(world.upload(
            &client.world,
            floor.as_ref(),
            crate::resident_world::fan(),
            &mut device
        ));
        let mut held = Some(world);
        let settings = vr_head::Settings::read(None, None, None, None, None);
        let frames = client.head_frames(ViewMode::Cockpit, &settings);
        let reference = rest_reference();
        let rects = views::side_by_side(MOTION_EYE, MOTION_EYE);
        let anchor = client.placement(ViewMode::Cockpit).eye;
        for renderer in ["cpu", "gpu"] {
            client.resident_world = if renderer == "gpu" { held.take() } else { None };
            // Of each motion, the frames that drew the last one's picture.
            let mut unchanged = [0_u16; 3];
            for (kind, unchanged) in unchanged.iter_mut().enumerate() {
                let mut last: Option<mercs_render::raster::Framebuffer> = None;
                for frame in 0..FRAMES {
                    let k = if kind == 0 { 0.0 } else { f32::from(frame) };
                    let mut eyes = head_at(0.002 + k * 2.0e-4, 0.5 + k * 0.004, 0.0);
                    if kind == 2 {
                        // Each eye's place snapped to whole world units, and
                        // its turn held at the head's first.
                        let first = head_at(0.0, 0.5, 0.0);
                        for (eye, first) in eyes.iter_mut().zip(first) {
                            eye.position = eye.position.map(|c| (c * 100.0).round() / 100.0);
                            eye.orientation = first.orientation;
                        }
                    }
                    let (views, _) = vr_head::compose(&frames, &reference, &eyes, None, rects);
                    let drawn = motion_frame(&client, &mut device, &views);
                    if let Some(before) = &last {
                        let differ = drawn
                            .colour
                            .iter()
                            .zip(&before.colour)
                            .filter(|(a, b)| a[..3] != b[..3])
                            .count();
                        if differ == 0 {
                            *unchanged += 1;
                        }
                    }
                    if let Some(folder) = &out {
                        let dir = std::path::Path::new(folder)
                            .join(format!("{preset}-{renderer}-{}", MOTIONS[kind]));
                        let _ = std::fs::create_dir_all(&dir);
                        let w = MOTION_EYE as usize;
                        let left: Vec<[u8; 4]> = (0..w)
                            .flat_map(|y| drawn.colour[y * 2 * w..y * 2 * w + w].iter().copied())
                            .collect();
                        let png = mercs_render::png::encode_rgba(MOTION_EYE, MOTION_EYE, &left);
                        std::fs::write(dir.join(format!("frame-{frame:02}.png")), png)
                            .expect("the frame writes");
                    }
                    last = Some(drawn);
                }
            }
            let [still, creep, snapped] = unchanged;
            println!(
                "vr_motion: {preset}, {renderer} world, the frame's eye at ({:.1}, {:.1}, {:.1}): of {} frame changes, \
                 held still {still} unchanged; creeping {creep} unchanged; snapped to whole units {snapped} unchanged",
                anchor.x,
                anchor.y,
                anchor.z,
                FRAMES - 1
            );
            assert_eq!(
                still,
                FRAMES - 1,
                "{preset}, {renderer}: a still head draws one picture"
            );
            assert_eq!(
                creep, 0,
                "{preset}, {renderer}: every creeping frame moves the picture"
            );
            assert!(
                snapped > FRAMES / 2,
                "{preset}, {renderer}: the control must see whole-unit steps"
            );
            if renderer == "gpu" {
                held = client.resident_world.take();
            }
        }
    }
}
