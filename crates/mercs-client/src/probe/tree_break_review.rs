//! **A Mech walking through a tree, and the tree toppling** (item 10 of the
//! remaining tasks; [`crate::dressing::breakage`]).
//!
//! `--probe tree-break-review <scene>` takes the dressing's nearest tree to
//! the player at least 6 m tall standing on the ground, walks the scene's
//! first AI Mech through it from 15 m short of it to 10 m past it at
//! `MERCS_TREE_BREAK_PACE` units a tick (6), and writes a frame every
//! `MERCS_TREE_BREAK_EVERY` ticks (45) for five seconds (`break-KKK.png` in
//! `MERCS_RENDER_OUT`), from the player's cockpit 35 m to the side. Each
//! frame's line gives the props broken so far. With `MERCS_DRESSING=off`
//! there is no tree; the review says so.
//!
//! `MERCS_TREE_BREAK_MODE=fire` shoots it instead: the AI Mech is parked
//! 100 m back, the player stands 40 m from the tree and fires every weapon
//! at it for `MERCS_TREE_BREAK_VOLLEY` ticks (20), and from the 60th tick
//! the frames are taken from 35 m to the tree's side, as the walk's are.
//!
//! `MERCS_TREE_BREAK_MODE=struck:<weapon type>` hands the dressing one shot
//! of that weapon type (`weapons::WeaponClass::weapon_type`; `5m` for the
//! machine gun) from the player's side straight through the trunk at a
//! third of its height, at tick 30 and every `MERCS_TREE_BREAK_AGAIN` ticks
//! after (360) up to `MERCS_TREE_BREAK_HITS` shots (1): the look of one
//! weapon's break, which the volley's spread cannot aim. The shot is the
//! dressing's own record ([`crate::dressing::breakage::Shot`]), so nothing
//! in the simulation fires it. `MERCS_TREE_BREAK_TICKS` sets the run's
//! length (905): a burning tree takes about 44 s, 8,000 ticks, to burn
//! out. `MERCS_TREE_BREAK_FROM` writes no frame before that tick but the
//! first (0), for a burn's end alone.
//!
//! `MERCS_TREE_BREAK_TARGET` takes a `rock`, a `shrub` or a street `prop`
//! that shatters (its kind's name holding `MERCS_TREE_BREAK_PROP`) instead
//! of a tree; `boulder` takes a rock at least 1.5 m tall, which a Mech's
//! contact breaks since `rubble::contact_breaks` (the owner's checklists 24
//! and 29: the rocks he walked through and that stood).
//!
//! **Not one of the probes `all` runs**: it writes pictures and moves the
//! player and the Mech.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_sim::movement::Vector3;

use super::helicopter_review::{Pictures, aim, stand};
use crate::Client;

/// What the review saw.
#[derive(Debug, Default)]
pub struct Outcome {
    pub chassis: String,
    /// The tree's foot and height, world units.
    pub tree: [f64; 3],
    pub height: f64,
    /// The tick (from the walk's start) the tree broke, its fall's length
    /// over the default's and what broke it, the props broken at the end,
    /// and the trees burning.
    pub first_break: Option<u32>,
    pub pace: Option<f64>,
    pub cause: Option<crate::dressing::breakage::Cause>,
    pub broken: usize,
    pub burning: usize,
    pub written: usize,
}

fn lever(name: &str, default: f32) -> f32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(default)
}

/// **Run the review.**
#[allow(clippy::cast_possible_truncation)]
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let slot = (0..client.runtime.ai.len())
        .find(|slot| {
            let mech = &client.runtime.ai[*slot].mech;
            mech.is_mech() && !mech.is_shared_family_vehicle() && !mech.flies() && !mech.destroyed
        })
        .ok_or("no AI Mech in this mission")?;
    let actor = client.runtime.ai[slot].actor_index;
    let me = client.runtime.pilots[0].mech.position;
    // `MERCS_TREE_BREAK_TARGET=rock`: a rock instead, small enough for a
    // Mech's contact to break when walked into.
    // `shrub`: a shrub instead.
    // `prop`: a street prop that shatters (round fifteen), its kind's name
    // holding `MERCS_TREE_BREAK_PROP` if set (`bin`, `bench`).
    let target = std::env::var("MERCS_TREE_BREAK_TARGET").unwrap_or_default();
    let boulder = target.trim() == "boulder";
    let (rock, shrub, prop) = (
        target.trim() == "rock" || boulder,
        target.trim() == "shrub",
        target.trim() == "prop",
    );
    let kind = std::env::var("MERCS_TREE_BREAK_PROP").unwrap_or_default();
    let trees = client.dressing.as_ref().map_or_else(Vec::new, |d| {
        if rock {
            d.rocks()
        } else if shrub {
            d.shrubs()
        } else if prop {
            let props = d.street_shatters();
            let mut kinds: std::collections::BTreeMap<&str, usize> = Default::default();
            for (_, _, name) in &props {
                *kinds.entry(name.as_str()).or_default() += 1;
            }
            println!("tree-break review: the street props that shatter: {kinds:?}");
            props
                .iter()
                .filter(|(_, _, name)| name.contains(kind.trim()))
                .map(|(at, height, _)| (*at, *height))
                .collect()
        } else {
            d.trees()
        }
    });
    let runtime = &client.runtime;
    let (tree, height) = trees
        .into_iter()
        .filter(|(at, height)| {
            (if boulder {
                *height >= 150.0
            } else if rock {
                (40.0..crate::dressing::rubble::CONTACT_HEIGHT).contains(height)
            } else if shrub {
                *height > 60.0
            } else if prop {
                *height > 30.0
            } else {
                *height > 600.0
            }) && (runtime
                .support
                .height_below(at[0] as f32, at[2] as f32, 1.0e6)
                - at[1] as f32)
                .abs()
                < 50.0
        })
        .min_by(|a, b| {
            let d = |t: &[f64; 3]| (t[0] - f64::from(me.x)).hypot(t[2] - f64::from(me.z));
            d(&a.0).total_cmp(&d(&b.0))
        })
        .ok_or("no tree or rock on the ground (is the dressing on, and ready?)")?;
    let mut out = Outcome {
        chassis: client.actor_chassis.get(actor).cloned().unwrap_or_default(),
        tree,
        height,
        ..Outcome::default()
    };
    let pace = lever("MERCS_TREE_BREAK_PACE", 6.0);
    #[allow(clippy::cast_sign_loss)]
    let every = lever("MERCS_TREE_BREAK_EVERY", 45.0).max(1.0) as u32;
    // `MERCS_TREE_BREAK_FROM`: the first tick a frame is written at (0),
    // for a burn's end without its whole burn's frames.
    #[allow(clippy::cast_sign_loss)]
    let from = lever("MERCS_TREE_BREAK_FROM", 0.0).max(0.0) as u32;
    let foot = Vector3 {
        x: tree[0] as f32,
        y: tree[1] as f32,
        z: tree[2] as f32,
    };
    // The walk runs along the line from the player to the tree, so the
    // camera to its side sees the tree fall across the frame.
    let (dx, dz) = (foot.x - me.x, foot.z - me.z);
    let length = dx.hypot(dz).max(1.0);
    let (ux, uz) = (dx / length, dz / length);
    let start = (foot.x - ux * 1_500.0, foot.z - uz * 1_500.0);
    // `MERCS_TREE_BREAK_SIDE`: how far to the side the camera stands,
    // metres (35).
    let side = lever("MERCS_TREE_BREAK_SIDE", 35.0) * 100.0;
    let eye = (foot.x + uz * side, foot.z - ux * side);
    let target = Vector3 {
        y: foot.y + height as f32 * 0.35,
        ..foot
    };
    let mut pictures = Pictures::new(client)?;
    let idle = ActionState::default();
    let fire = ActionState {
        fire_all: true,
        ..ActionState::default()
    };
    let mode = std::env::var("MERCS_TREE_BREAK_MODE").unwrap_or_default();
    let shooting = mode.trim() == "fire";
    // `struck:<type>`, `struck:5m` for the falling machine gun round.
    let struck = mode.trim().strip_prefix("struck:").map(|t| {
        let falls = t.ends_with('m');
        (t.trim_end_matches('m').parse::<i32>().unwrap_or(1), falls)
    });
    #[allow(clippy::cast_sign_loss)]
    let (again, hits, ticks) = (
        lever("MERCS_TREE_BREAK_AGAIN", 360.0).max(1.0) as u32,
        lever("MERCS_TREE_BREAK_HITS", 1.0).max(1.0) as u32,
        lever("MERCS_TREE_BREAK_TICKS", 905.0).max(1.0) as u32,
    );
    #[allow(clippy::cast_sign_loss)]
    let volley = lever("MERCS_TREE_BREAK_VOLLEY", 20.0).max(0.0) as u32;
    let shooter = (foot.x - ux * 4_000.0, foot.z - uz * 4_000.0);
    let heading = ux.atan2(uz).to_degrees();
    println!(
        "tree break review: {} {} a tree {:.1} m tall at {tree:?}, watched from 35 m to its side",
        out.chassis,
        if shooting {
            "parked; the player shoots"
        } else if struck.is_some() {
            "parked; a weapon's shot strikes"
        } else {
            "walks through"
        },
        height / 100.0
    );
    for tick in 0..=ticks {
        let along = if shooting || struck.is_some() {
            -10_000.0
        } else {
            (tick as f32 * pace).min(2_500.0)
        };
        let (x, z) = (start.0 + ux * along, start.1 + uz * along);
        {
            let runtime = &mut client.runtime;
            let y = runtime.support.height_below(x, z, 1.0e6);
            let mech = &mut runtime.ai[slot].mech;
            mech.position = Vector3 { x, y, z };
            mech.integrated_position = mech.position;
            mech.heading_degrees = heading;
            mech.motion_x.velocity = 0.0;
            mech.motion_z.velocity = 0.0;
        }
        let at_shooter = shooting && tick < 60;
        let (ex, ez) = if at_shooter { shooter } else { eye };
        stand(client, ex, ez, target);
        aim(client, target);
        let broken = client.dressing.as_ref().map_or(0, |d| d.broken());
        if out.first_break.is_none()
            && let Some(broke) = client.dressing.as_ref().and_then(|d| d.break_at(tree))
        {
            out.first_break = Some(tick);
            out.pace = Some(broke.pace);
            out.cause = Some(broke.cause);
        }
        if tick % every == 0 && (tick == 0 || tick >= from) && (!at_shooter || tick == 0) {
            let burning = client.dressing.as_ref().map_or(0, |d| d.burning());
            println!(
                "tree break review: tick {tick}: {along:.0} along, {broken} props broken, {burning} trees burning"
            );
            out.written += pictures.take(client, &format!("break-{tick:03}.png"));
        }
        client.step(if shooting && tick < volley {
            &fire
        } else {
            &idle
        });
        if let Some((weapon_type, falls)) = struck
            && tick >= 30
            && (tick - 30) % again == 0
            && (tick - 30) / again < hits
            && let Some(dressing) = client.dressing.as_ref()
        {
            let y = f64::from(foot.y) + height / 3.0;
            let (fx, fz) = (f64::from(foot.x), f64::from(foot.z));
            let (ux, uz) = (f64::from(ux), f64::from(uz));
            dressing.shoot(
                &[crate::dressing::breakage::Shot {
                    from: [fx - ux * 300.0, y, fz - uz * 300.0],
                    to: [fx + ux * 300.0, y, fz + uz * 300.0],
                    weapon_type,
                    falls,
                    struck: false,
                }],
                client.runtime.tick,
            );
            println!("tree break review: tick {tick}: a type {weapon_type} shot through the trunk");
        }
        client.leave_cockpit_due();
    }
    out.broken = client.dressing.as_ref().map_or(0, |d| d.broken());
    out.burning = client.dressing.as_ref().map_or(0, |d| d.burning());
    pictures.give_back(client);
    Ok(out)
}
