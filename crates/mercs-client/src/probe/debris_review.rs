//! **A burst of debris on the ground, seen from the cockpit** (item 13 of
//! the remaining tasks; [`crate::debris`]).
//!
//! `--probe debris-review <scene>` stands the player where it starts,
//! facing `MERCS_DEBRIS_REVIEW_RANGE` metres (20) ahead, and at tick 30
//! hands the simulation's effect pool one spawn of
//! `MERCS_DEBRIS_REVIEW_CODE` (`11`, a ballistic round's burst of eight;
//! `267` is `0x10B`, the missile's burst of four) on the ground there, as
//! a round landing would. Frames are written at
//! `MERCS_DEBRIS_REVIEW_AT` seconds after it (`0,0.1,0.25,0.5,1,2,5,20`;
//! `debris-MMMMM.png` in `MERCS_RENDER_OUT`, the milliseconds), and one
//! before it (`debris-before.png`). Classic draws both originals' cards;
//! Enhanced its pieces; `MERCS_DEBRIS=cards` the cards under Enhanced.
//!
//! `MERCS_DEBRIS_REVIEW_TARGET=mech` stands the scene's first AI Mech
//! there instead, facing the player, and spawns the burst on its body: at
//! its body origin, a metre and a half towards the player;
//! `MERCS_DEBRIS_REVIEW_CHASSIS` picks the first AI Mech whose chassis
//! name holds it (`catapult` on gra1scn1, `commando` on bet1scn1: the
//! remade ones).
//!
//! `MERCS_DEBRIS_REVIEW_CODE=22` fires the scripted nuke there instead
//! (`MissionRuntime::fire_scripted_nuke`: its sweep and its sound; the
//! palette's white-out is the window's, not drawn in these pictures);
//! stand back past the pool's own splash, 500 m.
//!
//! `MERCS_DEBRIS_REVIEW_WEAPON=<catalog name>` (`AC20`, `GAUSS`, `LLAS`,
//! `MGun`, ...) fires one round of that weapon at the point instead, from
//! an arm's mount (9 m up, 6 m to the right), so the impact is a shot's own (its damage, its
//! line); with `_SALVO` each of the salvo's is one. With `_TARGET=mech`
//! it aims at the Mech's body, and `MERCS_DEBRIS_REVIEW_MISS=<m>` that far
//! to the side of it (a near miss).
//!
//! `MERCS_DEBRIS_REVIEW_SALVO=<n>` lands n impacts of the code over the
//! half second from the spawn, each up to 4 m from the point.
//!
//! With the Mech target (ADR 0239's fourth part, a hit drawn on the
//! hull): `MERCS_DEBRIS_REVIEW_BEARING=<degrees>` turns the Mech that far
//! from facing the player (90 its side, 180 its back);
//! `MERCS_DEBRIS_REVIEW_AIM=<m>` aims that high over its feet (a leg's
//! hit) rather than at its body origin; `MERCS_DEBRIS_REVIEW_HIGH=<m>`
//! fires from that much higher (a hit from above);
//! `MERCS_DEBRIS_REVIEW_TWIST=<degrees>` holds its torso turned that far;
//! `MERCS_DEBRIS_REVIEW_WALK=<throttle>` holds its throttle there, its
//! legs walking where it stands; `MERCS_DEBRIS_REVIEW_ROUNDS=<n>` fires n
//! rounds at once, spread up to a metre and a half about the aim (twenty
//! LRMs striking in one step, for the hull's cost). Each step's impacts are printed with the
//! hull's answer for them.
//!
//! `MERCS_DEBRIS_REVIEW_KILL=1` with the Mech target kills it instead of
//! the burst: its centre torso's structure taken to nothing, so the
//! runtime destroys it and throws its parts, which the simulation lets go
//! ten seconds later and Enhanced keeps lying.
//!
//! `MERCS_DEBRIS_REVIEW_TARGET=building` blows up a static object instead
//! (`MissionRuntime::destroy_static_for_review`): the nearest standing one
//! 6 to 40 m across and under 40 m high, or the scenery piece `MERCS_DEBRIS_REVIEW_SCENERY`
//! names; the player stands `MERCS_DEBRIS_REVIEW_RANGE` metres beyond its
//! box's edge, looking at its middle. `MERCS_DEBRIS_REVIEW_TARGET=wall`
//! with `MERCS_DEBRIS_REVIEW_WEAPON` fires the weapon at the same object's
//! near face instead, 3 m over the player's ground (or at half its height),
//! and leaves it standing: a heavy hit's chunks out of a wall (ADR 0118).
//! Each step's impacts are printed with their chunks' class.
//!
//! `MERCS_DEBRIS_REVIEW_STAND=<x>,<z>,<heading>` (world metres, degrees)
//! stands the player there facing that heading instead of where it starts
//! (a crater on the city's slab, `bet1scn1`'s streets; ADR 0125).
//!
//! **Not one of the probes `all` runs**: it writes pictures and spawns an
//! effect.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_sim::movement::Vector3;

use super::helicopter_review::{Pictures, aim, stand};
use super::staged_fight::Fight;
use crate::Client;

/// What the review saw.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Where the burst was spawned, and how the pool answered.
    pub at: [f32; 3],
    pub spawned: String,
    /// The burst's cards live after it, and Enhanced's throws.
    pub cards: usize,
    pub throws: usize,
    pub written: usize,
}

fn lever(name: &str, default: f32) -> f32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(default)
}

/// The tick the cost run's fight starts at.
pub(super) const COST_START: u32 = 30;

/// The cost run's range, world units (`MERCS_DEBRIS_REVIEW_RANGE` metres, 30).
pub(super) fn range() -> f32 {
    lever("MERCS_DEBRIS_REVIEW_RANGE", 30.0) * 100.0
}

/// **The cost run** (`MERCS_DEBRIS_REVIEW_COST=1`): up to three of the
/// scene's AI Mechs stood side by side `MERCS_DEBRIS_REVIEW_RANGE` metres
/// ahead (30) and killed half a second apart, and a missile salvo of six
/// impacts among them every third of a second for two seconds; then six
/// seconds of frames at sixty a second, each composed and timed
/// ([`Pictures::timed`]), with the debris's plumes and pieces counted. Run
/// it again with `MERCS_DEBRIS=cards` for the same frames without them:
/// the simulation is the same, so the difference is the debris's cost.
/// `MERCS_DEBRIS_REVIEW_COST_FIRE=1` adds the projectiles' rework to it
/// (ADR 0106): over the first three seconds, every quarter second a volley
/// of real rounds at the Mechs and the ground among them (two large lasers,
/// a PPC, a Gauss slug, an AC/20 and an AC/5 round, four machine-gun rounds,
/// five flamer blobs), and twice an LRM-20's twenty; the plumes counted
/// with theirs. Against `MERCS_DEBRIS=cards` (which draws the original's
/// rounds too) the difference is the debris's and the projectiles' cost.
/// `MERCS_DEBRIS_REVIEW_COST_WALL=<scenery>` stands the player facing that
/// piece instead, the Mechs 15 m short of its box and the player `RANGE`
/// behind them: a building in view behind the fight, for the building holes'
/// cost (ADR 0125, with `MERCS_HOLES_STRESS`).
/// `MERCS_DEBRIS_REVIEW_COST_FRAMES=<n>` runs on for `n` frames rather than
/// 360, the fight's smoke and fires dying down after it (the particles'
/// Dynamic resolution coming back to full, ADR 0145).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub fn cost(client: &mut Client) -> Result<Outcome, String> {
    const START: u32 = COST_START;
    const STEP: u32 = 3;
    let frames = std::env::var("MERCS_DEBRIS_REVIEW_COST_FRAMES")
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(360);
    let mut me = client.runtime.pilots[0].mech.position;
    let mut heading = client.runtime.pilots[0].mech.heading_degrees.to_radians();
    // `MERCS_DEBRIS_REVIEW_STAND` as the review takes it (the craters'
    // cost on the city's slab, ADR 0125).
    if let Some((x, z, h)) = stood() {
        me = Vector3 {
            x,
            y: client.runtime.support.height_below(x, z, 1.0e6),
            z,
        };
        heading = h.to_radians();
    }
    let range = range();
    let wall = std::env::var("MERCS_DEBRIS_REVIEW_COST_WALL")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .and_then(|index| client.runtime.scenery.get(index));
    if let Some(p) = wall {
        let centre = ((p.min.x + p.max.x) * 0.5, (p.min.z + p.max.z) * 0.5);
        let reach = (p.max.x - p.min.x).max(p.max.z - p.min.z) * 0.5;
        let (dx, dz) = (me.x - centre.0, me.z - centre.1);
        let length = dx.hypot(dz).max(1.0);
        let out = reach + range + 1_500.0;
        let (x, z) = (centre.0 + dx / length * out, centre.1 + dz / length * out);
        me = Vector3 {
            x,
            y: client.runtime.support.height_below(x, z, 1.0e6),
            z,
        };
        heading = (-dx).atan2(-dz);
        println!(
            "debris cost: standing {:.0} m from the box of the scenery piece facing it",
            out / 100.0
        );
    }
    let firing = std::env::var("MERCS_DEBRIS_REVIEW_COST_FIRE").is_ok_and(|v| v.trim() == "1");
    let fight = Fight::ahead(client, me, heading, range, firing);
    let slots = &fight.slots;
    println!(
        "debris cost: {} Mechs killed {:.0} m ahead, six salvos of six missile impacts; debris {}",
        slots.len(),
        range / 100.0,
        if client.debris.replaces_cards(true) {
            "on"
        } else {
            "off (the cards)"
        }
    );
    if firing {
        println!("debris cost: with the projectiles' volleys (MERCS_DEBRIS_REVIEW_COST_FIRE=1)");
    }
    let mut pictures = Pictures::new(client)?;
    let stills: Vec<u32> = std::env::var("MERCS_DEBRIS_REVIEW_COST_STILLS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let idle = ActionState::default();
    let mut timings: Vec<(f64, f64)> = Vec::new();
    let mut most = (0usize, 0usize);
    let mut most_chunks = (0usize, 0u32, 0usize);
    for tick in 0..START + frames * STEP {
        fight.hold(client);
        if tick >= START {
            // `MERCS_DEBRIS_REVIEW_COST_KILLS=0`: the Mechs left standing
            // (the lights' cost, ADR 0261 amended).
            let kills =
                !std::env::var("MERCS_DEBRIS_REVIEW_COST_KILLS").is_ok_and(|v| v.trim() == "0");
            fight.events(client, tick - START, kills);
        }
        if tick >= START && (tick - START) % STEP == 0 {
            // `MERCS_DEBRIS_REVIEW_COST_STILLS=<frame>,...`: those frames
            // written (`cost-<frame>.png`) rather than timed, the same
            // frames from build to build (ADR 0145's stills).
            let frame = (tick - START) / STEP;
            if stills.contains(&frame) {
                pictures.take(client, &format!("cost-{frame:03}.png"));
            } else if let Some(timed) = pictures.timed(client) {
                timings.push(timed);
            }
            pictures.timer_frame();
            let held = client.debris.chunks();
            if held.1 > most_chunks.1 {
                most_chunks = held;
            }
            let eye = client.runtime.pilots[0].mech.classic_origin();
            let (marks, plumes) =
                client
                    .debris
                    .plumes([f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)]);
            let eye64 = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
            let shots = if client.bolts_on() {
                crate::bolts::plumes(
                    &client.runtime,
                    client.laser_colours(),
                    eye64,
                    &|slot| client.missile_rear(slot),
                    &|entry, shot| client.drawn_muzzle_shift(entry, shot),
                )
                .len()
                    + client
                        .missile_trails
                        .plumes(client.runtime.tick, eye64)
                        .len()
            } else {
                0
            };
            let count = marks.len() + plumes.len() + shots;
            if count > most.0 {
                most = (count, client.debris.throws());
            }
        }
        client.step(&idle);
        client.leave_cockpit_due();
    }
    let gpu = pictures.timer_report();
    pictures.give_back(client);
    let summary = |pick: fn(&(f64, f64)) -> f64| {
        let mut v: Vec<f64> = timings.iter().map(pick).collect();
        v.sort_by(f64::total_cmp);
        let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
        let at = |q: f64| {
            v.get(((v.len() as f64 - 1.0) * q).round() as usize)
                .copied()
                .unwrap_or(0.0)
        };
        (mean, at(0.5), at(0.95), at(1.0))
    };
    // The lights' cull's figures for the run (`MERCS_LIGHT_CULL_STATS=1`, ADR 0147).
    crate::hardware::light_cull::flush();
    let (cm, c50, c95, cmax) = summary(|t| t.0);
    let (gm, g50, g95, gmax) = summary(|t| t.1);
    println!(
        "debris cost: {} frames; compose ms mean {cm:.2} median {c50:.2} p95 {c95:.2} max {cmax:.2}; device ms mean {gm:.2} median {g50:.2} p95 {g95:.2} max {gmax:.2}; most plumes {} (with {} throws held)",
        timings.len(),
        most.0,
        most.1
    );
    println!(
        "debris cost: most chunks held {} in {} blowouts ({} raising dust)",
        most_chunks.1, most_chunks.0, most_chunks.2
    );
    // `MERCS_SELFTEST_PROFILE=1`: the GPU's own timers, a row a pass.
    for line in gpu {
        println!("debris cost: gpu {line}");
    }
    Ok(Outcome {
        spawned: "cost".into(),
        cards: timings.len(),
        ..Outcome::default()
    })
}

/// `MERCS_DEBRIS_REVIEW_STAND=<x>,<z>,<heading>`: where the player stands
/// (world metres) and the heading it faces (degrees), if given.
fn stood() -> Option<(f32, f32, f32)> {
    let text = std::env::var("MERCS_DEBRIS_REVIEW_STAND").ok()?;
    let parts: Vec<f32> = text
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    match parts[..] {
        [x, z, heading] => Some((x * 100.0, z * 100.0, heading)),
        _ => None,
    }
}

/// **Run the review.**
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    if std::env::var("MERCS_DEBRIS_REVIEW_COST").is_ok_and(|v| v.trim() == "1") {
        return cost(client);
    }
    if super::debris_wide::asked() {
        return super::debris_wide::run(client);
    }
    if super::debris_rest::asked() {
        return super::debris_rest::run(client);
    }
    const SPAWN_TICK: u32 = 30;
    const STEPS_PER_SECOND: f32 = 181.0;
    let mut stood = stood();
    let mut start = match stood {
        Some((x, z, _)) => Vector3 {
            x,
            y: client.runtime.support.height_below(x, z, 1.0e6),
            z,
        },
        None => client.runtime.pilots[0].mech.position,
    };
    // `MERCS_DEBRIS_REVIEW_FIND=<least>-<most>` (degrees; ADR 0239): the
    // ground nearest the start (or the stand) whose face leans that far,
    // the player stood `_RANGE` metres out from it along its fall, facing
    // it, so the round lands on the slope or the wall.
    let mut found: Option<Vector3> = None;
    if let Some((point, normal)) = find_lean(client, start) {
        let flat = normal.x.hypot(normal.z).max(1e-3);
        let out = lever("MERCS_DEBRIS_REVIEW_RANGE", 20.0) * 100.0;
        let (x, z) = (
            point.x + normal.x / flat * out,
            point.z + normal.z / flat * out,
        );
        start = Vector3 {
            x,
            y: client.runtime.support.height_below(x, z, 1.0e6),
            z,
        };
        let heading = (point.x - x).atan2(point.z - z).to_degrees();
        stood = Some((x, z, heading));
        found = Some(point);
    }
    let building =
        std::env::var("MERCS_DEBRIS_REVIEW_TARGET").is_ok_and(|t| t.trim() == "building");
    // `MERCS_DEBRIS_REVIEW_TARGET=wall`: the weapon fired at the face of
    // the static object the building target would choose, which stands.
    let wall = std::env::var("MERCS_DEBRIS_REVIEW_TARGET").is_ok_and(|t| t.trim() == "wall");
    let scenery = if building || wall {
        let runtime = &client.runtime;
        let chosen = std::env::var("MERCS_DEBRIS_REVIEW_SCENERY")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok());
        let index = chosen
            .or_else(|| {
                (0..runtime.scenery.len())
                    .filter(|i| {
                        matches!(runtime.scenery_statics.get(*i), Some(Some(_)))
                            && !runtime.scenery_removed.contains(i)
                    })
                    .filter(|i| {
                        // A building's size: 6 to 40 m across, under 40 m high.
                        let p = &runtime.scenery[*i];
                        let (w, d) = (p.max.x - p.min.x, p.max.z - p.min.z);
                        w.min(d) >= 600.0 && w.max(d) <= 4_000.0 && p.max.y - p.min.y <= 4_000.0
                    })
                    .min_by(|a, b| {
                        let d = |i: usize| {
                            let p = &runtime.scenery[i];
                            ((p.min.x + p.max.x) * 0.5 - start.x)
                                .hypot((p.min.z + p.max.z) * 0.5 - start.z)
                        };
                        d(*a).total_cmp(&d(*b))
                    })
            })
            .ok_or("no static object to blow up")?;
        Some(index)
    } else {
        None
    };
    // Before a building: beyond its box's edge, on the side the player
    // started on.
    let me = match scenery {
        Some(index) => {
            let p = &client.runtime.scenery[index];
            let centre = ((p.min.x + p.max.x) * 0.5, (p.min.z + p.max.z) * 0.5);
            let reach = (p.max.x - p.min.x).max(p.max.z - p.min.z) * 0.5;
            let (dx, dz) = (start.x - centre.0, start.z - centre.1);
            let length = dx.hypot(dz).max(1.0);
            let out = reach + lever("MERCS_DEBRIS_REVIEW_RANGE", 20.0) * 100.0;
            let (x, z) = (centre.0 + dx / length * out, centre.1 + dz / length * out);
            Vector3 {
                x,
                y: client.runtime.support.height_below(x, z, 1.0e6),
                z,
            }
        }
        None => start,
    };
    let heading = stood
        .map_or(client.runtime.pilots[0].mech.heading_degrees, |(_, _, h)| h)
        .to_radians();
    let range = lever("MERCS_DEBRIS_REVIEW_RANGE", 20.0) * 100.0;
    let code = lever("MERCS_DEBRIS_REVIEW_CODE", 11.0) as i32;
    let (x, z) = (me.x + heading.sin() * range, me.z + heading.cos() * range);
    let y = client.runtime.support.height_below(x, z, 1.0e6);
    let mech = std::env::var("MERCS_DEBRIS_REVIEW_TARGET").is_ok_and(|t| t.trim() == "mech");
    let slot = if mech {
        Some(
            (0..client.runtime.ai.len())
                .find(|slot| {
                    let actor = &client.runtime.ai[*slot];
                    let m = &actor.mech;
                    let named = std::env::var("MERCS_DEBRIS_REVIEW_CHASSIS").map_or(true, |name| {
                        client
                            .actor_chassis
                            .get(actor.actor_index)
                            .is_some_and(|chassis| chassis.contains(name.trim()))
                    });
                    named && m.is_mech() && !m.flies() && !m.destroyed
                })
                .ok_or("no AI Mech in this mission")?,
        )
    } else {
        None
    };
    // The Mech stands there facing the player, its body origin the burst's
    // height; or turned `_BEARING` from it, its torso `_TWIST`, its legs
    // walking at `_WALK`.
    let face = (me.x - x).atan2(me.z - z).to_degrees() + lever("MERCS_DEBRIS_REVIEW_BEARING", 0.0);
    let twist = std::env::var("MERCS_DEBRIS_REVIEW_TWIST")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok());
    let walk = std::env::var("MERCS_DEBRIS_REVIEW_WALK")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok());
    let place = |client: &mut Client| {
        if let Some(slot) = slot {
            let m = &mut client.runtime.ai[slot].mech;
            m.position = Vector3 { x, y, z };
            m.integrated_position = m.position;
            m.heading_degrees = face;
            m.motion_x.velocity = 0.0;
            m.motion_z.velocity = 0.0;
            if let Some(twist) = twist {
                m.torso_pan_ramp.current = twist;
            }
            if let Some(walk) = walk {
                m.throttle_ramp.current = walk;
            }
        }
    };
    place(client);
    let at = match slot {
        Some(slot) => {
            let origin = client.runtime.ai[slot].mech.classic_origin();
            // `MERCS_DEBRIS_REVIEW_OUT`: how far in front of the body origin, metres.
            let back = lever("MERCS_DEBRIS_REVIEW_OUT", 1.5) * 100.0 / range.max(1.0);
            Vector3 {
                x: origin.x + (me.x - x) * back,
                y: std::env::var("MERCS_DEBRIS_REVIEW_AIM")
                    .ok()
                    .and_then(|v| v.trim().parse::<f32>().ok())
                    .map_or(origin.y, |m| y + m * 100.0),
                z: origin.z + (me.z - z) * back,
            }
        }
        None => match scenery {
            Some(index) => {
                let p = &client.runtime.scenery[index];
                Vector3 {
                    x: (p.min.x + p.max.x) * 0.5,
                    // A wall's hit 3 m over the player's ground, or at
                    // half its height if lower.
                    y: if wall {
                        (me.y + 300.0).min((p.min.y + p.max.y) * 0.5)
                    } else {
                        (p.min.y + p.max.y) * 0.5
                    },
                    z: (p.min.z + p.max.z) * 0.5,
                }
            }
            None => Vector3 { x, y, z },
        },
    };
    // The face found (`_FIND`), where it is, a wall's height and all.
    let at = found.unwrap_or(at);
    let target = Vector3 {
        y: if slot.is_some() || scenery.is_some() {
            at.y
        } else {
            y + 150.0
        },
        ..at
    };
    let times: Vec<f32> = std::env::var("MERCS_DEBRIS_REVIEW_AT")
        .unwrap_or_else(|_| "0,0.1,0.25,0.5,1,2,5,20".into())
        .split(',')
        .filter_map(|t| t.trim().parse().ok())
        .collect();
    let mut due: Vec<(u32, String)> = times
        .iter()
        .map(|s| {
            (
                SPAWN_TICK + (s * STEPS_PER_SECOND).round() as u32,
                format!("debris-{:05}.png", (s * 1_000.0).round() as u32),
            )
        })
        .collect();
    due.push((SPAWN_TICK - 1, "debris-before.png".into()));
    due.sort();
    let last = due.last().map_or(SPAWN_TICK, |(tick, _)| *tick);
    println!(
        "debris review: code {code} {} at ({:.0}, {:.0}, {:.0}), {:.0} m ahead",
        if slot.is_some() {
            "on a Mech's body"
        } else if scenery.is_some() && wall {
            "on a static object's face"
        } else if scenery.is_some() {
            "(a static object blown up)"
        } else {
            "on the ground"
        },
        at.x,
        at.y,
        at.z,
        range / 100.0
    );
    if let Some(slot) = slot {
        let actor = client.runtime.ai[slot].actor_index;
        println!(
            "debris review: the target is {}",
            client.actor_chassis.get(actor).map_or("?", String::as_str)
        );
    }
    let mut out = Outcome {
        at: [at.x, at.y, at.z],
        ..Outcome::default()
    };
    let mut pictures = Pictures::new(client)?;
    let idle = ActionState::default();
    // `MERCS_DEBRIS_REVIEW_VIEWS=chase,side` (ADR 0239): each frame from the
    // chase view (`chase-<frame>`) and from the side (`side-<frame>`,
    // `MERCS_DEBRIS_REVIEW_SIDE` metres, 14, square to the shot's line, a
    // little over the point, looking at where the round struck) as well.
    let views = std::env::var("MERCS_DEBRIS_REVIEW_VIEWS").unwrap_or_default();
    let side = lever("MERCS_DEBRIS_REVIEW_SIDE", 14.0) * 100.0;
    let mut struck: Option<Vector3> = None;
    // (The review's pictures do not show the palette, so not the nuke's
    // white-out: the window does.)
    let nuke = code == crate::debris::NUKE_INDEX as i32 && slot.is_none() && scenery.is_none();
    let weapon = std::env::var("MERCS_DEBRIS_REVIEW_WEAPON")
        .ok()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty() && (scenery.is_none() || wall));
    for tick in 0..=last {
        place(client);
        stand(client, me.x, me.z, target);
        aim(client, target);
        for (_, name) in due.iter().filter(|(t, _)| *t == tick) {
            let cards = client
                .runtime
                .effects
                .live()
                .filter(|e| e.index == crate::debris::BURST_INDEX)
                .count();
            println!(
                "debris review: tick {tick}: {} thrown parts live, {} kept, {} explosions, {} hits, HUD glitch {:.2} (a PPC passing {:.2}), {} missile trails, {} flamer fires",
                client.runtime.effects.parts().len(),
                client.debris.ghosts(client.runtime.tick).len(),
                client.debris.blasts(),
                client.debris.hits(),
                client.hud_static.now(),
                crate::bolts::passing(&client.runtime),
                client.missile_trails.paths(),
                client
                    .runtime
                    .effects
                    .live()
                    .filter(|e| e.index == crate::debris::FLAMER_FIRE)
                    .count()
            );
            println!(
                "debris review: tick {tick}: {cards} cards live, {} throws (ground, armour, building, rubble {:?}), {} blast marks, chunks (blowouts, chunks, dust) {:?}",
                client.debris.throws(),
                client.debris.tally(),
                client.debris.marks(),
                client.debris.chunks()
            );
            out.cards = out.cards.max(cards);
            out.throws = out.throws.max(client.debris.throws());
            out.written += pictures.take(client, name);
            if views.contains("chase") {
                out.written += pictures.take_view(
                    client,
                    &format!("chase-{name}"),
                    mercs_render::camera::ViewMode::Chase,
                );
            }
            if views.contains("side") {
                let point = struck.unwrap_or(at);
                let eye = side_eye(client, point, side);
                let look = mercs_render::math::Vec3::new(point.x, point.y + 100.0, point.z);
                client.review_camera = Some(mercs_render::camera::Placement::at(eye, look));
                out.written += pictures.take_view(
                    client,
                    &format!("side-{name}"),
                    mercs_render::camera::ViewMode::Chase,
                );
                client.review_camera = None;
            }
            // `MERCS_DEBRIS_REVIEW_CHASE=1`: the frame before the burst from
            // the chase view as well (the desert city's street stills, ADR
            // 0180).
            if tick == SPAWN_TICK - 1
                && std::env::var("MERCS_DEBRIS_REVIEW_CHASE").is_ok_and(|v| v.trim() == "1")
            {
                out.written += pictures.take_view(
                    client,
                    "debris-before-chase.png",
                    mercs_render::camera::ViewMode::Chase,
                );
            }
        }
        // After the tick's frames: a frame shows the state the simulation
        // last stepped to, never a spawn or kill it has yet to step.
        if tick == SPAWN_TICK {
            let kill = std::env::var("MERCS_DEBRIS_REVIEW_KILL").is_ok_and(|v| v.trim() == "1");
            if let (Some(slot), true) = (slot, kill) {
                let torso = mercs_sim::damage::BodyLocation::CenterTorso as usize;
                client.runtime.ai[slot].mech.sections[torso].internal = 0.0;
                out.spawned = "the Mech killed".to_owned();
                println!("debris review: tick {tick}: the Mech's centre torso taken to nothing");
            } else if let Some(index) = scenery.filter(|_| !wall) {
                let p = client.runtime.scenery[index];
                let destroyed = client.runtime.destroy_static_for_review(index);
                out.spawned = format!("scenery {index} destroyed: {destroyed}");
                println!(
                    "debris review: tick {tick}: scenery {index}, {:.1} x {:.1} x {:.1} m, destroyed: {destroyed}",
                    (p.max.x - p.min.x) / 100.0,
                    (p.max.y - p.min.y) / 100.0,
                    (p.max.z - p.min.z) / 100.0
                );
            } else if let Some(name) = weapon.as_deref() {
                // `MERCS_DEBRIS_REVIEW_MISS=<m>`: aimed that far to the
                // right of the point (a near miss past the Mech target).
                let miss = lever("MERCS_DEBRIS_REVIEW_MISS", 0.0) * 100.0;
                let heading = client.runtime.pilots[0].mech.heading_degrees.to_radians();
                let aim = Vector3 {
                    x: at.x + heading.cos() * miss,
                    y: at.y,
                    z: at.z - heading.sin() * miss,
                };
                // `MERCS_DEBRIS_REVIEW_INCOMING=1`: from 9 m over the point
                // at the player instead, missing him by `_MISS` to his right
                // (a PPC passing close, its static on his displays).
                let incoming =
                    std::env::var("MERCS_DEBRIS_REVIEW_INCOMING").is_ok_and(|v| v.trim() == "1");
                // `MERCS_DEBRIS_REVIEW_HIGH=<m>`: from that much over the
                // arm's mount (a hit from above).
                let high = lever("MERCS_DEBRIS_REVIEW_HIGH", 0.0) * 100.0;
                out.spawned = if incoming {
                    let me = client.runtime.pilots[0].mech.position;
                    let from = Vector3 {
                        x: at.x,
                        y: at.y + 900.0,
                        z: at.z,
                    };
                    let past = Vector3 {
                        x: me.x + heading.cos() * miss - heading.sin() * 3_000.0,
                        y: me.y + 600.0,
                        z: me.z - heading.sin() * miss - heading.cos() * 3_000.0,
                    };
                    fire_between(client, name, from, past, Some(u32::MAX))
                } else if high != 0.0 {
                    let me = client.runtime.pilots[0].mech.position;
                    let from = Vector3 {
                        x: me.x + heading.cos() * 600.0,
                        y: me.y + 900.0 + high,
                        z: me.z - heading.sin() * 600.0,
                    };
                    fire_between(client, name, from, aim, None)
                } else {
                    let rounds = lever("MERCS_DEBRIS_REVIEW_ROUNDS", 1.0).max(1.0) as u32;
                    for k in 1..rounds {
                        let (a, b) = ((k as f32 * 2.4).sin(), (k as f32 * 1.7).cos());
                        let spread = Vector3 {
                            x: aim.x + heading.cos() * a * 150.0,
                            y: aim.y + b * 150.0,
                            z: aim.z - heading.sin() * a * 150.0,
                        };
                        fire(client, name, spread);
                    }
                    fire(client, name, aim)
                };
                println!("debris review: tick {tick}: fired {}", out.spawned);
            } else if nuke {
                // The nuke as a script fires it: its sweep and its sound.
                client.runtime.fire_scripted_nuke(at);
                out.spawned = "the scripted nuke".to_owned();
                println!("debris review: tick {tick}: the scripted nuke fired");
            } else {
                let answer = client.runtime.effects.spawn(code, at, None);
                out.spawned = format!("{answer:?}");
                println!("debris review: tick {tick}: the pool answered {answer:?}");
            }
        }
        // `MERCS_DEBRIS_REVIEW_SALVO=<n>`: n impacts of the code, the
        // first at the spawn and the rest over the half second after it,
        // each up to 4 m from the point, as a salvo lands.
        let salvo = lever("MERCS_DEBRIS_REVIEW_SALVO", 1.0).max(1.0) as u32;
        if salvo > 1 && slot.is_none() && scenery.is_none() && tick > SPAWN_TICK {
            let gap = (90 / (salvo - 1)).max(1);
            let k = (tick - SPAWN_TICK) / gap;
            if (tick - SPAWN_TICK) % gap == 0 && k < salvo {
                let (a, b) = ((k as f32 * 2.4).sin(), (k as f32 * 1.7).cos());
                let (x, z) = (at.x + a * 400.0, at.z + b * 400.0);
                let y = client.runtime.support.height_below(x, z, 1.0e6);
                if let Some(name) = weapon.as_deref() {
                    let fired = fire(client, name, Vector3 { x, y, z });
                    println!("debris review: tick {tick}: salvo round {k}: {fired}");
                } else {
                    let answer = client
                        .runtime
                        .effects
                        .spawn(code, Vector3 { x, y, z }, None);
                    println!("debris review: tick {tick}: salvo impact {k}: {answer:?}");
                }
            }
        }
        client.step(&idle);
        client.leave_cockpit_due();
        for (k, impact) in client.runtime.step_impacts.iter().enumerate() {
            // Where the hull is drawn struck (ADR 0239's fourth part).
            let hull = client.debris.hull.get(k).copied().flatten();
            if let Some(hit) = hull {
                let gap = ((hit.at[0] - f64::from(impact.position.x)).powi(2)
                    + (hit.at[1] - f64::from(impact.position.y)).powi(2)
                    + (hit.at[2] - f64::from(impact.position.z)).powi(2))
                .sqrt();
                println!(
                    "debris review: tick {}: the hull's answer {:?} at ({:.0}, {:.0}, {:.0}), {:.2} m from the impact's place, normal {:?}",
                    tick + 1,
                    hit.how,
                    hit.at[0],
                    hit.at[1],
                    hit.at[2],
                    gap / 100.0,
                    hit.normal.map(|c| (c * 1_000.0).round() / 1_000.0)
                );
            }
            // (The side view looks at the impact's own place, the hull's
            // answer or not, so a frame off and on is framed alike.)
            if struck.is_none() {
                struck = Some(impact.position);
            }
            // The surface's normal the debris draws it about (ADR 0239).
            let normal = crate::debris::impact_normal(&client.runtime, impact);
            println!(
                "debris review: tick {}: the impact's normal {:?} ({:.1} degrees from up)",
                tick + 1,
                normal.map(|n| n.map(|c| (c * 1_000.0).round() / 1_000.0)),
                normal.map_or(0.0, |n| n[1].clamp(-1.0, 1.0).acos().to_degrees())
            );
            println!(
                "debris review: tick {} (the mission's {}): impact on target {:#x}, weapon type {}, effect {}, damage {}, at ({:.0}, {:.0}, {:.0}), class {:?}",
                tick + 1,
                client.runtime.tick,
                impact.target,
                impact.weapon_type,
                impact.impact_effect,
                impact.damage,
                impact.position.x,
                impact.position.y,
                impact.position.z,
                crate::debris::chunks::Class::of(
                    impact.weapon_type,
                    impact.impact_effect,
                    impact.damage
                )
            );
        }
    }
    pictures.give_back(client);
    Ok(out)
}

/// **One round of the catalog's weapon `name` fired at `to`**, from 9 m
/// up and 6 m to the player's right (an arm's mount, so its flight is seen
/// along its length from the cockpit), as one of its shots leaves the barrel: its velocity,
/// damage, impact and type the record's, paced as the mission's weapons are
/// (`RULE` 81).
pub(super) fn fire(client: &mut Client, name: &str, to: Vector3) -> String {
    let me = client.runtime.pilots[0].mech.position;
    let heading = client.runtime.pilots[0].mech.heading_degrees.to_radians();
    let from = Vector3 {
        x: me.x + heading.cos() * 600.0,
        y: me.y + 900.0,
        z: me.z - heading.sin() * 600.0,
    };
    fire_between(client, name, from, to, None)
}

/// **One round of the catalog's weapon `name` from `from` at `to`**, paced
/// as the mission's weapons are.
fn fire_between(
    client: &mut Client,
    name: &str,
    from: Vector3,
    to: Vector3,
    source: Option<u32>,
) -> String {
    let index = mercs_sim::weapon_catalog::index_of(name);
    let Some(class) = index.and_then(mercs_sim::weapon_catalog::class) else {
        return format!("no weapon {name} in the catalog");
    };
    let class = mercs_sim::weapons::paced(class, index, client.runtime.weapon_pace);
    let (dx, dy, dz) = (to.x - from.x, to.y - from.y, to.z - from.z);
    let length = (dx * dx + dy * dy + dz * dz).sqrt().max(1.0);
    let direction = Vector3 {
        x: dx / length,
        y: dy / length,
        z: dz / length,
    };
    // The player's own, or `u32::MAX`, the handle no actor holds, so an
    // incoming round may strike him.
    let source = source.unwrap_or_else(|| client.runtime.player_shot_source());
    let answer = client
        .runtime
        .projectiles
        .spawn(mercs_sim::projectiles::Spawn {
            target: None,
            position: from,
            velocity: class.launch_velocity(direction),
            acceleration: Vector3::default(),
            damage: class.damage_per_projectile,
            heat_payload: class.target_heat_payload,
            source,
            impact_effect: class.impact_effect,
            lifetime_ticks: class.lifetime_ticks,
            cadence_remainder: 0,
            weapon_type: class.weapon_type,
            streak: false,
            carries_light: true,
        });
    format!(
        "{name} ({} damage): {answer:?}",
        class.damage_per_projectile
    )
}

/// **`MERCS_DEBRIS_REVIEW_FIND=<least>-<most>`** (degrees; ADR 0239): the
/// nearest face leaning between them from level, more than 25 m off: first
/// along lines from 3 m over `from` every 5 degrees round, 5 degrees up,
/// level and 2, 8 and 15 degrees down, out to `MERCS_DEBRIS_REVIEW_FIND_REACH` metres (300),
/// against the scenery's faces as a shot meets them (a remade sheet, an
/// archive face set; not a structure's box); else the ground's own faces on a metre's grid within 150 m.
/// That point and its face's normal, facing back along the line.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn find_lean(client: &Client, from: Vector3) -> Option<(Vector3, Vector3)> {
    let text = std::env::var("MERCS_DEBRIS_REVIEW_FIND").ok()?;
    let (least, most) = text.trim().split_once('-')?;
    let (least, most): (f32, f32) = (least.trim().parse().ok()?, most.trim().parse().ok()?);
    let reach = lever("MERCS_DEBRIS_REVIEW_FIND_REACH", 300.0) * 100.0;
    let runtime = &client.runtime;
    let eye = Vector3 {
        y: from.y + 300.0,
        ..from
    };
    let lean = |n: Vector3| n.y.clamp(-1.0, 1.0).acos().to_degrees();
    let mut best: Option<(f32, Vector3, Vector3)> = None;
    for turn in 0..72 {
        for down in [-5.0_f32, 0.0, 2.0, 8.0, 15.0] {
            let (h, p) = ((turn as f32 * 5.0).to_radians(), down.to_radians());
            let d = Vector3 {
                x: h.sin() * p.cos(),
                y: -p.sin(),
                z: h.cos() * p.cos(),
            };
            let to = Vector3 {
                x: eye.x + d.x * reach,
                y: eye.y + d.y * reach,
                z: eye.z + d.z * reach,
            };
            // The nearest face the line enters, of any piece of scenery.
            let mut met: Option<(f32, Vector3)> = None;
            // (A face's polygons: a remade sheet's or an archive face set's;
            // a structure's box is `_TARGET=wall`'s.)
            // `MERCS_DEBRIS_REVIEW_FIND_SHEETS=1`: a remade sheet's alone
            // (a target with its own grid).
            let sheets =
                std::env::var("MERCS_DEBRIS_REVIEW_FIND_SHEETS").is_ok_and(|v| v.trim() == "1");
            for target in runtime.scenery.iter().filter(|t| {
                t.polygons.is_some_and(|range| {
                    !sheets || runtime.scenery_grids.contains_key(&range.start)
                })
            }) {
                if let Some(hit) = mercs_sim::projectiles::segment_hit_indexed(
                    eye,
                    to,
                    target,
                    &runtime.scenery_polygons,
                    &runtime.scenery_grids,
                ) && met.is_none_or(|(m, _)| hit.distance < m)
                {
                    met = Some((hit.distance, hit.normal));
                }
            }
            let Some((distance, mut n)) = met else {
                continue;
            };
            if n.x * d.x + n.y * d.y + n.z * d.z > 0.0 {
                n = Vector3 {
                    x: -n.x,
                    y: -n.y,
                    z: -n.z,
                };
            }
            // `MERCS_DEBRIS_REVIEW_FIND_TRACE=1`: every line's face.
            if std::env::var("MERCS_DEBRIS_REVIEW_FIND_TRACE").is_ok_and(|v| v.trim() == "1") {
                println!(
                    "debris review: line {turn} x5 deg, {down} deg down: a face at {:.0} m leaning {:.1}",
                    distance / 100.0,
                    lean(n)
                );
            }
            if distance > 2_500.0
                && (least..=most).contains(&lean(n))
                && best.is_none_or(|(b, ..)| distance < b)
            {
                let point = Vector3 {
                    x: eye.x + d.x * distance,
                    y: eye.y + d.y * distance,
                    z: eye.z + d.z * distance,
                };
                best = Some((distance, point, n));
            }
        }
    }
    if best.is_none() {
        let support = &runtime.support;
        let steps = 150;
        for i in -steps..=steps {
            for k in -steps..=steps {
                let (dx, dz) = (i as f32 * 100.0, k as f32 * 100.0);
                let gap = dx.hypot(dz);
                if gap > 15_000.0 || best.is_some_and(|(b, ..)| gap >= b) {
                    continue;
                }
                let (x, z) = (from.x + dx, from.z + dz);
                let y = support.height_below(x, z, 1.0e6);
                let Some(n) = support.normal_at(x, z, y) else {
                    continue;
                };
                if (least..=most).contains(&lean(n)) {
                    best = Some((gap, Vector3 { x, y, z }, n));
                }
            }
        }
    }
    let (gap, point, normal) = best?;
    println!(
        "debris review: found a face leaning {:.1} degrees at ({:.0}, {:.0}, {:.0}), {:.0} m from the start, normal ({:.3}, {:.3}, {:.3})",
        lean(normal),
        point.x,
        point.y,
        point.z,
        gap / 100.0,
        normal.x,
        normal.y,
        normal.z
    );
    Some((point, normal))
}

/// **The side camera's eye** (ADR 0239): `side` from `point`, square to the
/// line from the player to it, a quarter of that over it and at least 3 m
/// over the ground; of the two sides and three distances (`side`, 0.7 and
/// 1.5 of it) the first whose line to the point no piece of scenery crosses.
fn side_eye(client: &Client, point: Vector3, side: f32) -> mercs_render::math::Vec3 {
    let runtime = &client.runtime;
    let me = runtime.pilots[0].mech.position;
    let (dx, dz) = (point.x - me.x, point.z - me.z);
    let l = dx.hypot(dz).max(1.0);
    let place = |sign: f32, reach: f32| {
        let (x, z) = (
            point.x - sign * dz / l * reach,
            point.z + sign * dx / l * reach,
        );
        let floor = runtime.support.height_below(x, z, 1.0e6) + 300.0;
        Vector3 {
            x,
            y: (point.y + reach * 0.25).max(floor),
            z,
        }
    };
    let clear = |eye: Vector3| {
        let length =
            ((point.x - eye.x).powi(2) + (point.y - eye.y).powi(2) + (point.z - eye.z).powi(2))
                .sqrt();
        runtime.scenery.iter().all(|target| {
            mercs_sim::projectiles::segment_hit_indexed(
                eye,
                point,
                target,
                &runtime.scenery_polygons,
                &runtime.scenery_grids,
            )
            .is_none_or(|hit| hit.distance > length - 200.0)
        })
    };
    let eye = [1.0, 0.7, 1.5]
        .into_iter()
        .flat_map(|k| [1.0, -1.0].map(|sign| place(sign, side * k)))
        .find(|eye| clear(*eye))
        .unwrap_or_else(|| place(1.0, side));
    mercs_render::math::Vec3::new(eye.x, eye.y, eye.z)
}
