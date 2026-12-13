//! **A Mech killed in mid-jump, its fire coming down with it** (wave 5,
//! V11; the owner's Q3 of stage 6: "yes, lets recover that for every
//! wreck."; [`mercs_sim::wreck_burn`]).
//!
//! `--probe wreck-fire-review <scene>` takes the scene's first AI Mech (not a
//! vehicle; `MERCS_WRECK_FIRE_CHASSIS` names one), puts
//! it 30 m over the ground rising at a jump's pace (`MERCS_WRECK_FIRE_LIFT`,
//! in units, 3,000), kills it there by its head as the head arm's draw does,
//! and writes a frame every `MERCS_WRECK_FIRE_EVERY` ticks (4) from the death
//! until a second after it is down (`fire-KKKK.png` in `MERCS_RENDER_OUT`),
//! from the ground 60 m off. Each frame's line gives the wreck's origin and
//! where its burn is. Under both builds' burn the fire follows the wreck
//! down; under `MERCS_WRECK_BURN=at-death` (this project's before, the
//! control) it stays in the air where the Mech died.
//!
//! **Past the burn's end** (ADR 0118): `MERCS_WRECK_FIRE_SECONDS=<s>` runs
//! on to `s` seconds after the death instead (the burn is 10 s; a fire
//! going out leaves smoke for about 9 more), writing frames only from
//! `MERCS_WRECK_FIRE_FROM` seconds (0); with `MERCS_WRECK_FIRE=shrink`
//! for the fire as before, its control. `MERCS_WRECK_FIRE_TIMED=1` with
//! `MERCS_SELFTEST_PROFILE=1` composes the same frames unwritten and prints
//! the GPU's timers' rows over them, for the fire's cost.
//!
//! **Not one of the probes `all` runs**: it writes pictures and moves the
//! player and the Mech.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::device::PlumeKind;
use mercs_sim::damage::BodyLocation;
use mercs_sim::movement::Vector3;

use super::helicopter_review::{Pictures, aim, stand};
use crate::Client;

/// What the review saw.
#[derive(Debug, Default)]
pub struct Outcome {
    pub chassis: String,
    pub rule: Option<mercs_sim::wreck_burn::WreckBurn>,
    /// The burn's height over the wreck's origin at the death and once down.
    pub burn_over_origin_at_death: Option<f32>,
    pub burn_over_origin_down: Option<f32>,
    /// How far the wreck and its burn came down.
    pub wreck_drop: f32,
    pub burn_drop: f32,
    /// Ticks from the death to the wreck down (supported or apart).
    pub down: Option<u32>,
    pub written: usize,
}

fn lever(name: &str, default: f32) -> f32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(default)
}

/// **Run the review.**
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let slot = (0..client.runtime.ai.len())
        .find(|slot| {
            let mech = &client.runtime.ai[*slot].mech;
            let named = client
                .actor_chassis
                .get(client.runtime.ai[*slot].actor_index)
                .is_some_and(|name| {
                    std::env::var("MERCS_WRECK_FIRE_CHASSIS")
                        .ok()
                        .is_none_or(|wanted| name.eq_ignore_ascii_case(wanted.trim()))
                });
            mech.is_mech()
                && !mech.is_shared_family_vehicle()
                && !mech.flies()
                && !mech.destroyed
                && named
        })
        .ok_or("no AI Mech in this mission")?;
    let actor = client.runtime.ai[slot].actor_index;
    let mut out = Outcome {
        chassis: client.actor_chassis.get(actor).cloned().unwrap_or_default(),
        rule: Some(client.runtime.wreck_burn),
        ..Outcome::default()
    };
    let lift = lever("MERCS_WRECK_FIRE_LIFT", 3_000.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let every = lever("MERCS_WRECK_FIRE_EVERY", 4.0).max(1.0) as u32;
    // Past the burn's end: how long after the death, and frames from when.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let until = std::env::var("MERCS_WRECK_FIRE_SECONDS")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .map(|s| (s.max(0.0) * 181.0).round() as u32);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let from = (lever("MERCS_WRECK_FIRE_FROM", 0.0).max(0.0) * 181.0).round() as u32;
    // `MERCS_WRECK_FIRE_TIMED=1` (with `MERCS_SELFTEST_PROFILE=1`): the
    // frames composed and timed by the GPU's timers, written nowhere.
    let timed = std::env::var("MERCS_WRECK_FIRE_TIMED").is_ok_and(|v| v.trim() == "1");
    let mut composed = Vec::new();
    let mut pictures = Pictures::new(client)?;
    let idle = ActionState::default();
    let head = BodyLocation::Head as usize;
    let at = client.runtime.ai[slot].mech.position;
    let start = client.runtime.pilots[0].mech.position;
    let bearing = (start.x - at.x).atan2(start.z - at.z);
    let eye = (
        at.x + bearing.sin() * 6_000.0,
        at.z + bearing.cos() * 6_000.0,
    );
    let target = Vector3 {
        y: at.y + lift * 0.5,
        ..at
    };
    let burn = |client: &Client| {
        let handle = client.runtime.actor_handles.get(actor).copied().flatten()?;
        client
            .runtime
            .effects
            .wrecks()
            .iter()
            .find(|w| w.of == Some(u32::from(handle.0)))
            .map(|w| w.position)
    };
    // In mid-jump: lifted, rising, unsupported.
    {
        let mech = &mut client.runtime.ai[slot].mech;
        mech.position.y += lift;
        mech.integrated_position = mech.position;
        mech.motion_y.position = mech.position.y;
        mech.motion_y.velocity = 3.0;
        mech.supported = false;
    }
    client.runtime.open_damage_gate();
    let mut ticks = 0;
    while !client.runtime.ai[slot].mech.destroyed {
        ticks += 1;
        if ticks > 400 {
            pictures.give_back(client);
            return Err("no head kill in 400 ticks".to_owned());
        }
        let section = &mut client.runtime.ai[slot].mech.sections[head];
        section.internal = 0.0;
        section.front_armor = 0.0;
        section.rear_armor = 0.0;
        stand(client, eye.0, eye.1, target);
        aim(client, target);
        client.step(&idle);
        client.leave_cockpit_due();
    }
    let origin_then = client.runtime.ai[slot].mech.classic_origin();
    let burn_then = burn(client);
    out.burn_over_origin_at_death = burn_then.map(|b| b.y - origin_then.y);
    println!(
        "wreck fire review: {} killed after {ticks} ticks, {:.0} up, origin {origin_then:?}, burn {burn_then:?}; wreck burn {:?}",
        out.chassis,
        client.runtime.ai[slot].mech.position.y - at.y,
        out.rule
    );
    let mut tick = 0_u32;
    loop {
        let mech = &client.runtime.ai[slot].mech;
        if tick % every == 0 && tick >= from {
            let origin = mech.classic_origin();
            // The wrecks' fires drawn, and how many are going out.
            let (_, plumes) = client.debris.plumes([0.0; 3]);
            let fires = plumes
                .iter()
                .filter(|p| {
                    p.width >= 800.0 && matches!(p.kind, PlumeKind::Fire | PlumeKind::FireOut(_))
                })
                .count();
            let out_fires = plumes
                .iter()
                .filter(|p| matches!(p.kind, PlumeKind::FireOut(_)))
                .count();
            if !timed {
                println!(
                    "wreck fire review: tick {tick}: origin y {:.0}, supported {}, apart {}, burn {:?}, fires at a wreck's size {fires} ({out_fires} going out)",
                    origin.y,
                    mech.supported,
                    mech.scattered,
                    burn(client).map(|b| (b.x.round(), b.y.round(), b.z.round()))
                );
            }
            stand(client, eye.0, eye.1, target);
            aim(client, target);
            if timed {
                if let Some(t) = pictures.timed(client) {
                    composed.push(t);
                }
                pictures.timer_frame();
            } else {
                out.written += pictures.take(client, &format!("fire-{tick:04}.png"));
            }
        }
        let ended = match until {
            Some(until) => tick >= until,
            None => out.down.is_some_and(|d| tick > d + 181) || tick > 2_000,
        };
        if ended {
            break;
        }
        stand(client, eye.0, eye.1, target);
        aim(client, target);
        client.step(&idle);
        client.leave_cockpit_due();
        tick += 1;
        let mech = &client.runtime.ai[slot].mech;
        if out.down.is_none() && (mech.supported || mech.scattered) {
            out.down = Some(tick);
            let origin = mech.classic_origin();
            out.burn_over_origin_down = burn(client).map(|b| b.y - origin.y);
            out.wreck_drop = origin_then.y - origin.y;
            out.burn_drop = burn_then
                .zip(burn(client))
                .map_or(0.0, |(then, now)| then.y - now.y);
            println!("wreck fire review: tick {tick}: down");
        }
    }
    if timed {
        #[allow(clippy::cast_precision_loss)]
        let n = composed.len().max(1) as f64;
        println!(
            "wreck fire review: {} frames timed, composed {:.3} ms, device {:.3} ms (means)",
            composed.len(),
            composed.iter().map(|t| t.0).sum::<f64>() / n,
            composed.iter().map(|t| t.1).sum::<f64>() / n
        );
        for line in pictures.timer_report() {
            println!("wreck fire review: gpu {line}");
        }
    }
    pictures.give_back(client);
    Ok(out)
}
