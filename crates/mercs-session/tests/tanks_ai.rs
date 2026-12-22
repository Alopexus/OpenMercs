//! **Does an enemy AI Mech walk under a drawn tank on legs, and out again?**
//! (lane `wr7-tanks-ai`; a measure, not a gate: it asserts nothing about the
//! AI and changes nothing in the simulation.)
//!
//! `RULE` 123 (ADR 0245) lets a Mech walk under the tanks on legs
//! (`S_BLPGTA` in iva2scn1 / iva4scn1, `S_BLPGTB` in mcc4scn1 / mcc7scn1). The
//! player's walk was measured; the AI's was not (the enemy stood still: it
//! was `Unassigned`, the spawn state nothing runs for). This test flies a
//! scene headless with the game's own AI doing the walking: the AI Mech is
//! **placed** on one side of the tank on a line through it, the player (idle)
//! on the other side, the AI is given what the scene's own first record gives
//! it (state `attack`, the player its target; `MERCS_TA_ORDER=none` leaves it
//! to the scene), and then only the AI's own navigation runs.
//!
//! Per run, for each of `MERCS_TA_MODES` (`drawn` Enhanced, `boxed` the
//! control: `RULE` 123 off, `classic` Classic, and the counterfactuals
//! `classic-boxed`, `classic-round`, `classic-ground`, `classic-both`, `enhanced-recovered`,
//! `enhanced-level`: that one rule of that column moved), each of `MERCS_TA_LINES`
//! (`clear`: the line along x clear of the legs nearest the middle; `leg`:
//! the line through the thin leg nearest the middle; `block`: head on at the
//! widest shell that comes down to the floor; or a number of metres off the
//! clear line)
//! and each of `MERCS_TA_DIRS` (`e`: the AI starts west, `w`: east):
//!
//! - `TRACK` lines, every `MERCS_TA_EVERY` ticks (default 18, 0.1 s): the AI's
//!   place against the tank, support, manoeuvre arm, state, speed, the
//!   avoidance's cached object, what its level probe (the pass's own
//!   `segment_hit`, 40 m ahead, at the AI's height) meets in the drawn form
//!   and in the box, the line of fire to the player against the tank, contact;
//! - one `RESULT` line: whether it crossed, how long under, longest stand-
//!   still and its arm, the arms near the tank, contacts, support tally, shots
//!   through the shell.
//!
//! Environment: `MERCS_PRJ`, `MERCS_TA_SCENE` (default iva2scn1),
//! `MERCS_TA_POLY` (S_BLPGTA), `MERCS_TA_NTH` (0: which piece of that name,
//! scenery-index order), `MERCS_TA_AI` (AI slot; default the first AI Mech of
//! class 1 in a group other than the player's), `MERCS_TA_AI_OFFSET` and
//! `MERCS_TA_PLAYER_OFFSET` (metres off the box's edges, default 150 and
//! 150), `MERCS_TA_SECONDS` (default 120), `MERCS_TA_PLAYER` (the player's
//! chassis, default atlas), `MERCS_TA_HEAL` (1: the player's sections put
//! back every step), `MERCS_TA_ORDER` (`attack` | `none`).
//!
//! ```text
//! cargo test --release -p mercs-session --test tanks_ai -- --ignored --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, HashMap};

use mercs_app::sealed_boxes;
use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::{Rules, Ruleset};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::{MissionRuntime, SCENERY_TARGET_BASE};
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::{Target, segment_hit};

/// Updates a second.
const SECOND: f32 = 181.0;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_owned())
}

fn envf(name: &str, default: f32) -> f32 {
    std::env::var(name)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(default)
}

fn point(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3 { x, y, z }
}

/// Enhanced's rules but for `RULE` 123's column: the control, boxed.
fn boxed() -> Ruleset {
    Ruleset {
        rules: Rules {
            open_boxes: mercs_campaign::ruleset::OpenBoxes::Boxed,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    }
}

fn placements(
    bytes: &[u8],
    closure: &[(String, Vec<u8>)],
) -> HashMap<(String, i16), (String, i16)> {
    let group = mercs_formats::prj_directory::parse_group(bytes, "POLY").expect("POLY");
    let names: HashMap<u16, &str> = group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();
    let mut out = HashMap::new();
    for resource in mercs_assets::scene::resolve_closure(closure) {
        let Some(resolution) = &resource.resolution else {
            continue;
        };
        for placement in &resolution.placements {
            let record = &placement.record;
            let name = u16::try_from(record.geometry_id)
                .ok()
                .and_then(|id| names.get(&id))
                .map_or_else(|| format!("#{}", record.geometry_id), |n| (*n).to_owned());
            out.insert(
                (
                    resource.name.to_ascii_uppercase(),
                    record.authored_instance_key,
                ),
                (name, placement.node_kind),
            );
        }
    }
    out
}

fn drawn(world: &MissionWorld, pair: &(String, i16)) -> Vec<[Vector3; 3]> {
    let Some(range) = world.placement_faces.get(pair) else {
        return Vec::new();
    };
    let v = |p: &mercs_render::math::Vec3| Vector3 {
        x: p.x,
        y: p.y,
        z: p.z,
    };
    let mut out = Vec::new();
    for face in &world.faces[range.clone()] {
        let corners = &face.positions[..face.corners];
        for i in 1..corners.len().saturating_sub(1) {
            out.push([v(&corners[0]), v(&corners[i]), v(&corners[i + 1])]);
        }
    }
    out
}

fn shell_boxes(triangles: &[[Vector3; 3]], seal: &sealed_boxes::Seal) -> Vec<(Vector3, Vector3)> {
    seal.shells
        .iter()
        .map(|shell| {
            let mut lo = point(f32::MAX, f32::MAX, f32::MAX);
            let mut hi = point(f32::MIN, f32::MIN, f32::MIN);
            for &t in &shell.triangles {
                for c in triangles[t] {
                    lo = point(lo.x.min(c.x), lo.y.min(c.y), lo.z.min(c.z));
                    hi = point(hi.x.max(c.x), hi.y.max(c.y), hi.z.max(c.z));
                }
            }
            (lo, hi)
        })
        .collect()
}

fn top_over(faces: &[[Vector3; 3]], x: f32, z: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for [a, b, c] in faces {
        let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
        if area.abs() <= f32::EPSILON {
            continue;
        }
        let u = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
        let v = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
        let w = 1.0 - u - v;
        if u < 0.0 || v < 0.0 || w < 0.0 {
            continue;
        }
        let y = u * a.y + v * b.y + w * c.y;
        best = Some(best.map_or(y, |b| b.max(y)));
    }
    best
}

struct Flight {
    runtime: MissionRuntime,
    world: MissionWorld,
    index: usize,
}

fn mission(
    bytes: &[u8],
    scene: &str,
    ruleset: Ruleset,
    chassis: &str,
    poly: &str,
    nth: usize,
) -> Flight {
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let arguments = vec![scene.to_owned()];
    let assembly::Started {
        mut runtime,
        mut report,
        world,
        scene,
        closure,
        ..
    } = assembly::start(bytes, &arguments, None, &rules, repairs, &mut ()).expect("the scene");
    let effects = assembly::bind_effects(bytes, &closure, &world);
    let _ = assembly::configure(
        bytes,
        &mut runtime,
        &mut report,
        &closure,
        &scene,
        &Some(chassis.to_owned()),
        &rules,
        &effects,
    );
    let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
    let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
    assembly::review_levers(&mut runtime);
    runtime.match_options.collision_damage = false;
    runtime.pilots[0].mech.power.state = mercs_sim::movement::power::RUNNING;
    let names = placements(bytes, &closure);
    let index = (0..world.scenery_keys.len())
        .filter(|&i| {
            names
                .get(&world.scenery_keys[i])
                .is_some_and(|(name, _)| name == poly)
        })
        .nth(nth)
        .unwrap_or_else(|| panic!("{scene} has no {poly} number {nth}"));
    Flight {
        runtime,
        world,
        index,
    }
}

fn place_actor(runtime: &mut MissionRuntime, index: usize, at: Vector3) {
    if let Some(placement) = runtime.actors.get_mut(index) {
        placement.x = at.x;
        placement.y = at.y;
        placement.z = at.z;
    }
    if let Some(Some(handle)) = runtime.actor_handles.get(index).copied() {
        runtime.world.set_position(handle, at);
    }
}

fn place_player(runtime: &mut MissionRuntime, at: Vector3, heading: f32) {
    {
        let pilot = &mut runtime.pilots[0];
        pilot.mech.position = at;
        pilot.mech.integrated_position = at;
        pilot.mech.heading_degrees = heading;
        pilot.mech.motion_x.velocity = 0.0;
        pilot.mech.motion_y.velocity = 0.0;
        pilot.mech.motion_z.velocity = 0.0;
        pilot.previous_position = at;
    }
    let index = runtime.pilots[0].actor_index.expect("a placed pilot");
    place_actor(runtime, index, at);
}

fn place_ai(runtime: &mut MissionRuntime, slot: usize, at: Vector3, heading: f32) {
    {
        let ai = &mut runtime.ai[slot];
        ai.mech.position = at;
        ai.mech.integrated_position = at;
        ai.mech.heading_degrees = heading;
        ai.mech.motion_x.velocity = 0.0;
        ai.mech.motion_y.velocity = 0.0;
        ai.mech.motion_z.velocity = 0.0;
        ai.previous_position = at;
    }
    let actor = runtime.ai[slot].actor_index;
    place_actor(runtime, actor, at);
}

fn ground(runtime: &MissionRuntime, x: f32, z: f32, floor: f32) -> f32 {
    runtime.support.height_below(x, z, floor + 1_000.0)
}

fn player_group(runtime: &MissionRuntime) -> Option<u8> {
    runtime
        .actor_handles
        .get(runtime.pilots[0].actor_index?)
        .copied()
        .flatten()
        .and_then(|h| runtime.world.actors.get(i32::from(h.slot())))
        .map(|a| a.group as u8)
}

#[derive(Default)]
struct Tally {
    support: BTreeMap<String, u32>,
    arms_near: BTreeMap<i16, u32>,
    arms_all: BTreeMap<i16, u32>,
    blocking: BTreeMap<String, u32>,
    probe_drawn_seen: u32,
    probe_box_seen: u32,
    contacts_world: u32,
    contacts_other: u32,
    under: u32,
    shots: u32,
    shots_through_drawn: u32,
    shots_through_box: u32,
    ai_fired_total: u64,
    scenery_impacts: u64,
    lifted_max: f32,
}

#[allow(clippy::too_many_lines)]
fn run(bytes: &[u8], mode: &str, line: &str, dir: &str) {
    let scene = env("MERCS_TA_SCENE", "iva2scn1");
    let poly = env("MERCS_TA_POLY", "S_BLPGTA");
    let nth = envf("MERCS_TA_NTH", 0.0) as usize;
    let ruleset = match mode {
        "boxed" => boxed(),
        "classic" => Ruleset::CLASSIC,
        // The counterfactuals: one column's rule put back or moved, the rest
        // as it was.
        "classic-boxed" => Ruleset {
            rules: Rules {
                open_boxes: mercs_campaign::ruleset::OpenBoxes::Boxed,
                ..Rules::CLASSIC
            },
            ..Ruleset::CLASSIC
        },
        "classic-round" => Ruleset {
            rules: Rules {
                ai_steering: mercs_campaign::ruleset::AiSteering::Round,
                ..Rules::CLASSIC
            },
            ..Ruleset::CLASSIC
        },
        "classic-ground" => Ruleset {
            rules: Rules {
                ai_probe: mercs_campaign::ruleset::AiProbe::Ground,
                ..Rules::CLASSIC
            },
            ..Ruleset::CLASSIC
        },
        "classic-both" => Ruleset {
            rules: Rules {
                ai_steering: mercs_campaign::ruleset::AiSteering::Round,
                ai_probe: mercs_campaign::ruleset::AiProbe::Ground,
                ..Rules::CLASSIC
            },
            ..Ruleset::CLASSIC
        },
        // RULE 132 put back: Classic's AI probes the drawn piece (today's
        // before the rule, `MERCS_OPEN_PROBE=drawn`).
        "classic-drawnprobe" => Ruleset {
            rules: Rules {
                open_probe: mercs_campaign::ruleset::OpenProbe::Drawn,
                ..Rules::CLASSIC
            },
            ..Ruleset::CLASSIC
        },
        "enhanced-recovered" => Ruleset {
            rules: Rules {
                ai_steering: mercs_campaign::ruleset::AiSteering::Recovered,
                ..Rules::ENHANCED
            },
            ..Ruleset::ENHANCED
        },
        "enhanced-level" => Ruleset {
            rules: Rules {
                ai_probe: mercs_campaign::ruleset::AiProbe::Level,
                ..Rules::ENHANCED
            },
            ..Ruleset::ENHANCED
        },
        _ => Ruleset::ENHANCED,
    };
    let chassis = env("MERCS_TA_PLAYER", "atlas");
    let mut f = mission(bytes, &scene, ruleset, &chassis, &poly, nth);
    let target = f.runtime.scenery[f.index];
    let box_only = Target {
        polygons: None,
        ..target
    };
    let floor = target.min.y;
    let triangles = drawn(&f.world, &f.world.scenery_keys[f.index]);
    let seal = sealed_boxes::seal_measured(&triangles).expect("drawn faces");
    let shells = shell_boxes(&triangles, &seal);
    let legs: Vec<(Vector3, Vector3)> = shells
        .iter()
        .copied()
        .filter(|(lo, _)| lo.y - floor < 100.0)
        .collect();
    let support_faces = sealed_boxes::open_form(&triangles, &seal).support;
    // The clear line along x: the widest lane between the shells that come
    // down to the floor (the z whose least gap to any of them is greatest),
    // the one nearest the tank's middle among those within 0.6 m of it.
    let middle_z = (target.min.z + target.max.z) / 2.0;
    let lanes: Vec<(f32, f32)> = (0..)
        .map(|k| target.min.z + 25.0 * k as f32)
        .take_while(|z| *z <= target.max.z)
        .map(|z| {
            let gap = legs
                .iter()
                .map(|(lo, hi)| (lo.z - z).max(z - hi.z))
                .fold(f32::MAX, f32::min);
            (z, gap)
        })
        .collect();
    let widest = lanes.iter().map(|l| l.1).fold(f32::MIN, f32::max);
    let best = (
        0.0,
        lanes
            .iter()
            .filter(|l| l.1 >= widest - 60.0)
            .map(|l| l.0)
            .min_by(|a, b| (a - middle_z).abs().total_cmp(&(b - middle_z).abs()))
            .unwrap_or(target.min.z),
    );
    println!(
        "LANE {scene}:{poly}#{nth}: the widest lane between the floor shells is {:.2} m wide (half-gap {:.2} m) at z {:.2} m",
        widest * 2.0 / 100.0,
        widest / 100.0,
        best.1 / 100.0
    );
    let clear_z = best.1;
    let line_z = match line {
        "clear" => clear_z,
        // The thin leg (under 8 m both ways) nearest the tank's middle in z.
        "leg" => {
            let middle = (target.min.z + target.max.z) / 2.0;
            legs.iter()
                .filter(|(lo, hi)| hi.x - lo.x < 800.0 && hi.z - lo.z < 800.0)
                .map(|(lo, hi)| (lo.z + hi.z) / 2.0)
                .min_by(|a, b| (a - middle).abs().total_cmp(&(b - middle).abs()))
                .unwrap_or(middle)
        }
        // Head on at the widest shell that comes down to the floor (the
        // central block).
        "block" => legs
            .iter()
            .max_by(|a, b| {
                ((a.1.x - a.0.x) * (a.1.z - a.0.z)).total_cmp(&((b.1.x - b.0.x) * (b.1.z - b.0.z)))
            })
            .map_or(clear_z, |(lo, hi)| (lo.z + hi.z) / 2.0),
        n => clear_z + n.parse::<f32>().unwrap_or(0.0) * 100.0,
    };
    let east = dir == "e";
    let ai_off = envf("MERCS_TA_AI_OFFSET", 150.0) * 100.0;
    let pl_off = envf("MERCS_TA_PLAYER_OFFSET", 150.0) * 100.0;
    let (ai_x, pl_x) = if east {
        (target.min.x - ai_off, target.max.x + pl_off)
    } else {
        (target.max.x + ai_off, target.min.x - pl_off)
    };
    let (ai_heading, pl_heading) = if east { (90.0, 270.0) } else { (270.0, 90.0) };
    let id = format!("{scene}:{poly}#{nth}:{mode}:{line}:{dir}");
    println!(
        "BOX {id}: x {:.2}..{:.2} z {:.2}..{:.2} floor {:.2} top {:.2} m; line z {:.2} (clear {:.2}); AI x {:.2}, player x {:.2}",
        target.min.x / 100.0,
        target.max.x / 100.0,
        target.min.z / 100.0,
        target.max.z / 100.0,
        floor / 100.0,
        target.max.y / 100.0,
        line_z / 100.0,
        clear_z / 100.0,
        ai_x / 100.0,
        pl_x / 100.0
    );
    for (k, (lo, hi)) in legs.iter().enumerate() {
        println!(
            "LEG {id} {k}: x {:.2}..{:.2} z {:.2}..{:.2} m",
            lo.x / 100.0,
            hi.x / 100.0,
            lo.z / 100.0,
            hi.z / 100.0
        );
    }
    println!(
        "FORM {id}: drawn polygons {} (the collider), open_boxes selects it {}",
        target.polygons.is_some(),
        f.world.open_boxes.contains(&f.index)
    );
    let runtime = &mut f.runtime;
    let pgroup = player_group(runtime);
    let slot = std::env::var("MERCS_TA_AI")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .or_else(|| {
            (0..runtime.ai.len()).find(|&k| {
                let ai = &runtime.ai[k];
                Some(ai.group) != pgroup
                    && ai.mech.spec.actor_class == 1
                    && ai.mech.spec.movement > 0
            })
        })
        .expect("an enemy AI Mech");
    let ai_at = point(ai_x, ground(runtime, ai_x, line_z, floor), line_z);
    let pl_at = point(pl_x, ground(runtime, pl_x, line_z, floor), line_z);
    place_player(runtime, pl_at, pl_heading);
    place_ai(runtime, slot, ai_at, ai_heading);
    let actor = runtime.ai[slot].actor_index;
    let handles = [
        runtime.actor_handles[runtime.pilots[0].actor_index.expect("player")],
        runtime.actor_handles[actor],
    ];
    let groups = [pgroup.unwrap_or(0), runtime.ai[slot].group];
    for (h, g) in handles.iter().zip([groups[1], groups[0]]) {
        if let Some(h) = h {
            runtime.world.mark_discovered(*h, g);
            if let Some(flags) = runtime.world.flags(*h) {
                runtime
                    .world
                    .set_flags(*h, flags | mercs_sim::sensors::ContactFlags::IDENTIFIED);
            }
        }
    }
    println!(
        "AI {id}: slot {slot} group {} class {} {} t movement {} radius {:.1} m, state at the start {} (12 = unassigned), at ({:.2}, {:.2}) heading {ai_heading}",
        runtime.ai[slot].group,
        runtime.ai[slot].mech.spec.actor_class,
        runtime.ai[slot].mech.spec.tonnage,
        runtime.ai[slot].mech.spec.movement,
        runtime.ai[slot].mech.spec.collision_radius / 100.0,
        runtime.ai[slot].rules.state,
        ai_at.x / 100.0,
        ai_at.z / 100.0
    );
    if env("MERCS_TA_ORDER", "attack") == "attack" {
        // A scene's first records park every group in `dead` (dormant, the
        // reactor down) for a step or two, and a reserve group stays so until
        // a later record releases it: let those steps run, then do what the
        // releasing record does (clear the dormant bit, the lifecycle back to
        // `OFF`: `wake_actor` in the runtime's own tests) and give the order.
        for _ in 0..8 {
            let _ = runtime.step(&MechInput::default());
        }
        let before = (
            runtime.ai[slot].rules.state,
            runtime.ai[slot].mech.power.state,
        );
        if let Some(h) = handles[1]
            && let Some(actor) = runtime.world.actors.get_mut(i32::from(h.slot()))
        {
            actor.flags = actor
                .flags
                .without(mercs_sim::sensors::ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED);
        }
        runtime.ai[slot].mech.power = mercs_sim::movement::PowerState::default();
        if let Some(h) = handles[0] {
            let ai = &mut runtime.ai[slot];
            let moved = mercs_sim::ai_rules::enter_state(
                &mut ai.rules,
                &ai.layers,
                mercs_sim::ai::AiState::Attack as i16,
                h.0,
                mercs_sim::ai_rules::OnEntry::Clear,
            );
            println!(
                "ORDER {id}: after 8 steps the AI was in state {} (power {}), woken, ordered to attack the player, entered {moved}",
                before.0, before.1
            );
        }
    }
    let every = envf("MERCS_TA_EVERY", 18.0).max(1.0) as i32;
    let end = (envf("MERCS_TA_SECONDS", 120.0) * SECOND) as i32;
    let idle = MechInput::default();
    let mut tally = Tally::default();
    let mut last_sample = ai_at;
    // Stand-still stretches: (start tick, arm at the start, blocking at the
    // start) while the speed over a sample stays under 1 m/s.
    let mut still: Option<(i32, i16, String)> = None;
    let mut stills: Vec<(f32, f32, i16, String, bool)> = Vec::new();
    let mut crossed: Option<f32> = None;
    let mut entered: Option<f32> = None;
    let mut left: Option<f32> = None;
    let mut least_player = f32::MAX;
    let mut player_dead_at: Option<f32> = None;
    let mut ai_dead_at: Option<f32> = None;
    let mut ai_fired_prev_tick = false;
    let start = runtime.tick;
    // The player is the AI's order's object and stands idle: its sections are
    // put back after every step (`MERCS_TA_HEAL=0` for none), or the AI's
    // fire ends the run (state `idle`) before it has crossed.
    let heal = env("MERCS_TA_HEAL", "1") == "1";
    let healed = runtime.pilots[0].mech.sections;
    let far_edge = if east {
        target.max.x + 500.0
    } else {
        target.min.x - 500.0
    };
    let mut last_inside = false;
    let mut pushing_samples = 0u32;
    let mut pushing_reported = false;
    for _ in 0..end {
        let report = runtime.step(&idle);
        if heal {
            runtime.pilots[0].mech.sections = healed;
        }
        tally.ai_fired_total += report.ai_fired;
        tally.scenery_impacts += report.scenery_impacts;
        let tick = runtime.tick - start;
        let t = tick as f32 / SECOND;
        let a = &runtime.ai[slot];
        let p = a.mech.position;
        let pl = runtime.pilots[0].mech.position;
        if runtime.pilots[0].mech.destroyed && player_dead_at.is_none() {
            player_dead_at = Some(t);
        }
        if a.mech.destroyed && ai_dead_at.is_none() {
            ai_dead_at = Some(t);
        }
        let inside =
            p.x > target.min.x && p.x < target.max.x && p.z > target.min.z && p.z < target.max.z;
        if inside {
            tally.under += 1;
            if entered.is_none() {
                entered = Some(t);
            }
        } else if last_inside && left.is_none() {
            left = Some(t);
        }
        last_inside = inside;
        if crossed.is_none() && ((east && p.x > far_edge) || (!east && p.x < far_edge)) {
            crossed = Some(t);
        }
        least_player = least_player.min((p.x - pl.x).hypot(p.z - pl.z));
        let near = p.x > target.min.x - 3_000.0
            && p.x < target.max.x + 3_000.0
            && p.z > target.min.z - 3_000.0
            && p.z < target.max.z + 3_000.0;
        let arm = a.manoeuvre.current;
        *tally.arms_all.entry(arm).or_default() += 1;
        if near {
            *tally.arms_near.entry(arm).or_default() += 1;
        }
        let collided = a.collision.collided();
        if collided {
            if a.collision.partner.is_none() {
                tally.contacts_world += 1;
            } else {
                tally.contacts_other += 1;
            }
        }
        let fired = report.ai_fired > 0;
        if fired {
            let from = point(p.x, p.y + 400.0, p.z);
            let to = point(pl.x, pl.y + 400.0, pl.z);
            tally.shots += 1;
            if segment_hit(from, to, &target, &runtime.scenery_polygons).is_some() {
                tally.shots_through_drawn += 1;
            }
            if segment_hit(from, to, &box_only, &[]).is_some() {
                tally.shots_through_box += 1;
            }
        }
        ai_fired_prev_tick = fired || ai_fired_prev_tick;
        let ground_y = ground(runtime, p.x, p.z, floor);
        let top = if inside {
            top_over(&support_faces, p.x, p.z)
        } else {
            None
        };
        let lifted = p.y - ground_y;
        let support = if top.is_some_and(|t| (p.y - t).abs() < 60.0) {
            "tank-top"
        } else if lifted.abs() <= 60.0 {
            "ground"
        } else if lifted > 60.0 && inside {
            "lifted-under"
        } else if lifted > 60.0 {
            "lifted"
        } else {
            "below"
        };
        if inside {
            tally.lifted_max = tally.lifted_max.max(lifted);
        }
        *tally.support.entry(support.to_owned()).or_default() += 1;
        if tick % every != 0 {
            continue;
        }
        let dt = every as f32 / SECOND;
        let speed = (p.x - last_sample.x).hypot(p.z - last_sample.z) / 100.0 / dt;
        last_sample = p;
        let blocking = match a.avoidance.blocking {
            None => "none".to_owned(),
            Some(id) if id == SCENERY_TARGET_BASE + f.index as u32 => "TANK".to_owned(),
            Some(id) if id >= SCENERY_TARGET_BASE => {
                format!("scenery{}", id - SCENERY_TARGET_BASE)
            }
            Some(id) => format!("actor{id}"),
        };
        *tally.blocking.entry(blocking.clone()).or_default() += 1;
        // The pass's own probe, level at the AI's height, 40 m ahead.
        let h = a.mech.heading_degrees.to_radians();
        let ahead = point(p.x + h.sin() * 4_000.0, p.y, p.z + h.cos() * 4_000.0);
        let seen = |t: &Target, polys: &[[Vector3; 3]]| {
            segment_hit(p, ahead, t, polys).map(|hit| hit.distance / 100.0)
        };
        let drawn_seen = seen(&target, &runtime.scenery_polygons);
        let box_seen = seen(&box_only, &[]);
        tally.probe_drawn_seen += u32::from(drawn_seen.is_some());
        tally.probe_box_seen += u32::from(box_seen.is_some());
        let from = point(p.x, p.y + 400.0, p.z);
        let to = point(pl.x, pl.y + 400.0, pl.z);
        let los = segment_hit(from, to, &target, &runtime.scenery_polygons).is_some();
        // Pushing: still, throttle up, in contact with the world, for 5 s:
        // once, the level probe at several heights over the feet, 40 m
        // ahead, against the drawn form and the box (what hides the wall
        // from the probe, if something does).
        if speed < 1.0 && a.input.throttle >= 0.5 && collided && a.collision.partner.is_none() {
            pushing_samples += 1;
        } else {
            pushing_samples = 0;
        }
        if pushing_samples >= 50 && !pushing_reported {
            pushing_reported = true;
            let mut heights = Vec::new();
            for up in [0.0f32, 10.0, 50.0, 100.0, 200.0, 400.0, 800.0] {
                let (from, to) = (point(p.x, p.y + up, p.z), point(ahead.x, p.y + up, ahead.z));
                heights.push(format!(
                    "+{:.1} m: drawn {} box {}",
                    up / 100.0,
                    segment_hit(from, to, &target, &runtime.scenery_polygons)
                        .map_or("-".to_owned(), |h| format!("{:.2}", h.distance / 100.0)),
                    segment_hit(from, to, &box_only, &[])
                        .map_or("-".to_owned(), |h| format!("{:.2}", h.distance / 100.0)),
                ));
            }
            println!(
                "PUSH {id}: at t {t:.1} s at ({:.2}, {:.2}) heading {:.0}, floor {:.2} m, the tank's lowest face {:.2} m; level probes over the feet: {}",
                p.x / 100.0,
                p.z / 100.0,
                a.mech.heading_degrees,
                floor / 100.0,
                triangles
                    .iter()
                    .flat_map(|t| t.iter().map(|c| c.y))
                    .fold(f32::MAX, f32::min)
                    / 100.0,
                heights.join("; ")
            );
        }
        // A stand-still stretch.
        let is_still = speed < 1.0 && !a.mech.destroyed;
        match (&still, is_still) {
            (None, true) => still = Some((tick, arm, blocking.clone())),
            (Some((s, sarm, sblock)), false) => {
                let len = (tick - s) as f32 / SECOND;
                if len >= 3.0 {
                    stills.push((*s as f32 / SECOND, len, *sarm, sblock.clone(), near));
                }
                still = None;
            }
            _ => {}
        }
        println!(
            "TRACK {id} t {t:.1} x {:.2} z {:.2} y {:.2} lift {:.2} sup {support} in {} arm {arm} req {} st {} v {speed:.2} thr {:.2} hdg {:.0} dpl {:.1} avoid {blocking} side {} probe_drawn {} probe_box {} los {} contact {} fired {}",
            p.x / 100.0,
            p.z / 100.0,
            p.y / 100.0,
            lifted / 100.0,
            u8::from(inside),
            a.manoeuvre.request,
            a.rules.state,
            a.input.throttle,
            a.mech.heading_degrees,
            (p.x - pl.x).hypot(p.z - pl.z) / 100.0,
            a.avoidance.side,
            drawn_seen.map_or("-".to_owned(), |d| format!("{d:.1}")),
            box_seen.map_or("-".to_owned(), |d| format!("{d:.1}")),
            if los { "TANK" } else { "clear" },
            u8::from(collided),
            u8::from(ai_fired_prev_tick),
        );
        ai_fired_prev_tick = false;
        if ai_dead_at.is_some() && player_dead_at.is_some() {
            break;
        }
    }
    if let Some((s, sarm, sblock)) = still {
        let len = (runtime.tick - start - s) as f32 / SECOND;
        if len >= 3.0 {
            stills.push((s as f32 / SECOND, len, sarm, sblock, true));
        }
    }
    let p = runtime.ai[slot].mech.position;
    let fmt_opt = |o: Option<f32>| o.map_or("never".to_owned(), |t| format!("{t:.1} s"));
    println!(
        "RESULT {id}: crossed to 5 m past the far edge {}; first under {}; first out {}; ticks under {:.1} s; least to the player {:.1} m; ends at ({:.2}, {:.2}) y {:.2}, state {}, arm {}; player destroyed {}, AI destroyed {}",
        fmt_opt(crossed),
        fmt_opt(entered),
        fmt_opt(left),
        tally.under as f32 / SECOND,
        least_player / 100.0,
        p.x / 100.0,
        p.z / 100.0,
        p.y / 100.0,
        runtime.ai[slot].rules.state,
        runtime.ai[slot].manoeuvre.current,
        fmt_opt(player_dead_at),
        fmt_opt(ai_dead_at)
    );
    let secs = |n: u32| n as f32 / SECOND;
    let arms = |m: &BTreeMap<i16, u32>| {
        m.iter()
            .map(|(k, v)| format!("{k}:{:.1}", secs(*v)))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let sup = tally
        .support
        .iter()
        .map(|(k, v)| format!("{k}:{:.1}", secs(*v)))
        .collect::<Vec<_>>()
        .join(" ");
    let blk = tally
        .blocking
        .iter()
        .map(|(k, v)| format!("{k}:{v}"))
        .collect::<Vec<_>>()
        .join(" ");
    println!(
        "TALLY {id}: arms near the tank (30 m) [{}]; arms all [{}]; support [{sup}] (lifted most under it {:.2} m); avoidance cached object per sample [{blk}]; probe sees the tank in {} samples drawn, {} as a box; contacts with the world {:.2} s, with actors {:.2} s; AI fired {} ticks ({} weapon events), shots whose line to the player crosses the drawn tank {}, the box {}; scenery impacts {}",
        arms(&tally.arms_near),
        arms(&tally.arms_all),
        tally.lifted_max / 100.0,
        tally.probe_drawn_seen,
        tally.probe_box_seen,
        secs(tally.contacts_world),
        secs(tally.contacts_other),
        tally.shots,
        tally.ai_fired_total,
        tally.shots_through_drawn,
        tally.shots_through_box,
        tally.scenery_impacts
    );
    for (s, len, arm, blk, near) in &stills {
        println!(
            "STILL {id}: from {s:.1} s for {len:.1} s, arm {arm}, avoidance {blk}, near the tank {near}"
        );
    }
    if stills.is_empty() {
        println!("STILL {id}: none of 3 s or more");
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn an_ai_mech_walks_under_a_tank_on_legs() {
    let bytes = archive();
    let modes = env("MERCS_TA_MODES", "drawn,boxed,classic");
    let lines = env("MERCS_TA_LINES", "clear,leg");
    let dirs = env("MERCS_TA_DIRS", "e,w");
    for mode in modes.split(',') {
        for line in lines.split(',') {
            for dir in dirs.split(',') {
                run(&bytes, mode.trim(), line.trim(), dir.trim());
            }
        }
    }
}
