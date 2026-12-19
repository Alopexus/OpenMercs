//! **The target's box in a headset's eye at three ranges, under each size
//! rule, beside the desktop's** (wave 5, B8; the owner's Q20 of stage 3:
//! "target square overlays are a bit too large in VR currently";
//! [`crate::vr_hud_place::target_marks`]).
//!
//! `--probe vr-box-review <scene>` locks the nearest live actor on the
//! chassis `MERCS_VR_BOX_REVIEW` names (`CHASSIS[:m,m,...]`, 100, 400 and
//! 1,000 m by default), and at each range stands the player on the ground
//! that far from it on `MERCS_VR_BOX_REVIEW_BEARING` (0, south of it, by
//! default), faces it, tilts the torso onto its middle, and
//! draws, from one state:
//!
//! - **the desktop's frame** (`MERCS_RESOLUTION`, the Enhanced HUD as a
//!   flight draws it), `RR-desktop.png`;
//! - **a headset's eye** through the same path a headset frame takes
//!   (`compose_hardware_views` with the eye as the frame's one view, so
//!   `vr_hud::draw` lays the status HUD and the target's marks out as in a
//!   flight), 2,364 pixels square through the owner's Steam Frame's left
//!   lens as his trace of 2026-10-16 recorded it (`MERCS_VR_BOX_REVIEW_LENS=stand-in`
//!   for the stand-in's 100 degrees), once under each rule of
//!   `MERCS_VR_BOX_REVIEW_RULES` (`eye,1.4,desktop,hud` by default),
//!   `RR-eye-<rule>.png`.
//!
//! `MERCS_VR_BOX_REVIEW_NAV=<n>` holds and faces the player's `n`th nav
//! point from each of those places instead, the torso level, so the frames
//! show a nav point's mark in both views.
//!
//! **The instrument** is `boxes.json` beside the pictures: per range the
//! eye's distance to the target, the target's extent, and per frame the
//! box's centre and half-size (the original's, in that frame's pixels), its
//! pixels a radian, and per rule the pen and the half the brackets draw
//! (22 to 60 of the pen's pixels), in pixels and degrees. A labelled sheet
//! is made from both outside the client, each frame cropped to the same
//! angles about the target.
//!
//! **Not one of the probes `all` runs**: it writes pictures, and it moves
//! the player.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::ViewMode;
use mercs_render::hud::TargetScreen;
use mercs_render::raster::Framebuffer;
use mercs_sim::ai::TargetHandle;
use mercs_sim::sensors::ContactFlags;

use super::target_review::{hold, write};
use crate::hardware::{Hardware, TextureFilter};
use crate::views::{Lens, Tangents, View};
use crate::vr_hud_place::target_marks::{self, BRACKETS_PX, Scale};
use crate::{Client, compose_hardware, compose_hardware_views};

/// The default ranges, metres.
const DEFAULT_METRES: [f32; 3] = [100.0, 400.0, 1_000.0];

/// The default rules, in the order the sheet shows them: today's, two
/// candidates, the default.
const DEFAULT_RULES: &str = "eye,1.4,desktop,hud";

/// **The owner's Steam Frame's left eye** (his trace of 2026-10-16,
/// `e0_fov_*`, radians: left, right, down, up), 2,364 pixels square.
const FRAME_LEFT: (f32, f32, f32, f32) = (-1.028_392_9, 0.881_573_7, -1.042_489_6, 0.867_089_6);

/// The headset eye's side, pixels.
const EYE_SIDE: u32 = 2364;

/// What the review found.
#[derive(Debug, Default)]
pub struct Outcome {
    pub found: bool,
    pub ranges: usize,
    pub written: usize,
    pub frames: usize,
    /// Per rule (the order asked): the eye's drawn half at each range,
    /// degrees.
    pub drawn: Vec<(String, Vec<f32>)>,
}

fn rules(word: Option<&str>) -> Vec<Scale> {
    word.unwrap_or(DEFAULT_RULES)
        .split(',')
        .filter_map(|w| Scale::parse(Some(w)).ok())
        .collect()
}

pub(super) fn asked(word: &str) -> Option<(String, Vec<f32>)> {
    let mut fields = word.trim().split(':');
    let chassis = fields.next()?.trim();
    if chassis.is_empty() {
        return None;
    }
    let metres: Vec<f32> = fields
        .next()
        .map(|m| m.split(',').filter_map(|v| v.trim().parse().ok()).collect())
        .unwrap_or_default();
    Some((
        chassis.to_ascii_uppercase(),
        if metres.is_empty() {
            DEFAULT_METRES.to_vec()
        } else {
            metres
        },
    ))
}

/// The nearest live actor on `chassis`.
pub(super) fn find(client: &Client, chassis: &str) -> Option<(usize, TargetHandle)> {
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

/// The live actors' chassis, for a review that found none.
pub(super) fn chassis_here(client: &Client) -> Vec<String> {
    let mut names: Vec<String> = client
        .runtime
        .ai
        .iter()
        .filter(|a| !a.mech.destroyed)
        .filter_map(|a| client.actor_chassis.get(a.actor_index).cloned())
        .collect();
    names.sort();
    names.dedup();
    names
}

/// One frame's box: centre and half-size in its pixels, or `None`.
fn on_screen(screen: Option<TargetScreen>) -> Option<(i32, i32, i32)> {
    match screen {
        Some(TargetScreen::OnScreen { x, y, half }) => Some((x, y, half)),
        _ => None,
    }
}

/// **Run the review.** `Err` says why nothing could be drawn.
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let folder = std::env::var("MERCS_RENDER_OUT")
        .map(std::path::PathBuf::from)
        .map_err(|_| "MERCS_RENDER_OUT names no folder".to_owned())?;
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let (chassis, ranges) = asked(&std::env::var("MERCS_VR_BOX_REVIEW").unwrap_or_default())
        .ok_or_else(|| {
            format!(
                "MERCS_VR_BOX_REVIEW names no chassis (CHASSIS[:m,m,...]); live here: {}",
                chassis_here(client).join(", ")
            )
        })?;
    let rules = rules(std::env::var("MERCS_VR_BOX_REVIEW_RULES").ok().as_deref());
    if rules.is_empty() {
        return Err("MERCS_VR_BOX_REVIEW_RULES names no rule".to_owned());
    }
    // `MERCS_VR_BOX_REVIEW_BEARING`: the target's bearing from the player,
    // degrees (0 by default: the player south of it, facing north).
    let bearing: f32 = std::env::var("MERCS_VR_BOX_REVIEW_BEARING")
        .ok()
        .and_then(|b| b.trim().parse().ok())
        .unwrap_or(0.0);
    let nav: Option<usize> = std::env::var("MERCS_VR_BOX_REVIEW_NAV")
        .ok()
        .and_then(|n| n.trim().parse().ok());
    let stand_in = std::env::var("MERCS_VR_BOX_REVIEW_LENS")
        .is_ok_and(|v| v.trim().eq_ignore_ascii_case("stand-in"));
    let tangents = if stand_in {
        let t = mercs_xr::session::frame_loop::STAND_IN_HALF_FOV_DEGREES
            .to_radians()
            .tan();
        Tangents {
            left: -t,
            right: t,
            down: -t,
            up: t,
        }
    } else {
        let (l, r, d, u) = FRAME_LEFT;
        Tangents::of_angles(l, r, d, u)
    };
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
    let extent = client.chassis_extent(handle);
    let desktop_size = crate::frame_size();
    let eye_size = (EYE_SIDE, EYE_SIDE);
    let mut desktop =
        Hardware::headless_filtered(desktop_size.0, desktop_size.1, TextureFilter::from_env())?;
    let mut headset =
        Hardware::headless_filtered(eye_size.0, eye_size.1, TextureFilter::from_env())?;
    let mut held_desktop = hold(client, &mut desktop);
    let mut held_headset = hold(client, &mut headset);
    let mut desktop_layer = Framebuffer::new(desktop_size.0, desktop_size.1);
    let mut headset_layer = Framebuffer::new(eye_size.0, eye_size.1);
    let idle = ActionState::default();
    let hud_degrees = crate::vr_hud_place::resolved().placement.size();
    let mut records = Vec::new();
    out.drawn = rules.iter().map(|r| (r.word(), Vec::new())).collect();
    for (n, &metres) in ranges.iter().enumerate() {
        let target = client.live_placement(index).0;
        let distance = metres * 100.0;
        // The target on `bearing` from the player (zero along +Z, growing
        // toward +X), the player facing it.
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
            // `MERCS_VR_BOX_REVIEW_NAV=<n>`: from that place, the player's
            // `n`th nav point held and faced instead (the nav marks' look).
            if let Some((nav, heading, _)) = nav.and_then(|n| crate::selftest_nav_point(runtime, n))
            {
                runtime.pilots[0].lock = Some(nav);
                runtime.pilots[0].mech.heading_degrees = heading;
            }
        };
        let middle = (span.0 + span.1) / 2.0;
        let tilt = |client: &mut Client| {
            if nav.is_some() {
                client.runtime.pilots[0].mech.torso_tilt_ramp.current = 0.0;
                client.runtime.pilots[0].mech.torso_pan_ramp.current = 0.0;
                return;
            }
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
        let range = ((at.x - eye.x).powi(2) + (at.z - eye.z).powi(2)).sqrt() / 100.0;
        let forward = placement.forward();
        // The desktop's frame.
        let desk_view = View::desktop(desktop_size, forward, client.fov_y(ViewMode::Cockpit));
        let desk_mvp = desk_view
            .lens
            .projection(mercs_render::camera::NEAR_PLANE, crate::VIEW_DISTANCE)
            .multiply(desk_view.view_matrix(eye));
        let desk_box = on_screen(client.target_screen(desk_mvp, desktop_size.0, desktop_size.1));
        client.resident_world = held_desktop.take();
        let drawn = compose_hardware(
            &mut desktop,
            client,
            ViewMode::Cockpit,
            None,
            &mut desktop_layer,
        )
        .and_then(|d| d.ok_or_else(|| "the device skipped the frame".to_owned()))
        .and_then(|_| desktop.read_back());
        held_desktop = client.resident_world.take();
        let desk_name = format!("{n:02}-{metres:04.0}m-desktop.png");
        out.frames += 1;
        match &drawn {
            Ok(frame) => out.written += usize::from(write(&folder.join(&desk_name), frame, None)),
            Err(e) => println!("vr box review: {desk_name} not drawn: {e}"),
        }
        let desk_focal =
            desktop_size.1 as f32 * 0.5 / (client.fov_y(ViewMode::Cockpit) * 0.5).tan();
        // The headset's eye: the frame's one view.
        let eye_view = View {
            rect: mercs_render::overlay::Rect::new(0, 0, eye_size.0 as i32, eye_size.1 as i32),
            lens: Lens::OffAxis(tangents),
            ..desk_view
        };
        let eye_mvp = eye_view
            .lens
            .projection(mercs_render::camera::NEAR_PLANE, crate::VIEW_DISTANCE)
            .multiply(eye_view.view_matrix(eye));
        let eye_box = on_screen(client.target_screen(eye_mvp, eye_size.0, eye_size.1));
        let eye_focal = eye_size.1 as f32 / (tangents.up - tangents.down);
        let mut rule_records = Vec::new();
        for (r, rule) in rules.iter().enumerate() {
            target_marks::set_override(Some(*rule));
            client.resident_world = held_headset.take();
            let drawn = compose_hardware_views(
                &mut headset,
                client,
                ViewMode::Cockpit,
                None,
                &mut headset_layer,
                Some(std::slice::from_ref(&eye_view)),
            )
            .and_then(|d| d.ok_or_else(|| "the device skipped the frame".to_owned()))
            .and_then(|_| headset.read_back());
            held_headset = client.resident_world.take();
            let name = format!("{n:02}-{metres:04.0}m-eye-{}.png", rule.word());
            out.frames += 1;
            match &drawn {
                Ok(frame) => out.written += usize::from(write(&folder.join(&name), frame, None)),
                Err(e) => println!("vr box review: {name} not drawn: {e}"),
            }
            let pen = rule.pen(eye_size.1, tangents.up - tangents.down, hud_degrees);
            let half = eye_box.map_or(0.0, |(_, _, h)| h as f32);
            let shown = half.clamp(BRACKETS_PX.0 * pen, BRACKETS_PX.1 * pen);
            let degrees = (shown / eye_focal).atan().to_degrees();
            out.drawn[r].1.push(degrees);
            rule_records.push(format!(
                "{{\"rule\":\"{}\",\"file\":\"{name}\",\"pen\":{pen:.4},\"of_desktop\":{:.4},\"drawn_half_px\":{shown:.1},\"drawn_half_deg\":{degrees:.3}}}",
                rule.word(),
                rule.of_desktop(eye_size.1, tangents.up - tangents.down, hud_degrees)
            ));
        }
        target_marks::set_override(None);
        let boxed = |b: Option<(i32, i32, i32)>| {
            b.map_or("null".to_owned(), |(x, y, h)| format!("[{x},{y},{h}]"))
        };
        let desk_shown = desk_box.map_or(0.0, |(_, _, h)| {
            (h as f32).clamp(BRACKETS_PX.0, BRACKETS_PX.1)
        });
        println!(
            "vr box review: {chassis} at {range:.0} m (asked {metres:.0}), extent {extent:.0}: desktop box {:?} (brackets {:.2} deg), eye box {:?}; {}",
            desk_box,
            (desk_shown / desk_focal).atan().to_degrees(),
            eye_box,
            out.drawn
                .iter()
                .map(|(w, d)| format!("{w} {:.2} deg", d.last().copied().unwrap_or(0.0)))
                .collect::<Vec<_>>()
                .join(", ")
        );
        records.push(format!(
            "{{\"n\":{n},\"metres\":{metres:.0},\"range\":{range:.1},\"extent\":{extent:.1},\"desktop\":{{\"file\":\"{desk_name}\",\"size\":[{},{}],\"focal\":{desk_focal:.2},\"box\":{},\"drawn_half_px\":{desk_shown:.1}}},\"eye\":{{\"size\":[{},{}],\"focal\":{eye_focal:.2},\"tangents\":[{:.5},{:.5},{:.5},{:.5}],\"box\":{},\"rules\":[{}]}}}}",
            desktop_size.0,
            desktop_size.1,
            boxed(desk_box),
            eye_size.0,
            eye_size.1,
            tangents.left,
            tangents.right,
            tangents.down,
            tangents.up,
            boxed(eye_box),
            rule_records.join(",")
        ));
        out.ranges += 1;
    }
    client.resident_world = held_desktop;
    drop(held_headset);
    std::fs::write(
        folder.join("boxes.json"),
        format!(
            "{{\"chassis\":\"{chassis}\",\"bearing\":{bearing},\"lens\":\"{}\",\"hud_degrees\":{hud_degrees},\"ranges\":[\n{}\n]}}\n",
            if stand_in { "stand-in" } else { "steam-frame-left" },
            records.join(",\n")
        ),
    )
    .map_err(|e| format!("boxes.json: {e}"))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_asks_and_rules_read() {
        assert_eq!(asked(""), None);
        assert_eq!(
            asked(" ishellbringer "),
            Some(("ISHELLBRINGER".to_owned(), DEFAULT_METRES.to_vec()))
        );
        assert_eq!(
            asked("crab:50, 2000"),
            Some(("CRAB".to_owned(), vec![50.0, 2000.0]))
        );
        assert_eq!(
            rules(None),
            vec![
                Scale::Eye,
                Scale::Desktop(1.4),
                Scale::Desktop(1.0),
                Scale::Hud
            ]
        );
        assert_eq!(
            rules(Some("hud, x ,0.6")),
            vec![Scale::Hud, Scale::Desktop(0.6)]
        );
    }
}
