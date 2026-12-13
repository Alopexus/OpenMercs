//! **A static's target box under each rule, side by side, as pictures**
//! (wave 5, A6; the owner's Q22 of stage 1; [`crate::static_box`]).
//!
//! `--probe static-box-review <scene>` locks each static named in
//! `MERCS_STATIC_BOX_REVIEW` (`RES#key[:metres[:bearing]]`, `,` between
//! them), stands the player on the ground that many metres from the
//! static's sphere (350 by default) on that bearing (degrees from the
//! static, on the heading convention: zero along `+Z`, growing toward
//! `+X`; by default toward where the player started), faces it, and draws
//! the cockpit with its HUD once under each rule: today's placement box,
//! the 16-bit build's sphere and the 8-bit build's half sphere
//! (`NN-<res>-<key>-<rule>.png`, `MERCS_RESOLUTION`, into
//! `MERCS_RENDER_OUT`, a fresh folder). Nothing moves between the three:
//! the rule is a presentation and the frames are drawn from one state.
//!
//! **The instrument is the box against the drawn model**: each rule's box
//! and the screen rectangle of the static's standing faces, written to
//! `boxes.json` beside the pictures with the share of that rectangle the box
//! covers and whether it holds the model's middle and the whole of it. A
//! contact sheet is made from the pictures and this file outside the client.
//!
//! **Not one of the probes `all` runs**: it writes pictures, and it moves
//! the player.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::ViewMode;
use mercs_render::hud::TargetScreen;
use mercs_render::math::Mat4;
use mercs_render::raster::Framebuffer;
use mercs_sim::sensors::ContactFlags;

use super::target_review::{hold, write};
use crate::hardware::{Hardware, TextureFilter};
use crate::static_box::{self, Rule};
use crate::{Client, compose_hardware, views};

/// The default distance, metres: inside the usual engagement range and the
/// sensors' reach, far enough that most buildings fit the view.
const DEFAULT_METRES: f32 = 350.0;

/// What the review found.
#[derive(Debug, Default)]
pub struct Outcome {
    pub asked: usize,
    pub found: usize,
    pub written: usize,
    /// Per rule (in [`Rule::ALL`]'s order): boxes on the screen, boxes that
    /// held the model's middle, and boxes that held all of it.
    pub on_screen: [usize; 3],
    pub middle: [usize; 3],
    pub whole: [usize; 3],
}

/// One entry of `MERCS_STATIC_BOX_REVIEW`.
#[derive(Debug, Clone, PartialEq)]
struct Ask {
    resource: String,
    key: i16,
    metres: f32,
    bearing: Option<f32>,
}

fn asks(word: &str) -> Vec<Ask> {
    word.split(',')
        .filter(|entry| !entry.trim().is_empty())
        .filter_map(|entry| {
            let mut fields = entry.trim().split(':');
            let (resource, key) = fields.next()?.split_once('#')?;
            if resource.trim().is_empty() {
                return None;
            }
            let key = key.trim().parse().ok()?;
            let metres = fields
                .next()
                .and_then(|m| m.trim().parse().ok())
                .unwrap_or(DEFAULT_METRES);
            let bearing = fields.next().and_then(|b| b.trim().parse().ok());
            Some(Ask {
                resource: resource.trim().to_ascii_uppercase(),
                key,
                metres,
                bearing,
            })
        })
        .collect()
}

/// The screen rectangle of the static's standing faces, `[x0, y0, x1, y1]`,
/// from the corners in front of the camera.
fn model_rect(
    client: &Client,
    handle: mercs_sim::ai::TargetHandle,
    mvp: Mat4,
    size: (u32, u32),
) -> Option<[i32; 4]> {
    let entry = client.static_faces.iter().find(|e| e.handle == handle)?;
    let mut rect = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    for range in &entry.standing {
        for index in range.clone() {
            let face = client.world_face(index);
            for corner in &face.positions[..face.corners] {
                if let Some((x, y)) = crate::project(mvp, *corner, size.0, size.1) {
                    rect = [
                        rect[0].min(x),
                        rect[1].min(y),
                        rect[2].max(x),
                        rect[3].max(y),
                    ];
                }
            }
        }
    }
    (rect[0] <= rect[2]).then_some(rect)
}

/// A box's verdict against the model's rectangle: the share of the
/// rectangle inside it, whether it holds the rectangle's middle, and
/// whether it holds all of it.
fn verdict(screen: Option<TargetScreen>, model: Option<[i32; 4]>) -> (f32, bool, bool, bool) {
    let (Some(TargetScreen::OnScreen { x, y, half }), Some(m)) = (screen, model) else {
        return (0.0, false, false, false);
    };
    let b = [x - half, y - half, x + half, y + half];
    let w = (m[2] - m[0]).max(1) as f32;
    let h = (m[3] - m[1]).max(1) as f32;
    let iw = (m[2].min(b[2]) - m[0].max(b[0])).max(0) as f32;
    let ih = (m[3].min(b[3]) - m[1].max(b[1])).max(0) as f32;
    let (mx, my) = ((m[0] + m[2]) / 2, (m[1] + m[3]) / 2);
    let middle = (b[0]..=b[2]).contains(&mx) && (b[1]..=b[3]).contains(&my);
    let whole = b[0] <= m[0] && b[1] <= m[1] && m[2] <= b[2] && m[3] <= b[3];
    ((iw * ih) / (w * h), true, middle, whole)
}

/// **Run the review.** `Err` says why nothing could be drawn.
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let folder = std::env::var("MERCS_RENDER_OUT")
        .map(std::path::PathBuf::from)
        .map_err(|_| "MERCS_RENDER_OUT names no folder".to_owned())?;
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let asked = asks(&std::env::var("MERCS_STATIC_BOX_REVIEW").unwrap_or_default());
    if asked.is_empty() {
        return Err(
            "MERCS_STATIC_BOX_REVIEW names no static (RES#key[:metres[:bearing]])".to_owned(),
        );
    }
    let size = crate::frame_size();
    let mut device = Hardware::headless_filtered(size.0, size.1, TextureFilter::from_env())?;
    let mut resident = hold(client, &mut device);
    let mut layer = Framebuffer::new(size.0, size.1);
    let start = client.runtime.pilots[0].mech.position;
    let mut out = Outcome {
        asked: asked.len(),
        ..Outcome::default()
    };
    let mut records = Vec::new();
    let idle = ActionState::default();
    for (n, ask) in asked.iter().enumerate() {
        let Some(placed) = client
            .placed_statics
            .iter()
            .find(|p| p.resource == ask.resource && p.placement_key == ask.key)
            .cloned()
        else {
            println!(
                "static box review: {}#{}: no placed static",
                ask.resource, ask.key
            );
            continue;
        };
        let handle = placed.handle;
        let Some((centre, radius)) = client.static_sphere(handle) else {
            println!("static box review: {}#{}: no sphere", ask.resource, ask.key);
            continue;
        };
        out.found += 1;
        // Stand on the ground `metres` out on the bearing, facing the
        // sphere's centre.
        let bearing = ask.bearing.map_or_else(
            || (start.x - centre.x).atan2(start.z - centre.z),
            f32::to_radians,
        );
        let distance = ask.metres * 100.0;
        let (x, z) = (
            centre.x + bearing.sin() * distance,
            centre.z + bearing.cos() * distance,
        );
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
            runtime.pilots[0].mech.heading_degrees =
                (centre.x - x).atan2(centre.z - z).to_degrees();
            runtime.pilots[0].lock = Some(handle);
            if let Some(flags) = runtime.world.flags(handle) {
                runtime
                    .world
                    .set_flags(handle, flags.union(ContactFlags::IDENTIFIED));
            }
            let group = runtime.pilots[0].group;
            runtime.world.mark_discovered(handle, group);
        };
        place(client);
        for _ in 0..3 {
            client.step(&idle);
            client.leave_cockpit_due();
            place(client);
        }
        let placement = client.placement(ViewMode::Cockpit);
        let view = views::View::desktop(size, placement.forward(), client.fov_y(ViewMode::Cockpit));
        let mvp = view
            .lens
            .projection(mercs_render::camera::NEAR_PLANE, crate::VIEW_DISTANCE)
            .multiply(view.view_matrix(placement.eye));
        let model = model_rect(client, handle, mvp, size);
        let mut line = format!(
            "static box review: {n:02} {}#{} {:?} sphere ({:.0}, {:.0}, {:.0}) r {radius:.0}, from {:.0} m at {:.0} deg; model on screen {model:?}",
            ask.resource,
            ask.key,
            placed.name,
            centre.x,
            centre.y,
            centre.z,
            ask.metres,
            bearing.to_degrees()
        );
        let mut rules = Vec::new();
        for (r, rule) in Rule::ALL.into_iter().enumerate() {
            static_box::set_override(Some(rule));
            let screen = client.target_screen(mvp, size.0, size.1);
            client.resident_world = resident.take();
            let drawn = compose_hardware(&mut device, client, ViewMode::Cockpit, None, &mut layer)
                .and_then(|d| d.ok_or_else(|| "the device skipped the frame".to_owned()))
                .and_then(|_| device.read_back());
            resident = client.resident_world.take();
            let (cover, on, middle, whole) = verdict(screen, model);
            out.on_screen[r] += usize::from(on);
            out.middle[r] += usize::from(middle);
            out.whole[r] += usize::from(whole);
            let name = format!(
                "{n:02}-{}-{}-{}.png",
                ask.resource.to_ascii_lowercase(),
                ask.key,
                rule.word()
            );
            match &drawn {
                Ok(frame) => out.written += usize::from(write(&folder.join(&name), frame, None)),
                Err(e) => line += &format!(" ({} not drawn: {e})", rule.word()),
            }
            line += &format!(
                "; {} {screen:?} covers {cover:.2} middle {middle} whole {whole}",
                rule.word()
            );
            let (bx, by, bh) = match screen {
                Some(TargetScreen::OnScreen { x, y, half }) => (x, y, half),
                Some(TargetScreen::OffScreen { x, y }) => (x, y, 0),
                None => (0, 0, -1),
            };
            rules.push(format!(
                "{{\"rule\":\"{}\",\"file\":\"{name}\",\"x\":{bx},\"y\":{by},\"half\":{bh},\"cover\":{cover:.3},\"middle\":{middle},\"whole\":{whole}}}",
                rule.word()
            ));
        }
        static_box::set_override(None);
        println!("{line}");
        let m = model.unwrap_or([0, 0, -1, -1]);
        records.push(format!(
            "{{\"n\":{n},\"resource\":\"{}\",\"key\":{},\"name\":{:?},\"metres\":{},\"bearing\":{:.1},\"radius\":{radius:.0},\"model\":[{},{},{},{}],\"rules\":[{}]}}",
            ask.resource,
            ask.key,
            placed.name,
            ask.metres,
            bearing.to_degrees(),
            m[0],
            m[1],
            m[2],
            m[3],
            rules.join(",")
        ));
    }
    client.resident_world = resident;
    let json = format!(
        "{{\"size\":[{},{}],\"targets\":[\n{}\n]}}\n",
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
    fn the_asks_read_with_and_without_their_distance_and_bearing() {
        assert_eq!(
            asks("sig2are1#74, bet1are1#9:600 ,MCC1ARE1#3:250:-90,junk,#3"),
            vec![
                Ask {
                    resource: "SIG2ARE1".to_owned(),
                    key: 74,
                    metres: DEFAULT_METRES,
                    bearing: None
                },
                Ask {
                    resource: "BET1ARE1".to_owned(),
                    key: 9,
                    metres: 600.0,
                    bearing: None
                },
                Ask {
                    resource: "MCC1ARE1".to_owned(),
                    key: 3,
                    metres: 250.0,
                    bearing: Some(-90.0)
                },
            ]
        );
    }

    #[test]
    fn a_verdict_measures_the_model_s_rectangle() {
        let boxed = |x, y, half| Some(TargetScreen::OnScreen { x, y, half });
        let model = Some([90, 80, 110, 120]);
        assert_eq!(verdict(boxed(100, 100, 30), model), (1.0, true, true, true));
        let (cover, on, middle, whole) = verdict(boxed(100, 110, 10), model);
        assert!(on && middle && !whole);
        assert!((cover - 0.5).abs() < 1e-6, "{cover}");
        assert_eq!(
            verdict(boxed(300, 300, 5), model),
            (0.0, true, false, false)
        );
        assert_eq!(
            verdict(Some(TargetScreen::OffScreen { x: 0, y: 0 }), model),
            (0.0, false, false, false)
        );
    }
}
