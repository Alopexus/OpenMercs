//! **The cockpit's recoil, as pictures** (`recoil`, ADR 0228):
//! `--probe recoil-review <scene> --mech <name>` stands the player in its
//! cockpit, the Enhanced HUD over it, and writes the seat's view into
//! `MERCS_RENDER_OUT` (a fresh folder) with kicks held into their play
//! ([`crate::recoil::held`]):
//!
//! - `rest.png`, no kick;
//! - `<record>-peak-s<strength>.png` for each record of
//!   `MERCS_RECOIL_REVIEW_RECORDS` (`AC20,PPC,GAUSS,LRM20`) at its class's
//!   peak (the end of its rise), at each strength of
//!   `MERCS_RECOIL_REVIEW_STRENGTHS` (`0.5,1,2`);
//! - `strip-<record>-<ms>.png`, the first record at strength 1 every
//!   `MERCS_RECOIL_REVIEW_STEP_MS` (33, every second frame at 60 Hz) up to
//!   `MERCS_RECOIL_REVIEW_SPAN_MS` (400), from its first projectile: a
//!   launcher's whole cycle as the simulation lets its missiles go, each
//!   one's tube ripple with it ([`crate::recoil::play`]).
//!
//! The census's lines give each record's class and ripple, and the
//! loadout's lines the Mech's own weapons.
//!
//! **The strength is held to the flight's rule**: times
//! [`crate::recoil::in_force`] at strength 1, so a Classic run's kicks are
//! all still and its pictures the rest's (the control).
//!
//! **The reticle is the instrument**: each picture's line gives the
//! reticle's pixel (the simulation's aim projected through the drawn,
//! kicked camera, `Client::reticle`), how far it stands off the frame's
//! middle, and where a point straight down the camera's unkicked forward
//! lands: where the crosshair would be if it stayed at the middle, the
//! aim it would miss. Presentation only: nothing here is flown.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::{self, ViewMode};
use mercs_render::math::Vec3;
use mercs_render::raster::Framebuffer;

use super::target_review::{hold, write};
use crate::hardware::{Hardware, TextureFilter};
use crate::{Client, compose_hardware, enhanced_hud, project, recoil, views};

/// What the review wrote.
#[derive(Debug, Default)]
pub struct Outcome {
    pub asked: usize,
    pub written: usize,
    /// Pictures whose kick was not still, and of them the ones that differ
    /// from the rest's picture.
    pub kicked: usize,
    pub differing: usize,
    /// Kicked pictures whose reticle stood off the frame's middle (of those
    /// pitched up a tenth of a degree or more, a pixel and more).
    pub reticle_moved: usize,
    pub pitched: usize,
    /// Pictures whose reticle stood within a pixel of where the unkicked
    /// camera's middle, the aim, landed.
    pub on_aim: usize,
}

fn list(name: &str, default: &str) -> Vec<String> {
    std::env::var(name)
        .unwrap_or_else(|_| default.to_owned())
        .split(',')
        .map(|w| w.trim().to_owned())
        .filter(|w| !w.is_empty())
        .collect()
}

fn number(name: &str, default: u32) -> u32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(default)
}

/// **Run the review.** `Err` says why nothing could be drawn.
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let folder = std::env::var("MERCS_RENDER_OUT")
        .map(std::path::PathBuf::from)
        .map_err(|_| "MERCS_RENDER_OUT names no folder".to_owned())?;
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    // **The census**: every record and the class it kicks with.
    for (index, name, class, ripple) in recoil::census() {
        println!(
            "recoil review: census {index:>2} {name:<8} {}",
            recoil::census_words(class, ripple)
        );
    }
    // The Mech's own loadout, as the review stands it.
    for (slot, weapon) in client.sim.runtime.pilots[0].mech.slots.iter().enumerate() {
        let name = weapon
            .mount
            .catalog_index
            .and_then(mercs_sim::weapon_catalog::entry_at)
            .map_or("?", |entry| entry.name);
        println!(
            "recoil review: loadout slot {slot:>2} {name:<8} at {:?}",
            weapon.mount.location
        );
    }
    let records = list("MERCS_RECOIL_REVIEW_RECORDS", "AC20,PPC,GAUSS,LRM20");
    let strengths: Vec<f32> = list("MERCS_RECOIL_REVIEW_STRENGTHS", "0.5,1,2")
        .iter()
        .filter_map(|w| w.parse().ok())
        .collect();
    let step_ms = number("MERCS_RECOIL_REVIEW_STEP_MS", 33).max(1);
    let span_ms = number("MERCS_RECOIL_REVIEW_SPAN_MS", 400);
    // The flight's rule: none in Classic.
    let rule = recoil::in_force(enhanced_hud::enabled(), false, false, 1.0);
    println!(
        "recoil review: the Enhanced HUD {}, the rule's factor {rule}",
        if enhanced_hud::enabled() { "on" } else { "off" }
    );

    // A few idle steps in the cockpit, so the view and its instruments
    // settle where the player stands.
    let idle = ActionState::default();
    client.sim.runtime.pilots[0].cockpit_view = true;
    for _ in 0..30 {
        client.step(&idle);
        client.leave_cockpit_due();
    }

    let size = crate::frame_size();
    let mut device = Hardware::headless_filtered(size.0, size.1, TextureFilter::from_env())?;
    let mut world = hold(client, &mut device);
    let mut layer = Framebuffer::new(size.0, size.1);
    let mut out = Outcome::default();
    let mut rest: Option<Vec<u8>> = None;

    // The cases: the rest, each record's peak at each strength, the strip.
    let mut cases: Vec<(String, Option<(String, f32)>)> = vec![("rest".to_owned(), None)];
    for record in &records {
        let Some((Some(class), _, _)) = recoil::held(&format!("{record},0"), 1.0) else {
            println!("recoil review: {record} does not kick");
            continue;
        };
        let peak_ms = (class.shape().rise_seconds * 1000.0).round();
        for &s in &strengths {
            cases.push((
                format!("{record}-peak-s{s}"),
                Some((format!("{record},{peak_ms}"), s)),
            ));
        }
    }
    if let Some(first) = records.first() {
        let mut ms = 0;
        while ms <= span_ms {
            cases.push((
                format!("strip-{first}-{ms:04}ms"),
                Some((format!("{first},{ms}"), 1.0)),
            ));
            ms += step_ms;
        }
    }

    let (w, h) = size;
    let middle = (w as i32 / 2, h as i32 / 2);
    // Drawn once unseen, so what a first view waits for has arrived.
    client.held_recoil = None;
    client.resident_world = world.take();
    let _ = compose_hardware(&mut device, client, ViewMode::Cockpit, None, &mut layer);
    world = client.resident_world.take();
    for (name, held) in cases {
        let kick = held
            .as_ref()
            .and_then(|(word, s)| recoil::held(word, s * rule))
            .map(|(_, _, kick)| kick)
            .unwrap_or_default();
        client.held_recoil = Some(kick);
        client.resident_world = world.take();
        let drawn = compose_hardware(&mut device, client, ViewMode::Cockpit, None, &mut layer)
            .and_then(|d| d.ok_or_else(|| "the device skipped the frame".to_owned()))
            .and_then(|_| device.read_back());
        world = client.resident_world.take();
        out.asked += 1;
        // The reticle as the HUD placed it, through the camera drawn.
        let placement = client.placement(ViewMode::Cockpit);
        let view = views::View {
            up: placement.up(),
            ..views::View::desktop(size, placement.forward(), client.fov_y(ViewMode::Cockpit))
        };
        let mvp = view
            .lens
            .projection(camera::NEAR_PLANE, crate::VIEW_DISTANCE)
            .multiply(view.view_matrix(placement.eye));
        let reticle = client.reticle(mvp, w, h);
        // Where the unkicked camera's middle lands in the kicked frame.
        let still = client.placement_recoiled(ViewMode::Cockpit, false);
        let far = 100_000.0;
        let ahead = Vec3::new(
            still.eye.x + still.forward().x * far,
            still.eye.y + still.forward().y * far,
            still.eye.z + still.forward().z * far,
        );
        let unkicked_middle = project(mvp, ahead, w, h);
        let off = reticle.map(|(x, y)| (x - middle.0, y - middle.1));
        out.on_aim += usize::from(matches!(
            (reticle, unkicked_middle),
            (Some(r), Some(m)) if (r.0 - m.0).abs() <= 1 && (r.1 - m.1).abs() <= 1
        ));
        let mut line = format!(
            "recoil review: {name}: kick {kick:?}; reticle {reticle:?}, {off:?} off the middle; the unkicked middle at {unkicked_middle:?}"
        );
        match &drawn {
            Ok(frame) => {
                if write(&folder.join(format!("{name}.png")), frame, None) {
                    out.written += 1;
                }
                let rgb: Vec<u8> = frame
                    .colour
                    .iter()
                    .flat_map(|p| [p[0], p[1], p[2]])
                    .collect();
                if held.is_none() {
                    rest = Some(rgb);
                } else if !kick.is_still() {
                    out.kicked += 1;
                    let differ = rest.as_ref().map_or(0, |r| {
                        r.chunks(3)
                            .zip(rgb.chunks(3))
                            .filter(|(a, b)| a != b)
                            .count()
                    });
                    line += &format!("; {differ} pixels differ from the rest");
                    out.differing += usize::from(differ > 0);
                    if kick.pitch_up >= 0.1 {
                        out.pitched += 1;
                        out.reticle_moved += usize::from(off.is_some_and(|o| o != (0, 0)));
                    }
                } else {
                    let same = rest.as_ref().is_some_and(|r| *r == rgb);
                    line += &format!("; still, the rest's picture to the pixel: {same}");
                }
            }
            Err(e) => line += &format!(" (not drawn: {e})"),
        }
        println!("{line}");
    }
    client.held_recoil = None;
    client.resident_world = world;
    Ok(out)
}
