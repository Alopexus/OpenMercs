//! **A flyer killed in the air by its head, watched from the ground as it
//! falls and comes apart** (wave 5, V10; ADR 0057, a placeholder; the
//! owner's Q14 of stage 5, option (a); [`mercs_sim::flyer_wrecks`]).
//!
//! `--probe flyer-fall-review <scene>` takes the scene's first flyer drawn
//! clear of the ground (`bet1scn1`'s `AIRCRFTA`), or the first of the chassis
//! `MERCS_FLYER_FALL_CHASSIS` names, or of the raw class
//! `MERCS_FLYER_FALL_CLASS` names (2 on `buz1scn1`, 8 on `out2scn1`). It stands
//! the player on the ground off the craft, far enough to see the whole fall
//! (150 m, or three times the craft's height), aimed a fifth of the way up
//! it, takes the craft's head to zero each tick until the head arm's draw
//! kills it where it flies, and writes a frame every
//! `MERCS_FLYER_FALL_EVERY` ticks (20) from the death until two seconds after
//! the wreck comes apart or six thousand ticks (`fall-KKKK.png` in
//! `MERCS_RENDER_OUT`), the camera held still (or, with
//! `MERCS_FLYER_FALL_FOLLOW=1`, two and a half times the wreck's height off
//! as it falls, 300 m at the least, turned to follow it down: for a 2 km
//! fall). Each frame's line gives the
//! wreck's drawn lowest point over the ground, its vertical speed, whether it
//! is supported or has come apart, and where its burn is.
//!
//! `MERCS_FLYER_FALL_ENGINE=1` shoots an engine out in place of the head
//! (`RULE` 153, ADR 0325): under Enhanced the craft falls alive and is
//! destroyed where it lands. `MERCS_ENGINE_LOSS=hovers` is its control.
//!
//! **Not one of the probes `all` runs**: it writes pictures and moves the
//! player. `MERCS_FLYER_WRECKS=hover` is the control (it hovers where it died,
//! as both original builds leave it).

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_sim::damage::BodyLocation;
use mercs_sim::movement::Vector3;

use super::helicopter_review::{Pictures, aim, stand};
use crate::Client;

/// What the review saw.
#[derive(Debug, Default)]
pub struct Outcome {
    pub chassis: String,
    pub class: i32,
    /// Whether an engine was shot out, in place of the head.
    pub engine: bool,
    /// Ticks the head took to kill it.
    pub kill_ticks: u32,
    /// Its drawn wreck's lowest point over the ground when it died.
    pub height: f32,
    /// Ticks from the death to its landing and to its coming apart.
    pub landed: Option<u32>,
    pub scattered: Option<u32>,
    /// Its vertical speed on the tick before it landed.
    pub impact: f32,
    /// Its drawn wreck's lowest point over the ground at the end.
    pub rest_height: f32,
    /// How far its burn came down.
    pub burn_drop: f32,
    /// Whether it was still burning on the tick it landed or came apart
    /// (V11: under `WreckBurn::Follows` a falling flyer burns until it
    /// lands), and the tick its burn went out, stepped on without pictures
    /// after the frames until it does (2,400 ticks at the most).
    pub burning_when_down: Option<bool>,
    pub burn_out: Option<u32>,
    pub written: usize,
}

/// The integer a lever names, if any.
fn lever(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// **Run the review.**
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let head = BodyLocation::Head as usize;
    let chassis_of = |client: &Client, slot: usize| {
        client
            .actor_chassis
            .get(client.runtime.ai[slot].actor_index)
            .cloned()
            .unwrap_or_default()
    };
    let named = lever("MERCS_FLYER_FALL_CHASSIS");
    let class: Option<i32> = lever("MERCS_FLYER_FALL_CLASS").and_then(|v| v.trim().parse().ok());
    let slot = (0..client.runtime.ai.len())
        .find(|slot| {
            let mech = &client.runtime.ai[*slot].mech;
            mech.flies()
                && !mech.destroyed
                && named
                    .as_ref()
                    .is_none_or(|n| chassis_of(client, *slot).eq_ignore_ascii_case(n))
                && class.is_none_or(|c| mech.spec.actor_class == c)
        })
        .ok_or("no such flyer in this mission")?;
    let mut out = Outcome {
        chassis: chassis_of(client, slot),
        class: client.runtime.ai[slot].mech.spec.actor_class,
        ..Outcome::default()
    };
    // A fall too tall to frame whole (a class 2 craft's 2 km): the camera
    // two and a half times the wreck's height off (300 m at the least),
    // kept so as it falls and turned to follow it down, within the torso's
    // tilt.
    let follow = lever("MERCS_FLYER_FALL_FOLLOW").is_some_and(|v| v != "0" && v != "off");
    let every: u32 = lever("MERCS_FLYER_FALL_EVERY")
        .and_then(|v| v.trim().parse().ok())
        .filter(|n| *n > 0)
        .unwrap_or(20);
    let low = |client: &Client| {
        let mech = &client.runtime.ai[slot].mech;
        mech.position.y + mech.spec.wreck_floor
    };
    let ground = |client: &Client| {
        let at = client.runtime.ai[slot].mech.position;
        client
            .runtime
            .support
            .height_below(at.x, at.z, low(client) + 1.0)
    };
    let burn = |client: &Client| {
        client
            .runtime
            .effects
            .wrecks()
            .iter()
            .map(|w| w.position.y)
            .reduce(f32::min)
    };
    println!(
        "flyer fall review: actor {} {} class {}, rest {:.0}, model floor {:.0}, wreck floor {:.0}; flyer wrecks {:?}",
        client.runtime.ai[slot].actor_index,
        out.chassis,
        out.class,
        client.runtime.ai[slot].mech.spec.rest_height,
        client.runtime.ai[slot].mech.spec.model_floor,
        client.runtime.ai[slot].mech.spec.wreck_floor,
        client.runtime.flyer_wrecks
    );
    let mut pictures = Pictures::new(client)?;
    let idle = ActionState::default();
    // The camera: on the ground off the craft toward the player's start,
    // far enough to hold the whole fall, aimed at its middle; fixed from
    // the death on.
    let place = |client: &Client| {
        let post = client.runtime.ai[slot].mech.position;
        let start = client.runtime.pilots[0].mech.position;
        let height = (low(client) - ground(client)).max(0.0);
        let off = if follow {
            (2.5 * height).max(30_000.0)
        } else {
            (3.0 * height).max(15_000.0)
        };
        let bearing = (start.x - post.x).atan2(start.z - post.z);
        let at = (post.x + bearing.sin() * off, post.z + bearing.cos() * off);
        // Low in the fall, so the ground where it lands clears the
        // cockpit's dash and the whole fall is in the frame.
        let target = Vector3 {
            y: ground(client) + height * 0.2,
            ..post
        };
        (at, target)
    };
    let hold = |client: &mut Client, at: (f32, f32), target: Vector3| {
        let (at, target) = if follow {
            let p = client.runtime.ai[slot].mech.position;
            (
                place(client).0,
                Vector3 {
                    y: low(client) + 300.0,
                    ..p
                },
            )
        } else {
            (at, target)
        };
        stand(client, at.0, at.1, target);
        aim(client, target);
    };
    let (at, target) = place(client);
    hold(client, at, target);
    client.step(&idle);
    client.leave_cockpit_due();
    out.written += pictures.take(client, "fall-alive.png");
    // **Until the head arm's own draw kills**, as the head-kill review
    // does: the head left at zero with its mark set.
    client.runtime.open_damage_gate();
    let engine = lever("MERCS_FLYER_FALL_ENGINE").is_some_and(|v| v != "0" && v != "off");
    out.engine = engine;
    if engine {
        let by = client.runtime.shot_source(0);
        let mech = &mut client.runtime.ai[slot].mech;
        let leg = &mut mech.sections[BodyLocation::LeftLeg as usize];
        (leg.internal, leg.front_armor) = (0.0, 0.0);
        mech.last_damaged_by = Some(by);
    }
    while !(engine
        || client.runtime.ai[slot].mech.destroyed
            && client.runtime.ai[slot].mech.destroyed_marks[head])
    {
        out.kill_ticks += 1;
        if out.kill_ticks > 4_000 {
            pictures.give_back(client);
            return Err("no head kill in 4,000 ticks".to_owned());
        }
        if !client.runtime.ai[slot].mech.destroyed_marks[head] {
            let section = &mut client.runtime.ai[slot].mech.sections[head];
            section.internal = 0.0;
            section.front_armor = 0.0;
            section.rear_armor = 0.0;
        }
        let (at, target) = place(client);
        hold(client, at, target);
        client.step(&idle);
        client.leave_cockpit_due();
    }
    let (at, target) = place(client);
    out.height = low(client) - ground(client);
    let burn_then = burn(client);
    let mut lowest_burn = burn_then;
    println!(
        "flyer fall review: {} after {} ticks, {:.0} up (centre torso {:.1})",
        if engine {
            "an engine shot out"
        } else {
            "killed by the head"
        },
        out.kill_ticks,
        out.height,
        client.runtime.ai[slot].mech.sections[BodyLocation::CenterTorso as usize].internal
    );
    let mut tick = 0_u32;
    loop {
        if tick % every == 0 {
            hold(client, at, target);
            let mech = &client.runtime.ai[slot].mech;
            println!(
                "flyer fall review: tick {tick}: {:.0} over the ground, vy {:.2}, heading {:.0}, supported {}, apart {}, burn at {:?}",
                low(client) - ground(client),
                mech.motion_y.velocity,
                mech.heading_degrees,
                mech.supported,
                mech.scattered,
                burn(client).map(|y| y.round())
            );
            out.written += pictures.take(client, &format!("fall-{tick:04}.png"));
        }
        let done = out.scattered.is_some_and(|s| tick > s + 360);
        if done || tick >= 6_000 || (out.landed.is_some_and(|l| tick > l + 1_200)) {
            break;
        }
        let last_vy = client.runtime.ai[slot].mech.motion_y.velocity;
        hold(client, at, target);
        client.step(&idle);
        client.leave_cockpit_due();
        tick += 1;
        let mech = &client.runtime.ai[slot].mech;
        if out.burning_when_down.is_none() && (mech.supported || mech.scattered) {
            out.burning_when_down = Some(burn(client).is_some());
        }
        // Alive, it stands on the air until it is let go.
        if out.landed.is_none() && mech.supported && (mech.destroyed || !engine) {
            out.landed = Some(tick);
            out.impact = last_vy;
            println!("flyer fall review: tick {tick}: landed");
        }
        if out.scattered.is_none() && mech.scattered {
            out.scattered = Some(tick);
            println!("flyer fall review: tick {tick}: came apart");
        }
        if let (Some(now), Some(lowest)) = (burn(client), lowest_burn) {
            lowest_burn = Some(now.min(lowest));
        }
    }
    out.rest_height = low(client) - ground(client);
    out.burn_drop = burn_then.zip(lowest_burn).map_or(0.0, |(a, b)| a - b);
    // **How long it burns once down** (V11): on, without pictures, until
    // the burn is out.
    let mut more = 0;
    while burn(client).is_some() && more < 2_400 {
        hold(client, at, target);
        client.step(&idle);
        client.leave_cockpit_due();
        tick += 1;
        more += 1;
    }
    out.burn_out = burn(client).is_none().then_some(tick);
    println!(
        "flyer fall review: burning when down {:?}, the burn out at tick {:?}",
        out.burning_when_down, out.burn_out
    );
    pictures.give_back(client);
    Ok(out)
}
