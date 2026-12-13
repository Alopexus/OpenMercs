//! **LRMs against a helicopter, counted** (wave 5, V11; the owner's note 3
//! of stage 6: "8 volleys of LRM 15 fire were required to kill the
//! helicopter on bet1scn1 ... with all shots landing";
//! [`mercs_sim::splash_centre`]).
//!
//! `--probe lrm-review <scene> --mech catapult` (bet1scn1's `AIRCRFTA`)
//! holds the scene's first flyer on its post, stands the player on the
//! ground 400 m off it (`MERCS_LRM_REVIEW_RANGE`, metres) with only its LRM 15 launchers mounted (the
//! Catapult's two), aims the torso at the middle of the craft's model and
//! fires every launcher as it comes ready, the player kept whole and cool,
//! until the craft dies or `MERCS_LRM_REVIEW_TICKS` (40,000) pass. It counts
//! the volleys (an LRM 15's firing cycle, fifteen missiles), and the splash
//! census (`MissionRuntime::splash_census`) says how many bursts reached the
//! craft from its origin and from its position. One sample of the fight:
//! the shared random stream rolls each missile's location.
//!
//! **Held** (`MERCS_LRM_REVIEW_HOLD=<volleys>`): the craft is made whole
//! again after every tick and never dies, and the review counts what the
//! given number of volleys took from it, from its centre torso and from all
//! of it, so the two splash centres can be compared on the same missiles:
//! their flights, hits and location rolls do not depend on the splash.
//!
//! **Not one of the probes `all` runs**: it moves the player and strips its
//! weapons.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_sim::movement::Vector3;
use mercs_sim::splash_centre::SplashCensus;
use mercs_sim::weapons::SlotPhase;

use super::helicopter_review::{aim, stand};
use crate::Client;

/// What the review counted.
#[derive(Debug, Default)]
pub struct Outcome {
    pub chassis: String,
    pub centre: Option<mercs_sim::splash_centre::SplashCentre>,
    /// LRM 15 volleys fired, and the missiles in them.
    pub volleys: u32,
    pub missiles: u32,
    /// Ticks from the first volley to the craft's death, if it died.
    pub killed_after: Option<u32>,
    /// The flyer row of the splash census: tests, both reach, the position
    /// alone, the origin alone.
    pub census: [u64; 4],
    /// The flyer row of the splash sphere's census (D7): tests, both reach,
    /// the corner from the origin alone, the stored sphere alone.
    pub sphere_census: [u64; 4],
    /// The craft's centre torso armour and structure when the review began.
    pub centre_torso: (f32, f32),
    /// Held: the volleys fired and what they took from the craft's centre
    /// torso and from all of it, armour and structure.
    pub held: Option<(u32, f32, f32)>,
}

/// **Run the review.**
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let slot = (0..client.runtime.ai.len())
        .find(|slot| {
            client.runtime.ai[*slot].mech.flies() && !client.runtime.ai[*slot].mech.destroyed
        })
        .ok_or("no flyer in this mission")?;
    let actor = client.runtime.ai[slot].actor_index;
    let chassis = client.actor_chassis.get(actor).cloned().unwrap_or_default();
    let limit: u32 = std::env::var("MERCS_LRM_REVIEW_TICKS")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(40_000);
    // **Only the LRM 15s**: fifteen projectiles a cycle.
    client.runtime.pilots[0]
        .mech
        .slots
        .retain(|slot| slot.mount.class.projectiles_per_cycle == 15);
    if client.runtime.pilots[0].mech.slots.is_empty() {
        return Err("the player mounts no LRM 15".to_owned());
    }
    let ct = mercs_sim::damage::BodyLocation::CenterTorso as usize;
    let mut out = Outcome {
        chassis,
        centre: Some(client.runtime.splash_centre),
        centre_torso: (
            client.runtime.ai[slot].mech.sections[ct].front_armor,
            client.runtime.ai[slot].mech.sections[ct].internal,
        ),
        ..Outcome::default()
    };
    let post = client.runtime.ai[slot].mech.position;
    let middle = client
        .models
        .get(&out.chassis)
        .map_or(0.0, |m| (m.min_y + m.max_y) / 2.0);
    let target = Vector3 {
        y: post.y + middle,
        ..post
    };
    let start = client.runtime.pilots[0].mech.position;
    let bearing = (start.x - post.x).atan2(start.z - post.z);
    // `MERCS_LRM_REVIEW_RANGE` metres off (400): another range is another
    // flight time, so another phase of the missiles' location rolls.
    let range = std::env::var("MERCS_LRM_REVIEW_RANGE")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|m| *m > 50.0)
        .unwrap_or(400.0)
        * 100.0;
    let at = (
        post.x + bearing.sin() * range,
        post.z + bearing.cos() * range,
    );
    println!(
        "lrm review: actor {actor} {} at {post:?}, its model's middle {middle:.0} up; {} LRM 15 launchers; splash centre {:?}; its centre torso {:?} (armour, structure)",
        out.chassis,
        client.runtime.pilots[0].mech.slots.len(),
        client.runtime.splash_centre,
        out.centre_torso
    );
    // D7: the splash's reach by the model's stored sphere, or by the corner
    // from its origin under `MERCS_SPLASH_SPHERE=origin`; its census asks
    // both at every test.
    println!(
        "lrm review: splash sphere {:?}, effect 3 reaching {:.1}",
        client.runtime.effects.splash_sphere,
        client.runtime.effects.reach_of(3)
    );
    client.runtime.splash_census = Some(SplashCensus::default());
    client.runtime.splash_sphere_census = Some(SplashCensus::default());
    client.runtime.open_damage_gate();
    let mut first_volley = None;
    let mut started: Vec<i32> = client.runtime.pilots[0]
        .mech
        .slots
        .iter()
        .map(|s| s.recycle_started)
        .collect();
    let mut press = false;
    let hold: Option<u32> = std::env::var("MERCS_LRM_REVIEW_HOLD")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .filter(|n| *n > 0);
    let whole = client.runtime.ai[slot].mech.undamaged;
    let total = |sections: &[mercs_sim::damage::SectionDurability]| -> f32 {
        sections
            .iter()
            .map(|s| s.front_armor.max(0.0) + s.rear_armor.max(0.0) + s.internal.max(0.0))
            .sum()
    };
    let (mut took_ct, mut took_all) = (0.0f32, 0.0f32);
    for tick in 0..limit {
        {
            let mech = &mut client.runtime.ai[slot].mech;
            if !mech.destroyed {
                mech.position = post;
                mech.motion_x.velocity = 0.0;
                mech.motion_y.velocity = 0.0;
                mech.motion_z.velocity = 0.0;
            }
        }
        stand(client, at.0, at.1, target);
        aim(client, target);
        client.runtime.pilots[0].mech.heat.current = 0.0;
        let ready = client.runtime.pilots[0]
            .mech
            .slots
            .iter()
            .any(|s| s.phase == SlotPhase::Ready && !s.destroyed);
        // A press on every other tick while a launcher is ready: the alpha
        // strike fires every ready weapon on the press's edge.
        press = ready && !press;
        let actions = ActionState {
            fire_all: press,
            ..ActionState::default()
        };
        let before = client.runtime.ai[slot].mech.sections;
        client.step(&actions);
        client.leave_cockpit_due();
        if hold.is_some() {
            let after = client.runtime.ai[slot].mech.sections;
            let ct_of = |s: &mercs_sim::damage::SectionDurability| {
                s.front_armor.max(0.0) + s.rear_armor.max(0.0) + s.internal.max(0.0)
            };
            took_ct += ct_of(&before[ct]) - ct_of(&after[ct]);
            took_all += total(&before) - total(&after);
            client.runtime.ai[slot].mech.sections = whole;
        }
        for (index, slot_state) in client.runtime.pilots[0].mech.slots.iter().enumerate() {
            // A cycle that has run out begins its recycle: one volley.
            if started.get(index).copied() != Some(slot_state.recycle_started) {
                out.volleys += 1;
                out.missiles += 15;
                first_volley.get_or_insert(tick);
            }
        }
        started = client.runtime.pilots[0]
            .mech
            .slots
            .iter()
            .map(|s| s.recycle_started)
            .collect();
        if let Some(volleys) = hold
            && out.volleys >= volleys
        {
            // The last volley's missiles still in the air and its bursts
            // still pulsing: on until they are spent.
            for _ in 0..600 {
                let before = client.runtime.ai[slot].mech.sections;
                stand(client, at.0, at.1, target);
                aim(client, target);
                client.step(&ActionState::default());
                client.leave_cockpit_due();
                let after = client.runtime.ai[slot].mech.sections;
                took_ct += before[ct].front_armor.max(0.0)
                    + before[ct].rear_armor.max(0.0)
                    + before[ct].internal.max(0.0)
                    - after[ct].front_armor.max(0.0)
                    - after[ct].rear_armor.max(0.0)
                    - after[ct].internal.max(0.0);
                took_all += total(&before) - total(&after);
                client.runtime.ai[slot].mech.sections = whole;
            }
            out.held = Some((out.volleys, took_ct, took_all));
            println!(
                "lrm review: held: {} volleys took {took_ct:.2} from its centre torso, {took_all:.2} from it all",
                out.volleys
            );
            break;
        }
        if client.runtime.ai[slot].mech.destroyed {
            out.killed_after = first_volley.map(|first| tick - first);
            println!(
                "lrm review: tick {tick}: the craft is destroyed after {} volleys",
                out.volleys
            );
            break;
        }
    }
    let census = client.runtime.splash_census.take().unwrap_or_default();
    out.census = census.by_kind[2];
    let spheres = client
        .runtime
        .splash_sphere_census
        .take()
        .unwrap_or_default();
    out.sphere_census = spheres.by_kind[2];
    println!(
        "lrm review: the flyer's sphere census {:?} (tests, both reach, the corner from the origin alone, the stored sphere alone)",
        out.sphere_census
    );
    Ok(out)
}
