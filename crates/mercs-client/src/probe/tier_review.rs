//! **A Mech on a roof tier, as pictures** (round twelve; ADR 0173
//! amended: the tiers drawn whenever they are solid).
//!
//! `--probe tier-review <scene>`, on a city scene whose rules raise the
//! roofs' tiers (RULE 82, Enhanced's column: bet1scn1 to bet5scn1), stands
//! the player's Mech on the top of a raised tier near its start, steps two
//! seconds, and writes the chase frame into `MERCS_RENDER_OUT` (a fresh
//! folder) twice: as the flight draws it (`chase-drawn.png`), and with the
//! dressing set aside (`chase-undrawn.png`), the control: what a flight
//! that stood the tiers solid and drew none showed, a Mech standing on
//! nothing. Fly it with the World dressing off (`MERCS_DRESSING=off`: the
//! tiers alone) and on. The tier is the nearest of the larger kinds, those
//! whose reach is at least [`LEAST_REACH`];
//! `MERCS_TIER_REVIEW_PICK=<k>` takes the k-th nearest instead (from 0).
//!
//! **Not one of the probes `all` runs**: it writes pictures, and it moves
//! the player.

use mercs_app::input::ActionState;
use mercs_render::camera::ViewMode;
use mercs_render::raster::Framebuffer;

use super::target_review::{hold, write};
use crate::hardware::{Hardware, TextureFilter};
use crate::{Client, compose_hardware};

/// The least reach about its foot a tier stood on has, world units: the
/// setbacks and the larger rooms and plinths, where a Mech's feet fit.
pub const LEAST_REACH: f64 = 800.0;

/// How long the Mech stands on the tier before the frames, ticks: two
/// seconds.
const STAND_TICKS: usize = 362;

/// What the review found.
#[derive(Debug, Default)]
pub struct Outcome {
    /// The tiers the dressing draws, and whether it draws them alone (the
    /// World dressing off).
    pub tiers: usize,
    pub alone: bool,
    /// The tier's foot on its roof, the top its model is drawn to, and the
    /// top the simulation stands on there, world units.
    pub foot: [f64; 3],
    pub drawn_top: f64,
    pub solid_top: f32,
    /// Where the Mech's feet stand after [`STAND_TICKS`].
    pub stood: f32,
    /// The pixels the drawn frame and the control's differ by.
    pub differ: usize,
    pub written: usize,
}

fn pick() -> usize {
    std::env::var("MERCS_TIER_REVIEW_PICK")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0)
}

/// The pixels whose colour differs by more than a few levels in a channel.
fn differing(a: &Framebuffer, b: &Framebuffer) -> usize {
    a.colour
        .iter()
        .zip(&b.colour)
        .filter(|(p, q)| (0..3).any(|k| p[k].abs_diff(q[k]) > 8))
        .count()
}

/// **Stand the Mech on a tier and draw it**, with and without the dressing.
///
/// # Errors
///
/// No folder, no tier drawn, or a frame the device would not draw.
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let folder = std::env::var("MERCS_RENDER_OUT")
        .map(std::path::PathBuf::from)
        .map_err(|_| "MERCS_RENDER_OUT names no folder".to_owned())?;
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let dressing = client
        .dressing
        .as_ref()
        .ok_or("no dressing: this flight draws no roof tiers")?;
    let tiers = dressing.tiers_drawn();
    let alone = !dressing.breaks();
    if tiers.is_empty() {
        return Err("no roof tier is drawn".to_owned());
    }
    let me = client.runtime.pilots[0].mech.position;
    let distance = |at: &[f64; 3]| (at[0] - f64::from(me.x)).hypot(at[2] - f64::from(me.z));
    let mut larger: Vec<&([f64; 3], f64, f64)> =
        tiers.iter().filter(|t| t.2 >= LEAST_REACH).collect();
    larger.sort_by(|a, b| distance(&a.0).total_cmp(&distance(&b.0)));
    let &&(foot, height, reach) = larger
        .get(pick())
        .ok_or_else(|| format!("no {}th larger tier of {}", pick(), larger.len()))?;
    #[allow(clippy::cast_possible_truncation)]
    let (x, z) = (foot[0] as f32, foot[2] as f32);
    #[allow(clippy::cast_possible_truncation)]
    let solid_top = client
        .runtime
        .support
        .height_below(x, z, (foot[1] + height) as f32 + 2_000.0);
    println!(
        "tier review: {} tiers drawn ({}); the {}th larger of {} at ({:.0}, {:.0}, {:.0}), {:.0} from the start, reach {reach:.0}, drawn to {:.0}, solid to {solid_top:.0}",
        tiers.len(),
        if alone { "alone" } else { "with the dressing" },
        pick(),
        larger.len(),
        foot[0],
        foot[1],
        foot[2],
        distance(&foot),
        foot[1] + height,
    );
    // Stood on its top, facing the start, at rest.
    let at = mercs_sim::movement::Vector3 { x, y: solid_top, z };
    let runtime = &mut client.runtime;
    runtime.pilots[0].mech.position = at;
    runtime.pilots[0].mech.integrated_position = at;
    runtime.pilots[0].previous_position = at;
    runtime.pilots[0].mech.heading_degrees = (me.x - at.x).atan2(me.z - at.z).to_degrees();
    runtime.pilots[0].mech.motion_x.velocity = 0.0;
    runtime.pilots[0].mech.motion_y.velocity = 0.0;
    runtime.pilots[0].mech.motion_z.velocity = 0.0;
    let idle = ActionState::default();
    for _ in 0..STAND_TICKS {
        client.step(&idle);
        client.leave_cockpit_due();
    }
    let stood = client.runtime.pilots[0].mech.position.y;
    println!(
        "tier review: after {STAND_TICKS} ticks the Mech's feet at {stood:.0} (the tier's top {solid_top:.0}, its roof {:.0})",
        foot[1]
    );

    let size = crate::frame_size();
    let mut device = Hardware::headless_filtered(size.0, size.1, TextureFilter::from_env())?;
    let mut world = hold(client, &mut device);
    let mut layer = Framebuffer::new(size.0, size.1);
    client.hud_off = true;
    let mut frame = |client: &mut Client| -> Result<Framebuffer, String> {
        client.resident_world = world.take();
        let drawn = compose_hardware(&mut device, client, ViewMode::Chase, None, &mut layer)
            .and_then(|d| d.ok_or_else(|| "the device skipped the frame".to_owned()))
            .and_then(|_| device.read_back());
        world = client.resident_world.take();
        drawn
    };
    let drawn = frame(client)?;
    // The control: the same frame with the dressing set aside.
    let dressing = client.dressing.take();
    let undrawn = frame(client);
    client.dressing = dressing;
    let undrawn = undrawn?;
    client.resident_world = world;
    let mut out = Outcome {
        tiers: tiers.len(),
        alone,
        foot,
        drawn_top: foot[1] + height,
        solid_top,
        stood,
        differ: differing(&drawn, &undrawn),
        written: 0,
    };
    for (name, picture) in [("chase-drawn", &drawn), ("chase-undrawn", &undrawn)] {
        out.written += usize::from(write(&folder.join(format!("{name}.png")), picture, None));
    }
    println!(
        "tier review: the frames differ by {} pixels with the dressing set aside; {} written into {}",
        out.differ,
        out.written,
        folder.display()
    );
    Ok(out)
}
