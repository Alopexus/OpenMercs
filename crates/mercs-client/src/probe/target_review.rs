//! **The target's box on a hovering helicopter, as pictures** (wave 4, N03;
//! [`crate::target_anchor`]).
//!
//! `--probe target-review <scene>` locks the nearest vehicle of
//! `MERCS_TARGET_REVIEW_CHASSIS` (`AIRCRFTA`, the helicopter, by default),
//! stands the player where it sees that vehicle about twenty degrees up, and
//! writes a clip into `MERCS_RENDER_OUT` (a fresh folder):
//! `MERCS_TARGET_REVIEW_FRAMES` frames (24), `MERCS_TARGET_REVIEW_TICKS`
//! simulation steps apart (30), the cockpit turning a few degrees either way
//! so the helicopter crosses the frame while it flies. Each frame is the
//! desktop cockpit with its HUD (`desktop-NNN.png`, `MERCS_RESOLUTION`) and
//! the VR stand-in's two eyes drawn through the headset path
//! (`eye0-NNN.png`, `eye1-NNN.png`, `MERCS_VR_EYE`, 2364×2364 by default;
//! run it with `MERCS_VR_HEAD=still`).
//!
//! **The instrument is the box against the drawn model**, in each view: the
//! box the HUD drew (`Client::target_screen` through that view's own
//! projection) and the rows of the vehicle's model at its live position.
//! A box holds the model when the model's middle row is inside it. Each
//! frame says so for the box drawn and for the old centre
//! ([`crate::target_anchor::Anchor::Middle`]), the control that must miss.
//! The VR eyes carry the box under the Enhanced HUD only, as V5 drew it.
//!
//! **Not one of the probes `all` runs**: it writes pictures, and it moves
//! the player.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::{self, ViewMode};
use mercs_render::hud::TargetScreen;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::Framebuffer;
use mercs_sim::ai::TargetFamily;
use mercs_sim::sensors::ContactFlags;

use crate::hardware::{Hardware, TextureFilter};
use crate::target_anchor::{self, Anchor};
use crate::vr_frames::{Mode, VrFrames};
use crate::{Client, GROUND_ALBEDO, compose_hardware, compose_hardware_views, views};

/// What the review found.
#[derive(Debug, Default)]
pub struct Outcome {
    pub frames: usize,
    pub written: usize,
    /// Views (the desktop frame and each eye, every frame) whose box was on
    /// the screen, and of them the ones whose box held the model.
    pub on_screen: usize,
    pub held: usize,
    /// The same views under the old centre: how many of them it held.
    pub held_before: usize,
    pub eyes: usize,
}

/// The eye's near distance in `vr_hud`'s projection of the box.
const EYE_NEAR: f32 = 5.0;

fn env_number(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(default)
}

/// The target: the nearest live vehicle on `chassis`, as its actor index and
/// handle.
fn find(client: &Client, chassis: &str) -> Option<(usize, mercs_sim::ai::TargetHandle)> {
    let me = client.runtime.pilots[0].mech.position;
    client
        .runtime
        .ai
        .iter()
        .filter(|a| a.mech.is_shared_family_vehicle() && !a.mech.destroyed)
        .filter(|a| {
            client
                .actor_chassis
                .get(a.actor_index)
                .is_some_and(|name| name.eq_ignore_ascii_case(chassis))
        })
        .filter_map(|a| {
            let handle = client.runtime.actor_handles.get(a.actor_index).copied()??;
            let p = a.mech.position;
            Some((
                (p.x - me.x).powi(2) + (p.z - me.z).powi(2),
                a.actor_index,
                handle,
            ))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, index, handle)| (index, handle))
}

/// The box a view drew, as `(x, y, half)` (`half` 0 off the screen).
fn boxed(screen: Option<TargetScreen>) -> Option<(i32, i32, i32, bool)> {
    match screen? {
        TargetScreen::OnScreen { x, y, half } => Some((x, y, half, true)),
        TargetScreen::OffScreen { x, y } => Some((x, y, 0, false)),
    }
}

/// The rows of the model's top, middle and bottom through `mvp`.
fn model_rows(mvp: Mat4, at: Vec3, span: (f32, f32), size: (u32, u32)) -> Option<[i32; 3]> {
    let row = |y: f32| crate::project(mvp, Vec3::new(at.x, at.y + y, at.z), size.0, size.1);
    Some([
        row(span.1)?.1,
        row((span.0 + span.1) / 2.0)?.1,
        row(span.0)?.1,
    ])
}

fn holds(b: Option<(i32, i32, i32, bool)>, rows: Option<[i32; 3]>) -> bool {
    match (b, rows) {
        (Some((_, y, half, true)), Some([_, middle, _])) => (y - half..=y + half).contains(&middle),
        _ => false,
    }
}

/// One view's verdict, for the log, and the counts.
fn judge(
    out: &mut Outcome,
    client: &Client,
    mvp: Mat4,
    size: (u32, u32),
    target: (Vec3, f32, (f32, f32), Option<f32>),
    what: &str,
) -> String {
    let (at, extent, span, lift) = target;
    let drawn = boxed(client.target_screen(mvp, size.0, size.1));
    let before = boxed(target_anchor::screen(
        mvp,
        target_anchor::actor(at, extent, lift, Anchor::Middle),
        size.0,
        size.1,
    ));
    let rows = model_rows(mvp, at, span, size);
    let (now, then) = (holds(drawn, rows), holds(before, rows));
    if drawn.is_some_and(|b| b.3) {
        out.on_screen += 1;
        out.held += usize::from(now);
        out.held_before += usize::from(then);
    }
    format!(
        "{what} box {drawn:?} model rows {rows:?} holds {now}; old centre {before:?} holds {then}"
    )
}

/// The device's copy of everything the frame draws.
pub(super) fn hold(
    client: &Client,
    device: &mut Hardware,
) -> Option<crate::resident_world::ResidentWorld> {
    device.upload_images(&client.world.images);
    if let Some(remade) = &client.remade
        && let Err(reason) = remade.upload(device)
    {
        println!("target review: the device could not hold the remade Mechs ({reason})");
    }
    if let Some(art) = &client.hud_art
        && let Err(reason) = device.upload_hud_art(art)
    {
        println!("target review: the device could not hold the HUD's art ({reason})");
    }
    crate::resident_world::upload(
        &client.world,
        &client.reach,
        client.ground.face(0.0, 0.0, GROUND_ALBEDO).as_ref(),
        client.world_assets.as_ref(),
        &crate::resident_world::actor_images::ActorImages::of(client),
        device,
    )
}

pub(super) fn write(
    path: &std::path::Path,
    frame: &Framebuffer,
    rect: Option<mercs_render::overlay::Rect>,
) -> bool {
    let (w, h, colour) = match rect {
        None => (frame.width, frame.height, frame.colour.clone()),
        Some(r) => {
            let mut colour = Vec::with_capacity((r.width * r.height) as usize);
            for y in r.y..r.y + r.height {
                let row = y as usize * frame.width as usize;
                colour.extend_from_slice(
                    &frame.colour[row + r.x as usize..row + (r.x + r.width) as usize],
                );
            }
            (r.width as u32, r.height as u32, colour)
        }
    };
    let png = mercs_render::png::encode_rgba(w, h, &colour);
    match std::fs::write(path, png) {
        Ok(()) => true,
        Err(e) => {
            println!("target review: {}: {e}", path.display());
            false
        }
    }
}

/// **Run the review.** `Err` says why nothing could be drawn.
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let folder = std::env::var("MERCS_RENDER_OUT")
        .map(std::path::PathBuf::from)
        .map_err(|_| "MERCS_RENDER_OUT names no folder".to_owned())?;
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let chassis =
        std::env::var("MERCS_TARGET_REVIEW_CHASSIS").unwrap_or_else(|_| "AIRCRFTA".to_owned());
    let frames = env_number("MERCS_TARGET_REVIEW_FRAMES", 24);
    let ticks = env_number("MERCS_TARGET_REVIEW_TICKS", 30);
    let (index, handle) =
        find(client, &chassis).ok_or_else(|| format!("no live {chassis} in this mission"))?;
    debug_assert_eq!(handle.family(), Some(TargetFamily::Actor));
    let model = client
        .actor_chassis
        .get(index)
        .and_then(|name| client.models.get(name))
        .ok_or("the target has no model")?;
    let span = (model.min_y, model.max_y);
    let lift = client.origin_lift_of(handle);
    let extent = client.chassis_extent(handle);
    println!(
        "target review: {chassis} actor {index} ({handle:?}); anchor {} ({}); model {:.0}..{:.0} over its position, origin lift {lift:?}, extent {extent:.0}",
        target_anchor::anchor().word(),
        target_anchor::LEVER,
        span.0,
        span.1
    );
    // The lock, identified, as `MERCS_SELFTEST_LOCK=scanned` holds one.
    client.sim.runtime.pilots[0].lock = Some(handle);
    if let Some(flags) = client.sim.runtime.world.flags(handle) {
        client
            .sim
            .runtime
            .world
            .set_flags(handle, flags.union(ContactFlags::IDENTIFIED));
    }
    client
        .sim
        .runtime
        .world
        .mark_discovered(handle, client.sim.runtime.pilots[0].group);

    // **Stand the player where it sees the helicopter about twenty degrees
    // up**, inside the cockpit's field and the sensors' range: of sixteen
    // bearings round it, the one whose ground is nearest the ground under
    // the helicopter, so no plateau stands between them.
    let target_at = |client: &Client| {
        let (position, _) = client.live_placement(index);
        position
    };
    let t = target_at(client);
    let support = &client.sim.runtime.support;
    let ground = support.height_below(t.x, t.z, t.y + 1_000.0);
    let rise = lift.unwrap_or(extent) + t.y - ground;
    let distance = ((rise - 900.0) / 20f32.to_radians().tan()).clamp(8_000.0, 60_000.0);
    let (x, y, z) = (0..16)
        .map(|k| {
            let bearing = k as f32 / 16.0 * std::f32::consts::TAU;
            let (x, z) = (
                t.x + bearing.sin() * distance,
                t.z + bearing.cos() * distance,
            );
            (x, support.height_below(x, z, 1.0e6), z)
        })
        .min_by(|a, b| (a.1 - ground).abs().total_cmp(&(b.1 - ground).abs()))
        .expect("sixteen bearings");
    println!(
        "target review: the helicopter's frame at ({:.0}, {:.0}, {:.0}), the ground under it at {ground:.0}",
        t.x, t.y, t.z
    );
    let at = mercs_sim::movement::Vector3 { x, y, z };
    let runtime = &mut client.sim.runtime;
    runtime.pilots[0].mech.position = at;
    runtime.pilots[0].mech.integrated_position = at;
    runtime.pilots[0].previous_position = at;
    runtime.pilots[0].mech.motion_x.velocity = 0.0;
    runtime.pilots[0].mech.motion_y.velocity = 0.0;
    runtime.pilots[0].mech.motion_z.velocity = 0.0;
    println!(
        "target review: the player stands at ({x:.0}, {y:.0}, {z:.0}), {distance:.0} from the helicopter"
    );

    let size = crate::frame_size();
    let mut desktop = Hardware::headless_filtered(size.0, size.1, TextureFilter::from_env())?;
    let mut desktop_world = hold(client, &mut desktop);
    let mut layer = Framebuffer::new(size.0, size.1);

    // The stand-in, its eyes side by side on a device of its own, as the
    // headset's frame is drawn (`vr_frames`' eye tests).
    let mut vr = VrFrames::new(Mode::StandIn);
    let mut pair_device = None;
    if let Some(adopted) = vr.window_device() {
        vr.set_adopted(true);
        if let Some((w, h)) = vr.eye_frame() {
            match Hardware::headless_on(w, h, adopted) {
                Ok(device) => pair_device = Some(device),
                Err(reason) => println!("target review: no stereo device ({reason})"),
            }
        }
    }
    let mut pair_world = pair_device.as_mut().and_then(|device| hold(client, device));
    let mut pair_layer = pair_device
        .as_ref()
        .map(|device| Framebuffer::new(device.size().0, device.size().1));
    println!(
        "target review: the stand-in's eyes {:?} (MERCS_VR_EYE; MERCS_VR_HEAD should be still)",
        vr.eye_frame()
    );

    let mut out = Outcome {
        frames,
        ..Outcome::default()
    };
    let mut dropped = 0usize;
    let idle = ActionState::default();
    for k in 0..frames {
        for _ in 0..ticks {
            client.step(&idle);
            client.leave_cockpit_due();
        }
        // **The lock held again where the runtime let it go** (a target
        // gone dormant or out of range): the review is of the box, not of
        // the lock's rules, and the log counts the frames it was retaken.
        if client.sim.runtime.pilots[0].lock != Some(handle) {
            dropped += 1;
            client.sim.runtime.pilots[0].lock = Some(handle);
        }
        // Face the helicopter, swinging a few degrees either way.
        let t = target_at(client);
        let me = client.sim.runtime.pilots[0].mech.position;
        let swing = 6.0 * (k as f32 / frames.max(1) as f32 * std::f32::consts::TAU).sin();
        client.sim.runtime.pilots[0].mech.heading_degrees =
            (t.x - me.x).atan2(t.z - me.z).to_degrees() + swing;
        let target = (t, extent, span, lift);

        // The desktop frame.
        client.resident_world = desktop_world.take();
        let drawn = compose_hardware(&mut desktop, client, ViewMode::Cockpit, None, &mut layer)
            .and_then(|d| d.ok_or_else(|| "the device skipped the frame".to_owned()))
            .and_then(|_| desktop.read_back());
        desktop_world = client.resident_world.take();
        let placement = client.placement(ViewMode::Cockpit);
        let view = views::View::desktop(size, placement.forward(), client.fov_y(ViewMode::Cockpit));
        let mvp = view
            .lens
            .projection(camera::NEAR_PLANE, crate::VIEW_DISTANCE)
            .multiply(view.view_matrix(placement.eye));
        let mut line = format!("target review: frame {k}: ");
        line += &judge(&mut out, client, mvp, size, target, "desktop");
        if let Ok(frame) = &drawn {
            out.written += usize::from(write(
                &folder.join(format!("desktop-{k:03}.png")),
                frame,
                None,
            ));
        } else if let Err(e) = &drawn {
            line += &format!(" (desktop not drawn: {e})");
        }

        // The stand-in's two eyes, through the headset's path.
        if let (Some(device), Some(eye_layer)) = (pair_device.as_mut(), pair_layer.as_mut())
            && let Some(mut frame) = vr.begin()
        {
            vr.locate(&mut frame);
            let head = client.head_frames(ViewMode::Cockpit, vr.head_settings());
            let eyes = vr.eye_views(&frame, &head, client.drawn_interior(), device.size());
            if let Some(eyes) = eyes {
                client.resident_world = pair_world.take();
                let composed = compose_hardware_views(
                    device,
                    client,
                    ViewMode::Cockpit,
                    None,
                    eye_layer,
                    Some(&eyes),
                )
                .and_then(|d| d.ok_or_else(|| "the device skipped the frame".to_owned()))
                .and_then(|_| device.read_back());
                pair_world = client.resident_world.take();
                let anchor = client.placement(ViewMode::Cockpit).eye;
                for (e, eye) in eyes.iter().enumerate() {
                    let mvp = eye
                        .lens
                        .projection(EYE_NEAR, 1_000_000.0)
                        .multiply(eye.view_matrix(anchor));
                    line += " | ";
                    line += &judge(
                        &mut out,
                        client,
                        mvp,
                        eye.size(),
                        target,
                        &format!("eye {e}"),
                    );
                    out.eyes += 1;
                    if let Ok(picture) = &composed {
                        out.written += usize::from(write(
                            &folder.join(format!("eye{e}-{k:03}.png")),
                            picture,
                            Some(eye.rect),
                        ));
                    }
                }
                vr.end(frame, 0, Some(device));
            } else {
                vr.end(frame, 0, None);
            }
        }
        println!("{line}");
    }
    client.resident_world = desktop_world;
    println!("target review: the lock was retaken before {dropped} of {frames} frames");
    Ok(out)
}
