//! **A helicopter's rotor, watched as it turns** (wave 5, V11; the owner's
//! note 1 of stage 6; [`crate::rotor`]).
//!
//! `--probe rotor-review <scene>` takes the scene's first actor whose chassis
//! carries a rotor (class 2 faces; `bet1scn1`'s `AIRCRFTA`) and holds it on
//! its post, then writes frame sequences of its rotor to `MERCS_RENDER_OUT`:
//! - `below-KKK.png`: from the ground 60 m off, aimed at the top of its
//!   model, as a pilot sees a helicopter overhead;
//! - `above-KKK.png`: with the player's eye held 25 m over the top of the
//!   model and 50 m off (the player held there each tick; a posed view, not
//!   a place a Mech can stand), aimed at it, so the disc is seen from above;
//! - `wreck-KKK.png`: the same from above after a head kill, the wreck held
//!   on its post (a spun rotor's blades stand still on a wreck).
//!
//! A frame every `MERCS_ROTOR_REVIEW_EVERY` ticks (3), `MERCS_ROTOR_REVIEW_FRAMES`
//! frames a view (30); `MERCS_ROTOR_REVIEW_VIEWS` names the views to write
//! (`below,above,wreck`; `wreck` alone films a kill and its spin-down, V12). Each frame's line gives the tick and the registry
//! clock's frame for the rotor's channel. **Not one of the probes `all`
//! runs**: it writes pictures and moves the player.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_sim::damage::BodyLocation;
use mercs_sim::movement::Vector3;

use super::helicopter_review::{Pictures, aim};
use crate::Client;

/// The rotor's registry id on every shipped disc (`0x2447`'s channel).
const ROTOR_ID: u16 = 0x147;

/// What the review wrote.
#[derive(Debug, Default)]
pub struct Outcome {
    pub chassis: String,
    pub look: Option<mercs_campaign::ruleset::Rotor>,
    pub written: usize,
    /// The registry frames the clock showed over the sequences, in order.
    pub frames_seen: Vec<usize>,
}

/// The number a lever names, if any.
fn lever(name: &str, default: u32) -> u32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .filter(|n| *n > 0)
        .unwrap_or(default)
}

/// Hold the player at `at` (its eye wherever that puts it), at rest, facing
/// `toward`, whole: [`super::helicopter_review::stand`] without the ground.
pub(super) fn hold_player(client: &mut Client, at: Vector3, toward: Vector3) {
    let runtime = &mut client.runtime;
    if !runtime.pilots[0].mech.destroyed {
        runtime.pilots[0].mech.sections = runtime.pilots[0].mech.undamaged;
    }
    runtime.pilots[0].mech.position = at;
    runtime.pilots[0].mech.integrated_position = at;
    runtime.pilots[0].previous_position = at;
    runtime.pilots[0].mech.heading_degrees = (toward.x - at.x).atan2(toward.z - at.z).to_degrees();
    runtime.pilots[0].mech.motion_x.velocity = 0.0;
    runtime.pilots[0].mech.motion_y.velocity = 0.0;
    runtime.pilots[0].mech.motion_z.velocity = 0.0;
    runtime.pilots[0].cockpit_view = true;
}

/// Hold the craft at `slot` on `post`, at rest.
fn hold_craft(client: &mut Client, slot: usize, post: Vector3) {
    let mech = &mut client.runtime.ai[slot].mech;
    mech.position = post;
    mech.integrated_position = post;
    mech.motion_x.velocity = 0.0;
    mech.motion_y.velocity = 0.0;
    mech.motion_z.velocity = 0.0;
}

/// **Run the review.**
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let slot = (0..client.runtime.ai.len())
        .find(|slot| {
            let actor = client.sim.runtime.ai[*slot].actor_index;
            client
                .actor_chassis
                .get(actor)
                .is_some_and(|name| client.rotors.carries(name))
                && !client.sim.runtime.ai[*slot].mech.destroyed
        })
        .ok_or("no actor with a rotor in this mission")?;
    let actor = client.sim.runtime.ai[slot].actor_index;
    let chassis = client.actor_chassis[actor].clone();
    let top = client.models.get(&chassis).map_or(0.0, |model| model.max_y);
    let mut out = Outcome {
        chassis: chassis.clone(),
        look: client.rotors.look(),
        ..Outcome::default()
    };
    let every = lever("MERCS_ROTOR_REVIEW_EVERY", 3);
    let frames = lever("MERCS_ROTOR_REVIEW_FRAMES", 30);
    println!(
        "rotor review: actor {actor} {chassis}, model top {top:.0}, look {:?}, a frame every {every} ticks, {frames} a view; the registry's 0x147: {:?}",
        out.look,
        client.effect_animation.clock().state(ROTOR_ID)
    );
    let post = client.sim.runtime.ai[slot].mech.position;
    let target = Vector3 {
        y: post.y + top,
        ..post
    };
    let start = client.sim.runtime.pilots[0].mech.position;
    let bearing = (start.x - post.x).atan2(start.z - post.z);
    let off = |distance: f32| {
        (
            post.x + bearing.sin() * distance,
            post.z + bearing.cos() * distance,
        )
    };
    let mut pictures = Pictures::new(client)?;
    let idle = ActionState::default();
    let head = BodyLocation::Head as usize;
    let views: Vec<String> = std::env::var("MERCS_ROTOR_REVIEW_VIEWS")
        .ok()
        .map(|v| {
            v.split(',')
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_else(|| vec!["below".into(), "above".into(), "wreck".into()]);
    for view in ["below", "above", "wreck"] {
        if !views.iter().any(|v| v == view) {
            continue;
        }
        if view == "wreck" {
            // **A head kill**, as the flyer fall review takes it, the wreck
            // held on its post.
            client.sim.runtime.open_damage_gate();
            let mut ticks = 0;
            while !client.sim.runtime.ai[slot].mech.destroyed {
                ticks += 1;
                if ticks > 4_000 {
                    break;
                }
                let section = &mut client.sim.runtime.ai[slot].mech.sections[head];
                section.internal = 0.0;
                section.front_armor = 0.0;
                section.rear_armor = 0.0;
                hold_craft(client, slot, post);
                client.step(&idle);
                client.leave_cockpit_due();
            }
            println!(
                "rotor review: killed after {ticks} ticks, drawn as {:?}, latched dead at tick {:?}, spin-down {} ticks",
                client.drawn_chassis(actor),
                client.rotors.death_of(actor),
                client.rotors.spin_down()
            );
        }
        let eye_at = |client: &Client| match view {
            "below" => {
                let (x, z) = off(6_000.0);
                Vector3 {
                    x,
                    y: client.sim.runtime.support.height_below(x, z, 1.0e6),
                    z,
                }
            }
            _ => {
                let (x, z) = off(5_000.0);
                Vector3 {
                    x,
                    y: target.y + 2_500.0,
                    z,
                }
            }
        };
        let mut eye = eye_at(client);
        // Raised, the eye sits the Mech's height over its position: take it
        // back off, once, from where the camera puts it.
        if view != "below" {
            hold_player(client, eye, target);
            let lift = client
                .placement(mercs_render::camera::ViewMode::Cockpit)
                .eye
                .y
                - eye.y;
            eye.y -= lift;
        }
        for k in 0..frames {
            for _ in 0..every {
                hold_craft(client, slot, post);
                hold_player(client, eye, target);
                aim(client, target);
                client.step(&idle);
                client.leave_cockpit_due();
            }
            // **The registry pass, after the steps**, as the window's frame
            // runs it: a probe steps the client alone, which leaves the clock.
            client.effect_animation.update(
                &client.sim.runtime.effects,
                &client.effects,
                client.sim.runtime.tick,
            );
            hold_craft(client, slot, post);
            hold_player(client, eye, target);
            aim(client, target);
            let frame = client.effect_animation.clock().shown_frame(ROTOR_ID);
            if let Some(frame) = frame {
                out.frames_seen.push(frame);
            }
            println!(
                "rotor review: {view} {k:03}: tick {}, registry frame {frame:?}",
                client.sim.runtime.tick
            );
            out.written += pictures.take(client, &format!("{view}-{k:03}.png"));
        }
    }
    pictures.give_back(client);
    Ok(out)
}
