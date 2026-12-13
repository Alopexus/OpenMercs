//! **The world's class 2 faces, watched** (wave 5, V12;
//! [`crate::class2_world`]).
//!
//! `--probe class2-review <scene>` takes one placement drawing class 2 faces
//! (bet4's and wol1's tandem rotor craft, mcc1's and mcc2's lattice towers;
//! `MERCS_CLASS2_REVIEW_PLACEMENT=<RESOURCE#key>` names one, else the first)
//! and writes a frame sequence of it to `MERCS_RENDER_OUT`, the eye held
//! (a posed view, the player held whole in the air each tick)
//! `MERCS_CLASS2_REVIEW_OFF` metres off it level (40) and
//! `MERCS_CLASS2_REVIEW_UP` metres over its middle (10), following it where
//! a path task carries it. `MERCS_CLASS2_REVIEW_SKIP` ticks are stepped
//! first without pictures (0); then a frame every `MERCS_CLASS2_REVIEW_EVERY`
//! ticks (3), `MERCS_CLASS2_REVIEW_FRAMES` of them (30), each named
//! `class2-KKK.png`. Each frame's line gives the tick, where the placement
//! is and the rotor's registry frame. **Not one of the probes `all` runs**:
//! it writes pictures and moves the player.

use std::collections::BTreeMap;

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_sim::movement::Vector3;

use super::helicopter_review::{Pictures, aim};
use super::rotor_review::hold_player;
use crate::Client;

/// What the review wrote.
#[derive(Debug, Default)]
pub struct Outcome {
    pub placement: String,
    pub faces: usize,
    pub written: usize,
    /// Whether the placement moved over the frames.
    pub moved: bool,
}

/// The number a lever names, if any.
fn lever(name: &str, default: f32) -> f32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .filter(|n: &f32| n.is_finite() && *n >= 0.0)
        .unwrap_or(default)
}

/// Every placement drawing class 2 faces, with its faces' indices.
fn placements(client: &Client) -> BTreeMap<String, Vec<usize>> {
    let mut out: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for face in &client.world.class2.world {
        if let Some(((resource, key), _)) = client
            .world
            .placement_faces
            .iter()
            .find(|(_, range)| range.contains(&face.index))
        {
            out.entry(format!("{resource}#{key}"))
                .or_default()
                .push(face.index);
        }
    }
    out
}

/// The middle of `indices`' corners where they are drawn now, carried by
/// any path task that carries them.
fn drawn_middle(client: &Client, indices: &[usize]) -> Option<Vector3> {
    let mut sum = [0.0f64; 3];
    let mut count = 0.0f64;
    for &index in indices {
        let face = client.world.faces.get(index)?;
        let carry = client
            .moving_faces
            .iter()
            .zip(&client.runtime.path_tasks)
            .find(|(entry, _)| entry.ranges.iter().any(|range| range.contains(&index)))
            .map(|(_, task)| task.carried);
        for corner in &face.positions[..face.corners] {
            let p = [
                f64::from(corner.x),
                f64::from(corner.y),
                f64::from(corner.z),
            ];
            let p = carry.map_or(p, |carry| carry.apply(p));
            for axis in 0..3 {
                sum[axis] += p[axis];
            }
            count += 1.0;
        }
    }
    (count > 0.0).then(|| Vector3 {
        x: (sum[0] / count) as f32,
        y: (sum[1] / count) as f32,
        z: (sum[2] / count) as f32,
    })
}

/// **Run the review.**
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    let all = placements(client);
    println!(
        "class 2 review: placements {:?}",
        all.iter()
            .map(|(name, faces)| format!("{name} ({} faces)", faces.len()))
            .collect::<Vec<_>>()
    );
    let wanted = std::env::var("MERCS_CLASS2_REVIEW_PLACEMENT").ok();
    let (name, indices) = match wanted {
        // A placement the flat control leaves unrecorded: all its faces.
        Some(name) => all
            .get_key_value(name.trim())
            .map(|(k, v)| (k.clone(), v.clone()))
            .or_else(|| {
                let (resource, key) = name.trim().split_once('#')?;
                let key: i16 = key.parse().ok()?;
                let range = client
                    .world
                    .placement_faces
                    .get(&(resource.to_ascii_uppercase(), key))?;
                Some((name.trim().to_owned(), range.clone().collect()))
            })
            .ok_or_else(|| format!("no class 2 placement {name}"))?,
        None => all
            .iter()
            .next()
            .map(|(k, v)| (k.clone(), v.clone()))
            .ok_or("no class 2 placement in this mission")?,
    };
    let off = lever("MERCS_CLASS2_REVIEW_OFF", 40.0) * 100.0;
    let up = lever("MERCS_CLASS2_REVIEW_UP", 10.0) * 100.0;
    let skip = lever("MERCS_CLASS2_REVIEW_SKIP", 0.0) as u32;
    let every = (lever("MERCS_CLASS2_REVIEW_EVERY", 3.0) as u32).max(1);
    let frames = (lever("MERCS_CLASS2_REVIEW_FRAMES", 30.0) as u32).max(1);
    let mut out = Outcome {
        placement: name.clone(),
        faces: indices.len(),
        ..Outcome::default()
    };
    let idle = ActionState::default();
    let start = client.sim.runtime.pilots[0].mech.position;
    // The player held where it started while the skip runs.
    for _ in 0..skip {
        hold_player(client, start, start);
        client.step(&idle);
        client.leave_cockpit_due();
    }
    let first = drawn_middle(client, &indices).ok_or("the placement draws no face")?;
    // The eye's bearing from the placement: towards where the player stood.
    let bearing = (start.x - first.x).atan2(start.z - first.z);
    let eye_for = |target: Vector3| Vector3 {
        x: target.x + bearing.sin() * off,
        y: target.y + up,
        z: target.z + bearing.cos() * off,
    };
    // Raised, the eye sits the Mech's height over its position: take it off.
    hold_player(client, eye_for(first), first);
    let lift = client
        .placement(mercs_render::camera::ViewMode::Cockpit)
        .eye
        .y
        - eye_for(first).y;
    let mut pictures = Pictures::new(client)?;
    let mut last = first;
    for k in 0..frames {
        for _ in 0..every {
            let target = drawn_middle(client, &indices).unwrap_or(last);
            let mut eye = eye_for(target);
            eye.y -= lift;
            hold_player(client, eye, target);
            aim(client, target);
            client.step(&idle);
            client.leave_cockpit_due();
        }
        client.effect_animation.update(
            &client.sim.runtime.effects,
            &client.effects,
            client.sim.runtime.tick,
        );
        let target = drawn_middle(client, &indices).unwrap_or(last);
        let mut eye = eye_for(target);
        eye.y -= lift;
        hold_player(client, eye, target);
        aim(client, target);
        if (target.x - first.x).abs() + (target.y - first.y).abs() + (target.z - first.z).abs()
            > 1.0
        {
            out.moved = true;
        }
        last = target;
        let seen = client.placement(mercs_render::camera::ViewMode::Cockpit);
        println!(
            "class 2 review: {name} {k:03}: tick {}, at ({:.0}, {:.0}, {:.0}), eye ({:.0}, {:.0}, {:.0}) looking at ({:.0}, {:.0}, {:.0}), the rotor's registry frame {:?}",
            client.sim.runtime.tick,
            target.x,
            target.y,
            target.z,
            seen.eye.x,
            seen.eye.y,
            seen.eye.z,
            seen.target.x,
            seen.target.y,
            seen.target.z,
            client
                .effect_animation
                .clock()
                .shown_frame(crate::class2_world::ROTOR_CHANNEL)
        );
        out.written += pictures.take(client, &format!("class2-{k:03}.png"));
    }
    pictures.give_back(client);
    Ok(out)
}
