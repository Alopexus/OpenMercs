//! **An actor's target box at four bearings, before and after, as
//! pictures** (wave 5, A7; the owner's Q23 of stage 2b;
//! [`crate::target_anchor::Size`]).
//!
//! `--probe actor-box-review <scene>` locks the nearest live actor of each
//! chassis named in `MERCS_ACTOR_BOX_REVIEW` (`CHASSIS[:metres]`, `,`
//! between them; a Mech or a vehicle), and for each bearing of
//! `MERCS_ACTOR_BOX_REVIEW_BEARINGS` (`0,90,180,270` by default: the
//! target's bearing from the player, on the heading convention, zero along
//! `+Z` growing toward `+X`) stands the player on the ground that many
//! metres from it (300 by default), faces it, and draws the cockpit with its
//! HUD once under each size rule: the axis rule this client drew before A7
//! and the original's depth rule (`NN-<chassis>-bBBB-<rule>.png`,
//! `MERCS_RESOLUTION`, into `MERCS_RENDER_OUT`, a fresh folder). Nothing
//! moves between the two: the rule is a presentation and both frames are
//! drawn from one state.
//!
//! **The instrument is the box against the drawn model**: each rule's box,
//! the rows of the model's top, middle and bottom at its live position, and
//! the eye's distance to it, written to `boxes.json` beside the pictures. A
//! contact sheet is made from the pictures and this file outside the client.
//!
//! **Not one of the probes `all` runs**: it writes pictures, and it moves
//! the player.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::ViewMode;
use mercs_render::hud::TargetScreen;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::Framebuffer;
use mercs_sim::ai::TargetHandle;
use mercs_sim::sensors::ContactFlags;

use super::target_review::{hold, write};
use crate::hardware::{Hardware, TextureFilter};
use crate::target_anchor::{self, Size};
use crate::{Client, compose_hardware, views};

/// The default distance, metres.
const DEFAULT_METRES: f32 = 300.0;

/// The default bearings, degrees.
const DEFAULT_BEARINGS: [f32; 4] = [0.0, 90.0, 180.0, 270.0];

/// What the review found.
#[derive(Debug, Default)]
pub struct Outcome {
    pub asked: usize,
    pub found: usize,
    pub views: usize,
    pub written: usize,
    /// Per rule (in [`Size::ALL`]'s order): boxes on the screen, and boxes
    /// at the eight-pixel floor.
    pub on_screen: [usize; 2],
    pub floored: [usize; 2],
    /// Per rule: the largest spread of one target's half-sizes over its
    /// bearings, in pixels.
    pub spread: [i32; 2],
}

/// One entry of `MERCS_ACTOR_BOX_REVIEW`.
#[derive(Debug, Clone, PartialEq)]
struct Ask {
    chassis: String,
    metres: f32,
}

fn asks(word: &str) -> Vec<Ask> {
    word.split(',')
        .filter_map(|entry| {
            let mut fields = entry.trim().split(':');
            let chassis = fields.next()?.trim();
            if chassis.is_empty() {
                return None;
            }
            let metres = fields
                .next()
                .and_then(|m| m.trim().parse().ok())
                .unwrap_or(DEFAULT_METRES);
            Some(Ask {
                chassis: chassis.to_ascii_uppercase(),
                metres,
            })
        })
        .collect()
}

fn bearings(word: Option<&str>) -> Vec<f32> {
    let read: Vec<f32> = word
        .unwrap_or_default()
        .split(',')
        .filter_map(|b| b.trim().parse().ok())
        .collect();
    if read.is_empty() {
        DEFAULT_BEARINGS.to_vec()
    } else {
        read
    }
}

/// The nearest live actor on `chassis`, Mech or vehicle, as its actor index
/// and handle.
fn find(client: &Client, chassis: &str) -> Option<(usize, TargetHandle)> {
    let me = client.runtime.pilots[0].mech.position;
    client
        .runtime
        .ai
        .iter()
        .filter(|a| !a.mech.destroyed)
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

/// The rows of the model's top, middle and bottom through `mvp`.
fn model_rows(mvp: Mat4, at: Vec3, span: (f32, f32), size: (u32, u32)) -> Option<[i32; 3]> {
    let row = |y: f32| crate::project(mvp, Vec3::new(at.x, at.y + y, at.z), size.0, size.1);
    Some([
        row(span.1)?.1,
        row((span.0 + span.1) / 2.0)?.1,
        row(span.0)?.1,
    ])
}

/// **Run the review.** `Err` says why nothing could be drawn.
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let folder = std::env::var("MERCS_RENDER_OUT")
        .map(std::path::PathBuf::from)
        .map_err(|_| "MERCS_RENDER_OUT names no folder".to_owned())?;
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let asked = asks(&std::env::var("MERCS_ACTOR_BOX_REVIEW").unwrap_or_default());
    if asked.is_empty() {
        return Err("MERCS_ACTOR_BOX_REVIEW names no chassis (CHASSIS[:metres])".to_owned());
    }
    let bearings = bearings(
        std::env::var("MERCS_ACTOR_BOX_REVIEW_BEARINGS")
            .ok()
            .as_deref(),
    );
    let size = crate::frame_size();
    let mut device = Hardware::headless_filtered(size.0, size.1, TextureFilter::from_env())?;
    let mut resident = hold(client, &mut device);
    let mut layer = Framebuffer::new(size.0, size.1);
    let mut out = Outcome {
        asked: asked.len(),
        ..Outcome::default()
    };
    let mut records = Vec::new();
    let idle = ActionState::default();
    let mut n = 0usize;
    for ask in &asked {
        let Some((index, handle)) = find(client, &ask.chassis) else {
            println!("actor box review: {}: no live actor", ask.chassis);
            continue;
        };
        out.found += 1;
        let Some(model) = client
            .actor_chassis
            .get(index)
            .and_then(|name| client.models.get(name))
        else {
            println!("actor box review: {}: no model", ask.chassis);
            continue;
        };
        let span = (model.min_y, model.max_y);
        let extent = client.chassis_extent(handle);
        let mut halves: [Vec<i32>; 2] = [Vec::new(), Vec::new()];
        for &bearing in &bearings {
            let target = client.live_placement(index).0;
            let b = bearing.to_radians();
            let distance = ask.metres * 100.0;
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
            // The torso tilted onto the target's middle, so a target below
            // or above the eye is still in the middle of the view.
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
            let at = client.live_placement(index).0;
            let placement = client.placement(ViewMode::Cockpit);
            let eye = placement.eye;
            let range = ((at.x - eye.x).powi(2) + (at.z - eye.z).powi(2)).sqrt();
            let view =
                views::View::desktop(size, placement.forward(), client.fov_y(ViewMode::Cockpit));
            let mvp = view
                .lens
                .projection(mercs_render::camera::NEAR_PLANE, crate::VIEW_DISTANCE)
                .multiply(view.view_matrix(eye));
            let rows = model_rows(mvp, at, span, size);
            out.views += 1;
            let mut line = format!(
                "actor box review: {n:02} {} actor {index} bearing {bearing:.0}: range {:.0} m, extent {extent:.0}, model rows {rows:?}",
                ask.chassis,
                range / 100.0
            );
            let mut rules = Vec::new();
            for (r, rule) in Size::ALL.into_iter().enumerate() {
                target_anchor::set_size_override(Some(rule));
                let screen = client.target_screen(mvp, size.0, size.1);
                client.resident_world = resident.take();
                let drawn =
                    compose_hardware(&mut device, client, ViewMode::Cockpit, None, &mut layer)
                        .and_then(|d| d.ok_or_else(|| "the device skipped the frame".to_owned()))
                        .and_then(|_| device.read_back());
                resident = client.resident_world.take();
                let name = format!(
                    "{n:02}-{}-b{:03}-{}.png",
                    ask.chassis.to_ascii_lowercase(),
                    bearing.rem_euclid(360.0).round() as i32,
                    rule.word()
                );
                match &drawn {
                    Ok(frame) => {
                        out.written += usize::from(write(&folder.join(&name), frame, None))
                    }
                    Err(e) => line += &format!(" ({} not drawn: {e})", rule.word()),
                }
                let (bx, by, bh) = match screen {
                    Some(TargetScreen::OnScreen { x, y, half }) => {
                        out.on_screen[r] += 1;
                        out.floored[r] += usize::from(half <= 8);
                        halves[r].push(half);
                        (x, y, half)
                    }
                    Some(TargetScreen::OffScreen { x, y }) => (x, y, 0),
                    None => (0, 0, -1),
                };
                line += &format!("; {} {screen:?}", rule.word());
                rules.push(format!(
                    "{{\"rule\":\"{}\",\"file\":\"{name}\",\"x\":{bx},\"y\":{by},\"half\":{bh}}}",
                    rule.word()
                ));
            }
            target_anchor::set_size_override(None);
            println!("{line}");
            let [top, middle, bottom] = rows.unwrap_or([0, 0, 0]);
            records.push(format!(
                "{{\"n\":{n},\"chassis\":\"{}\",\"actor\":{index},\"bearing\":{bearing:.1},\"metres\":{:.1},\"extent\":{extent:.0},\"rows\":[{top},{middle},{bottom}],\"rules\":[{}]}}",
                ask.chassis,
                range / 100.0,
                rules.join(",")
            ));
            n += 1;
        }
        for (r, halves) in halves.iter().enumerate() {
            if let (Some(lo), Some(hi)) = (halves.iter().min(), halves.iter().max()) {
                out.spread[r] = out.spread[r].max(hi - lo);
            }
        }
    }
    client.resident_world = resident;
    let json = format!(
        "{{\"size\":[{},{}],\"views\":[\n{}\n]}}\n",
        size.0,
        size.1,
        records.join(",\n")
    );
    std::fs::write(folder.join("boxes.json"), json).map_err(|e| format!("boxes.json: {e}"))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_asks_and_bearings_read() {
        assert_eq!(
            asks("timberwolf, turretb:450 ,,:3"),
            vec![
                Ask {
                    chassis: "TIMBERWOLF".to_owned(),
                    metres: DEFAULT_METRES
                },
                Ask {
                    chassis: "TURRETB".to_owned(),
                    metres: 450.0
                },
            ]
        );
        assert_eq!(bearings(None), DEFAULT_BEARINGS.to_vec());
        assert_eq!(bearings(Some("")), DEFAULT_BEARINGS.to_vec());
        assert_eq!(bearings(Some("45, -90,x")), vec![45.0, -90.0]);
    }
}
