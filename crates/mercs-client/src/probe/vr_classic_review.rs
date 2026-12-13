//! **Classic's HUD in a headset, both eyes, at three ranges, five looks and
//! both locks** (wave 5, B9; the owner's Q4 of stage 4;
//! [`crate::vr_hud_place::classic`]).
//!
//! `--probe vr-classic-review <scene>` locks the nearest live actor on the
//! chassis `MERCS_VR_CLASSIC_REVIEW` names (`CHASSIS[:m,m,...]`, 100, 400
//! and 1,000 m by default), and at each range stands the player on the
//! ground that far from it on `MERCS_VR_CLASSIC_REVIEW_BEARING` (0 by
//! default), faces it and tilts the torso onto its middle, as
//! `--probe vr-box-review` does. Then, for each lock of
//! `MERCS_VR_CLASSIC_REVIEW_LOCKS` (`cockpit,horizon`) and each look of
//! `MERCS_VR_CLASSIC_REVIEW_LOOKS` (yaw right and pitch up, degrees,
//! `0,0;30,0;-30,0;0,20;0,-20`), it draws one headset frame through the
//! headset's path (`compose_hardware_views` with both eyes, so `vr_hud`
//! draws the plane and each eye's marks as in a flight): the two eyes side
//! by side, `MERCS_VR_CLASSIC_REVIEW_SIDE` pixels square each (1182 by
//! default; 2364 is the owner's), 100 degrees across (the stand-in's lens),
//! 64 mm apart about the head, `RR-LOCK-LOOK.png`.
//!
//! **The instrument** is `marks.json` beside the pictures: per frame and per
//! eye, where the eye projects the target (the box's centre and half-size,
//! the original's, through that eye's lens), the aim, and the plane's
//! middle, in that eye's pixels; the target against the plane as a screen
//! (on it, or its edge marker); and the plane's disparity against the
//! target's, the reason the box is drawn per eye.
//!
//! **Not one of the probes `all` runs**: it writes pictures, and it moves
//! the player.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::ViewMode;
use mercs_render::hud::TargetScreen;
use mercs_render::math::Vec3;
use mercs_render::overlay::Rect;
use mercs_render::raster::Framebuffer;
use mercs_sim::sensors::ContactFlags;

use super::target_review::{hold, write};
use super::vr_box_review::{asked, chassis_here, find};
use crate::hardware::{Hardware, TextureFilter};
use crate::views::{Lens, Tangents, View};
use crate::vr_hud_place::classic::{self, Lock};
use crate::{Client, compose_hardware_views};

/// The default looks: ahead, turned 30 right and left, pitched 20 up and
/// down (yaw right, pitch up, degrees).
const DEFAULT_LOOKS: &str = "0,0;30,0;-30,0;0,20;0,-20";

/// The eyes' side, pixels, by default.
const DEFAULT_SIDE: u32 = 1182;

/// Half the eyes' distance apart, world units (the stand-in's 64 mm).
const HALF_IPD: f32 = 3.2;

/// What the review found.
#[derive(Debug, Default)]
pub struct Outcome {
    pub found: bool,
    pub frames: usize,
    pub written: usize,
    /// Frames in which at least one eye sees the target.
    pub seen: usize,
}

fn looks(word: Option<&str>) -> Vec<(f32, f32)> {
    word.unwrap_or(DEFAULT_LOOKS)
        .split(';')
        .filter_map(|pair| {
            let mut v = pair.split(',').map(|n| n.trim().parse::<f32>().ok());
            Some((v.next()??, v.next()??))
        })
        .collect()
}

fn locks(word: Option<&str>) -> Vec<Lock> {
    word.unwrap_or("cockpit,horizon")
        .split(',')
        .filter_map(|w| match w.trim().to_ascii_lowercase().as_str() {
            "cockpit" => Some(Lock::Cockpit),
            "horizon" => Some(Lock::Horizon),
            _ => None,
        })
        .collect()
}

/// **Both eyes looking `yaw` right and `pitch` up of `forward`** (level,
/// the world's up `up`), each in its half of a frame `side` pixels tall.
fn eyes(forward: Vec3, up: Vec3, yaw: f32, pitch: f32, side: u32) -> [View; 2] {
    let f = forward.normalised();
    let right = f.cross(up).normalised();
    let (sy, cy) = yaw.to_radians().sin_cos();
    let level = Vec3::new(
        f.x * cy + right.x * sy,
        f.y * cy + right.y * sy,
        f.z * cy + right.z * sy,
    )
    .normalised();
    let side_axis = level.cross(up).normalised();
    let raised = side_axis.cross(level).normalised();
    let (sp, cp) = pitch.to_radians().sin_cos();
    let look = Vec3::new(
        level.x * cp + raised.x * sp,
        level.y * cp + raised.y * sp,
        level.z * cp + raised.z * sp,
    );
    let head_up = Vec3::new(
        raised.x * cp - level.x * sp,
        raised.y * cp - level.y * sp,
        raised.z * cp - level.z * sp,
    );
    let eye_right = look.cross(head_up).normalised();
    let t = mercs_xr::session::frame_loop::STAND_IN_HALF_FOV_DEGREES
        .to_radians()
        .tan();
    #[allow(clippy::cast_possible_wrap)]
    let side = side as i32;
    [-HALF_IPD, HALF_IPD].map(|x| View {
        rect: Rect::new(if x < 0.0 { 0 } else { side }, 0, side, side),
        lens: Lens::OffAxis(Tangents {
            left: -t,
            right: t,
            down: -t,
            up: t,
        }),
        forward: look,
        up: head_up,
        offset: Vec3::new(eye_right.x * x, eye_right.y * x, eye_right.z * x),
        cockpit: None,
    })
}

/// **Run the review.** `Err` says why nothing could be drawn.
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let folder = std::env::var("MERCS_RENDER_OUT")
        .map(std::path::PathBuf::from)
        .map_err(|_| "MERCS_RENDER_OUT names no folder".to_owned())?;
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let (chassis, ranges) = asked(&std::env::var("MERCS_VR_CLASSIC_REVIEW").unwrap_or_default())
        .ok_or_else(|| {
            format!(
                "MERCS_VR_CLASSIC_REVIEW names no chassis (CHASSIS[:m,m,...]); live here: {}",
                chassis_here(client).join(", ")
            )
        })?;
    let looks = looks(
        std::env::var("MERCS_VR_CLASSIC_REVIEW_LOOKS")
            .ok()
            .as_deref(),
    );
    let locks = locks(
        std::env::var("MERCS_VR_CLASSIC_REVIEW_LOCKS")
            .ok()
            .as_deref(),
    );
    if looks.is_empty() || locks.is_empty() {
        return Err("MERCS_VR_CLASSIC_REVIEW_LOOKS or _LOCKS names nothing".to_owned());
    }
    let bearing: f32 = std::env::var("MERCS_VR_CLASSIC_REVIEW_BEARING")
        .ok()
        .and_then(|b| b.trim().parse().ok())
        .unwrap_or(0.0);
    let side: u32 = std::env::var("MERCS_VR_CLASSIC_REVIEW_SIDE")
        .ok()
        .and_then(|b| b.trim().parse().ok())
        .unwrap_or(DEFAULT_SIDE)
        .clamp(256, 2364);
    let mut out = Outcome::default();
    let Some((index, handle)) = find(client, &chassis) else {
        return Err(format!(
            "{chassis}: no live actor; live here: {}",
            chassis_here(client).join(", ")
        ));
    };
    out.found = true;
    let model = client
        .actor_chassis
        .get(index)
        .and_then(|name| client.models.get(name))
        .ok_or_else(|| format!("{chassis}: no model"))?;
    let span = (model.min_y, model.max_y);
    let mut headset = Hardware::headless_filtered(2 * side, side, TextureFilter::from_env())?;
    let mut held = hold(client, &mut headset);
    let mut layer = Framebuffer::new(2 * side, side);
    let idle = ActionState::default();
    let placed = crate::vr_hud_place::resolved();
    let degrees = placed.placement.size();
    let mut records = Vec::new();
    for (n, &metres) in ranges.iter().enumerate() {
        let target = client.live_placement(index).0;
        let distance = metres * 100.0;
        let b = bearing.to_radians();
        let (x, z) = (target.x - b.sin() * distance, target.z - b.cos() * distance);
        let place = |client: &mut Client| {
            let y = client.runtime.support.height_below(x, z, 1.0e6);
            let at = mercs_sim::movement::Vector3 { x, y, z };
            let runtime = &mut client.runtime;
            runtime.pilots[0].mech.position = at;
            runtime.pilots[0].mech.integrated_position = at;
            runtime.pilots[0].previous_position = at;
            runtime.pilots[0].mech.motion_x.velocity = 0.0;
            runtime.pilots[0].mech.motion_y.velocity = 0.0;
            runtime.pilots[0].mech.motion_z.velocity = 0.0;
            runtime.pilots[0].mech.heading_degrees = bearing;
            runtime.pilots[0].lock = Some(handle);
            if let Some(flags) = runtime.world.flags(handle) {
                runtime
                    .world
                    .set_flags(handle, flags.union(ContactFlags::IDENTIFIED));
            }
            let group = runtime.pilots[0].group;
            runtime.world.mark_discovered(handle, group);
        };
        let middle = (span.0 + span.1) / 2.0;
        let tilt = |client: &mut Client| {
            let eye = client.placement(ViewMode::Cockpit).eye;
            let level = (target.x - eye.x).hypot(target.z - eye.z).max(1.0);
            let pitch = (target.y + middle - eye.y).atan2(level).to_degrees();
            client.runtime.pilots[0].mech.torso_tilt_ramp.current =
                pitch / mercs_sim::movement::TORSO_TILT_PRESENTATION_SCALE;
            client.runtime.pilots[0].mech.torso_pan_ramp.current = 0.0;
        };
        place(client);
        for _ in 0..3 {
            tilt(client);
            client.step(&idle);
            client.leave_cockpit_due();
            place(client);
        }
        tilt(client);
        // **The lock-on flourish settled**: it closes over a second of
        // frames, and a review's frames take no time, so it would stand
        // open over every picture; held closed on the locked target.
        client.lock_on_target.set(Some(handle));
        client.lock_on.set(mercs_render::hud::LockOn::default());
        let at = client.live_placement(index).0;
        let anchor = client.placement(ViewMode::Cockpit).eye;
        let range = ((at.x - anchor.x).powi(2) + (at.z - anchor.z).powi(2)).sqrt() / 100.0;
        let settings = crate::vr_head::Settings::from_env();
        let frame = client.head_frames(ViewMode::Cockpit, &settings).world;
        for &lock in &locks {
            classic::set_override(Some(lock));
            for &(yaw, pitch) in &looks {
                let pair = eyes(frame.forward, frame.up, yaw, pitch, side);
                client.resident_world = held.take();
                let drawn = compose_hardware_views(
                    &mut headset,
                    client,
                    ViewMode::Cockpit,
                    None,
                    &mut layer,
                    Some(&pair),
                )
                .and_then(|d| d.ok_or_else(|| "the device skipped the frame".to_owned()))
                .and_then(|_| headset.read_back());
                held = client.resident_world.take();
                let name = format!(
                    "{n:02}-{metres:04.0}m-{}-{}{:+03.0}-{}{:+03.0}.png",
                    lock.word(),
                    "yaw",
                    yaw,
                    "pitch",
                    pitch
                );
                out.frames += 1;
                match &drawn {
                    Ok(picture) => {
                        out.written += usize::from(write(&folder.join(&name), picture, None));
                    }
                    Err(e) => println!("vr classic review: {name} not drawn: {e}"),
                }
                // Where each eye puts the target, the aim and the plane.
                let frames = crate::vr_hud_place::layout::Frames {
                    head: crate::vr_hud_place::head_frame(&pair).unwrap_or(frame),
                    cockpit: frame,
                };
                let on = classic::plane_frame(lock, &frames);
                let plane = classic::plane(on, placed.placement.distance(), degrees);
                let plane_middle = Vec3::new(
                    plane.origin.x
                        + plane.right.x * classic::CANVAS.0 as f32 * 0.5
                        + plane.down.x * classic::CANVAS.1 as f32 * 0.5,
                    plane.origin.y
                        + plane.right.y * classic::CANVAS.0 as f32 * 0.5
                        + plane.down.y * classic::CANVAS.1 as f32 * 0.5,
                    plane.origin.z
                        + plane.right.z * classic::CANVAS.0 as f32 * 0.5
                        + plane.down.z * classic::CANVAS.1 as f32 * 0.5,
                );
                let screen = classic::screen_view(on, degrees);
                let screen_mvp = screen
                    .lens
                    .projection(5.0, 1_000_000.0)
                    .multiply(screen.view_matrix(anchor));
                let on_plane =
                    client.target_screen(screen_mvp, classic::CANVAS.0, classic::CANVAS.1);
                let mut eye_records = Vec::new();
                let mut seen = 0;
                for eye in &pair {
                    let mvp = eye
                        .lens
                        .projection(5.0, 1_000_000.0)
                        .multiply(eye.view_matrix(anchor));
                    let size = eye.size();
                    let target_px = client.target_screen(mvp, size.0, size.1);
                    let mid = crate::vr_hud::project(eye, plane_middle);
                    let shown = match target_px {
                        Some(TargetScreen::OnScreen { x, y, half }) => {
                            seen += 1;
                            format!("[{},{},{half}]", x + eye.rect.x, y + eye.rect.y)
                        }
                        _ => "null".to_owned(),
                    };
                    eye_records.push(format!(
                        "{{\"rect\":[{},{},{},{}],\"box\":{shown},\"plane_middle\":{}}}",
                        eye.rect.x,
                        eye.rect.y,
                        eye.rect.width,
                        eye.rect.height,
                        mid.map_or("null".to_owned(), |p| format!("[{:.1},{:.1}]", p[0], p[1]))
                    ));
                }
                if seen > 0 {
                    out.seen += 1;
                }
                records.push(format!(
                    "{{\"file\":\"{name}\",\"metres\":{metres:.0},\"range\":{range:.1},\"lock\":\"{}\",\"yaw\":{yaw},\"pitch\":{pitch},\"on_plane\":{},\"eyes\":[{}]}}",
                    lock.word(),
                    match on_plane {
                        Some(TargetScreen::OnScreen { x, y, half }) => format!("{{\"on\":[{x},{y},{half}]}}"),
                        Some(TargetScreen::OffScreen { x, y }) => format!("{{\"edge\":[{x},{y}]}}"),
                        None => "null".to_owned(),
                    },
                    eye_records.join(",")
                ));
            }
        }
        classic::set_override(None);
        println!(
            "vr classic review: {chassis} at {range:.0} m (asked {metres:.0}): {} frames so far",
            out.frames
        );
    }
    client.resident_world = held;
    std::fs::write(
        folder.join("marks.json"),
        format!(
            "{{\"chassis\":\"{chassis}\",\"bearing\":{bearing},\"side\":{side},\"degrees\":{degrees},\"distance_m\":{:.2},\"frames\":[\n{}\n]}}\n",
            f32::from(placed.placement.distance_cm) / 100.0,
            records.join(",\n")
        ),
    )
    .map_err(|e| format!("marks.json: {e}"))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_looks_and_locks_read() {
        assert_eq!(looks(None).len(), 5);
        assert_eq!(looks(Some("10,-5; x ;0,0")), vec![(10.0, -5.0), (0.0, 0.0)]);
        assert_eq!(locks(None), vec![Lock::Cockpit, Lock::Horizon]);
        assert_eq!(locks(Some("horizon, visor")), vec![Lock::Horizon]);
    }

    /// The eyes look where they are asked, 64 mm apart, level when the
    /// pitch is level.
    #[test]
    fn the_eyes_turn_as_asked() {
        let forward = Vec3::new(0.0, 0.0, -1.0);
        let up = Vec3::new(0.0, 1.0, 0.0);
        let [l, r] = eyes(forward, up, 30.0, 0.0, 512);
        let yaw = l.forward.x.atan2(-l.forward.z).to_degrees();
        assert!((yaw - 30.0).abs() < 0.01, "{yaw}");
        assert!((r.offset.minus(l.offset).length() - 6.4).abs() < 1e-4);
        let [l, _] = eyes(forward, up, 0.0, 20.0, 512);
        let pitch = l.forward.y.asin().to_degrees();
        assert!((pitch - 20.0).abs() < 0.01, "{pitch}");
        assert_eq!(r.rect.x, 512);
    }
}
