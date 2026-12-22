//! **An AI Mech keeps off the path of a ground vehicle it attacks** (`RULE`
//! 116, ADR 0237; the owner's checklist of 2026-12-06, of `tra3scn1`:
//! "ensuring that Dead-Eye keeps a minimum distance away from the path the
//! trucks are moving on so that he doesn't comedically trample and walk on
//! top of the trucks as he's destroying them", both presets).
//!
//! - `ai_mechs_against_ground_vehicles`: the census, every mission scene's
//!   AI Mechs whose group's records bind a static a path task carries, and
//!   which of those paths keep to the ground.
//! - `dead_eye_keeps_off_the_convoy`: `tra3scn1` with the player standing,
//!   the two trucks the player identifies in a flight marked identified at
//!   the ticks the owner's flight did (147.3 s and 160.3 s), Dead-Eye's
//!   attack measured under Enhanced, Classic and Enhanced with the charge (a
//!   Custom ruleset, the control).
//! - `dead_eye_fires_his_lasers` (`RULE` 119, ADR 0241): the same flight,
//!   his weapons' firing cycles by slot under the group trigger and, as the
//!   control, the cursor's.
//! - `rebel_jenner_against_the_cars`: `bet2scn1`'s Rebel Jenner, the same
//!   measures, the player standing.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test path_keep_off -- --ignored --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_campaign::ruleset::{AiBackoff, AiGroupFire, PathKeepOff, Rules, Ruleset};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::ai::{AiState, TargetHandle};
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::path_keep_off as keep_off;
use mercs_sim::sensors::ContactFlags;

/// Ticks a second.
const SECOND: f32 = 181.0;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// `scene` as a flight under `ruleset` starts it: the runtime and the
/// report's actor chassis.
fn mission(bytes: &[u8], scene: &str, ruleset: Ruleset) -> (MissionRuntime, Vec<String>) {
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
    } = assembly::start(bytes, &arguments, None, &rules, repairs, &mut ()).expect("scene");
    let effects = assembly::bind_effects(bytes, &closure, &world);
    let _ = assembly::configure(
        bytes,
        &mut runtime,
        &mut report,
        &closure,
        &scene,
        &None,
        &rules,
        &effects,
    );
    let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
    let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
    assembly::review_levers(&mut runtime);
    let chassis = report.actor_chassis.clone();
    (runtime, chassis)
}

/// Enhanced with the charge: the rule before, a Custom ruleset. **And the
/// cursor's trigger** (the rule before `RULE` 119), so the control is the
/// fight RULE 116 was measured against: under the group trigger Dead-Eye
/// kills the convoy from range before the charge has a truck to run down.
///
/// **And the charge driving forward, as when this was measured** (pinned
/// 2026-12-09 by lane wr9-archfix; each of rules 111 to 133 put back in
/// turn): under the backoff (`RULE` 124, ADR 0246, and 130's walk cycle) the
/// charging Mech backs away from the truck it charges, as the original's
/// does, so it never comes nearer than 30.1 m, is never on a truck, fires
/// only its launchers (no laser cycle) and leaves 0x0408 and 0x040c alive at
/// the end. With 124 put back alone it runs them down as measured (nearest
/// 0.5 m, on top 8.73 s, the last at 209.1 s); 130 put back alone (124's
/// reverse at once) fails as with both. The control is the charge `RULE` 116
/// replaced, not the AI's backing off.
fn charging() -> Ruleset {
    Ruleset {
        rules: Rules {
            path_keep_off: PathKeepOff::Charges,
            ai_group_fire: AiGroupFire::Cursor,
            ai_backoff: AiBackoff::Forward,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    }
}

/// Every static a path task carries: its handle, its task's index and
/// whether its path keeps to the ground.
fn carried(runtime: &MissionRuntime) -> Vec<(TargetHandle, usize, bool)> {
    runtime
        .path_tasks
        .iter()
        .enumerate()
        .flat_map(|(k, task)| {
            let ground = keep_off::on_the_ground(task);
            task.statics.iter().map(move |s| (s.handle, k, ground))
        })
        .collect()
}

/// **The census**: in every mission scene, the records that bind a static
/// a path task carries, the group's AI actors and their class, and whether
/// the path keeps to the ground. The rule reaches an AI Mech whose group
/// destroys such a static on the ground: `tra3scn1`'s Dead-Eye and
/// `bet2scn1`'s Rebel Jenner, and no other.
#[test]
#[ignore = "archive census"]
fn ai_mechs_against_ground_vehicles() {
    let bytes = archive();
    let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
    let mut scenes = mercs_assets::mission_runtime::mission_scenes(&resources);
    scenes.sort();
    let mut reached = Vec::new();
    let mut scenes_with_tasks = 0;
    for scene in &scenes {
        let (runtime, chassis) = mission(&bytes, scene, Ruleset::ENHANCED);
        let moved = carried(&runtime);
        if moved.is_empty() {
            continue;
        }
        scenes_with_tasks += 1;
        let ground = moved.iter().filter(|m| m.2).count();
        println!(
            "== {scene}: {} statics carried by path tasks, {ground} on the ground",
            moved.len()
        );
        for (star, objectives) in runtime.bound.iter().enumerate() {
            let Some(spec) = runtime.mission.spec.stars.get(star) else {
                continue;
            };
            for (record, bound) in objectives.iter().enumerate() {
                let hit: Vec<&(TargetHandle, usize, bool)> = moved
                    .iter()
                    .filter(|m| bound.handles().contains(&m.0))
                    .collect();
                if hit.is_empty() {
                    continue;
                }
                let kind = spec.objectives[record].kind_mask;
                let members: Vec<String> = runtime
                    .ai
                    .iter()
                    .filter(|a| i32::from(a.group) == spec.group_index)
                    .map(|a| {
                        format!(
                            "{}:{} class {}",
                            a.actor_index,
                            chassis.get(a.actor_index).cloned().unwrap_or_default(),
                            a.mech.spec.actor_class
                        )
                    })
                    .collect();
                let on: Vec<String> = hit
                    .iter()
                    .map(|m| format!("{:#06x}{}", m.0.0, if m.2 { "" } else { " (flies)" }))
                    .collect();
                println!(
                    "   group {} record {record} kind {kind:#x}: {} ; AI {:?}",
                    spec.group_index,
                    on.join(", "),
                    members
                );
                let destroys = kind & mercs_sim::mission::kind::ALL_TARGETS_PASS != 0;
                if destroys && hit.iter().any(|m| m.2) {
                    for a in runtime
                        .ai
                        .iter()
                        .filter(|a| i32::from(a.group) == spec.group_index && a.mech.is_mech())
                    {
                        let entry = (scene.clone(), a.actor_index);
                        if !reached.contains(&entry) {
                            reached.push(entry);
                        }
                    }
                }
            }
        }
    }
    println!(
        "scenes with path-carried statics: {scenes_with_tasks} of {}",
        scenes.len()
    );
    println!("reached: {reached:?}");
    assert_eq!(
        reached,
        vec![("bet2scn1".to_owned(), 1), ("tra3scn1".to_owned(), 1)]
    );
}

/// What one AI Mech did against the ground vehicles it attacked.
#[derive(Debug, Default)]
struct Engagement {
    /// Ticks in attack on a carried static.
    attack: u32,
    first_attack: Option<i32>,
    /// The least plan distance to a live carried static's centre in
    /// attack, metres, and when.
    nearest: f32,
    nearest_at: f32,
    /// Ticks standing on a live one: within 7 m of its centre, 4.5 m up.
    on_top: u32,
    /// Ticks within 10 m of the attacked vehicle's line.
    near_line: u32,
    /// Of those, ticks with that vehicle within 100 m: on its road, not
    /// on the line's far reach.
    near_line_close: u32,
    /// The least distance from the attacked vehicle's line, metres.
    line_least: f32,
    /// Ticks in manoeuvre 10 against a carried static.
    unstick: u32,
    /// Ticks arm 0's request for the unstick stood written against one.
    requests: u32,
    /// When the least distance from the line was.
    line_least_at: f32,
    /// Ticks in each arm against a carried static.
    arms: [u32; 14],
    /// Each carried static's kill, seconds; `None` if it lived.
    kills: Vec<(u16, Option<f32>)>,
    /// Hits (hit points lost in one tick) on a live vehicle, and the least
    /// and greatest distance one landed from.
    hits: u32,
    hit_near: f32,
    hit_far: f32,
    /// Hits landed while the vehicle was abreast of him or behind his
    /// legs' heading (more than 60 degrees off it), and within 60 m.
    hits_passing: u32,
    /// The least plan distance to a wreck after its kill, metres.
    wreck_least: f32,
    /// Each weapon slot's record name and the firing cycles it opened
    /// (`RULE` 119's measure: a cycle is one press's shot of that weapon).
    names: Vec<String>,
    cycles: Vec<u32>,
    /// Medium laser cycles opened with every live carried static 30 m or
    /// more away, and the first laser cycle's time, seconds.
    laser_far: u32,
    first_laser: Option<f32>,
    /// The hottest he ran, and ticks shut down by heat.
    peak_heat: f32,
    shut_down: u32,
}

impl Engagement {
    fn print(&self, label: &str) {
        let kills: Vec<String> = self
            .kills
            .iter()
            .map(|(h, t)| match t {
                Some(t) => format!("{h:#06x} {t:.1} s"),
                None => format!("{h:#06x} lives"),
            })
            .collect();
        println!(
            "{label}: attack {:.1} s from {:.1} s; nearest live {:.1} m at {:.1} s; on top {:.2} s; within 10 m of the line {:.2} s ({:.2} s within 100 m of the vehicle; least {:.1} m at {:.1} s); unstick {:.2} s, requested {} ticks; arms {:?}; hits {} ({:.1} to {:.1} m, {} passing); wreck least {:.1} m; kills [{}]",
            self.attack as f32 / SECOND,
            self.first_attack.map_or(-1.0, |t| t as f32 / SECOND),
            self.nearest,
            self.nearest_at,
            self.on_top as f32 / SECOND,
            self.near_line as f32 / SECOND,
            self.near_line_close as f32 / SECOND,
            self.line_least,
            self.line_least_at,
            self.unstick as f32 / SECOND,
            self.requests,
            self.arms,
            self.hits,
            self.hit_near,
            self.hit_far,
            self.hits_passing,
            self.wreck_least,
            kills.join(", ")
        );
        let cycles: Vec<String> = self
            .names
            .iter()
            .zip(&self.cycles)
            .enumerate()
            .map(|(slot, (name, n))| format!("{slot}:{name} {n}"))
            .collect();
        println!(
            "{label}: cycles by slot [{}]; laser cycles 30 m or more from every live truck {}; first laser {}; peak heat {:.1}; shut down {:.2} s",
            cycles.join(", "),
            self.laser_far,
            self.first_laser
                .map_or("none".to_owned(), |t| format!("{t:.1} s")),
            self.peak_heat,
            self.shut_down as f32 / SECOND
        );
    }

    /// The slots of a medium laser that opened a cycle.
    fn lasers_fired(&self) -> usize {
        self.names
            .iter()
            .zip(&self.cycles)
            .filter(|(name, n)| name.as_str() == "MLAS" && **n > 0)
            .count()
    }

    /// Every medium laser cycle.
    fn laser_cycles(&self) -> u32 {
        self.names
            .iter()
            .zip(&self.cycles)
            .filter(|(name, _)| name.as_str() == "MLAS")
            .map(|(_, n)| *n)
            .sum()
    }

    fn last_kill(&self) -> Option<f32> {
        self.kills
            .iter()
            .map(|(_, t)| *t)
            .collect::<Option<Vec<f32>>>()
            .map(|t| t.into_iter().fold(0.0, f32::max))
    }
}

fn hit_points(runtime: &MissionRuntime, handle: TargetHandle) -> i32 {
    runtime
        .world
        .statics
        .get(i32::from(handle.slot()))
        .map_or(0, |s| s.hit_points)
}

fn destroyed(runtime: &MissionRuntime, handle: TargetHandle) -> bool {
    runtime
        .world
        .flags(handle)
        .is_some_and(mercs_sim::objectives::is_destroyed)
}

/// Fly `runtime` with the player standing until `end`, marking each of
/// `identify` identified by group 0 at its tick, and measure AI actor
/// `actor` against the carried statics.
fn engage(
    runtime: &mut MissionRuntime,
    actor: usize,
    identify: &[(i32, u16)],
    end: i32,
) -> Engagement {
    let slot = runtime
        .ai
        .iter()
        .position(|a| a.actor_index == actor)
        .expect("the AI actor");
    let vehicles = carried(runtime);
    let mut out = Engagement {
        nearest: f32::INFINITY,
        line_least: f32::INFINITY,
        hit_near: f32::INFINITY,
        wreck_least: f32::INFINITY,
        kills: vehicles.iter().map(|v| (v.0.0, None)).collect(),
        ..Engagement::default()
    };
    let mut points: Vec<i32> = vehicles.iter().map(|v| hit_points(runtime, v.0)).collect();
    let mut wrecks: Vec<Option<(f32, f32)>> = vec![None; vehicles.len()];
    out.names = runtime.ai[slot]
        .mech
        .slots
        .iter()
        .map(|s| {
            s.mount
                .catalog_index
                .and_then(mercs_sim::weapon_catalog::entry_at)
                .map_or("?".to_owned(), |e| e.name.to_owned())
        })
        .collect();
    out.cycles = vec![0; out.names.len()];
    let firing = |runtime: &MissionRuntime| -> Vec<bool> {
        runtime.ai[slot]
            .mech
            .slots
            .iter()
            .map(|s| s.phase == mercs_sim::weapons::SlotPhase::Firing)
            .collect()
    };
    let mut was_firing = firing(runtime);
    while runtime.tick < end {
        for (at, handle) in identify {
            if runtime.tick == *at {
                let handle = TargetHandle(*handle);
                let flags = runtime.world.flags(handle).expect("the truck");
                runtime
                    .world
                    .set_flags(handle, flags | ContactFlags::IDENTIFIED);
                runtime.world.mark_discovered(handle, 0);
            }
        }
        let _ = runtime.step(&MechInput::default());
        let tick = runtime.tick;
        let ai = &runtime.ai[slot];
        let here = ai.mech.position;
        // The cycles opened this tick, and how near the nearest live truck
        // stood when a laser's did.
        let now_firing = firing(runtime);
        let nearest_live = vehicles
            .iter()
            .filter(|v| !destroyed(runtime, v.0))
            .filter_map(|v| runtime.world.position(v.0))
            .map(|at| (here.x - at.x).hypot(here.z - at.z) / 100.0)
            .fold(f32::INFINITY, f32::min);
        for (k, (now, was)) in now_firing.iter().zip(&was_firing).enumerate() {
            if *now && !*was {
                out.cycles[k] += 1;
                if out.names[k] == "MLAS" {
                    out.first_laser.get_or_insert(tick as f32 / SECOND);
                    if nearest_live >= 30.0 {
                        out.laser_far += 1;
                    }
                }
            }
        }
        was_firing = now_firing;
        out.peak_heat = out.peak_heat.max(ai.mech.heat.current);
        if ai.mech.heat.shut_down {
            out.shut_down += 1;
        }
        let heading = ai.mech.heading_degrees;
        let target = ai.manoeuvre.target;
        let attacking = ai.rules.state == AiState::Attack as i16
            && target.is_some_and(|t| vehicles.iter().any(|v| v.0 == t));
        for (k, (handle, task, _)) in vehicles.iter().enumerate() {
            let Some(at) = runtime.world.position(*handle) else {
                continue;
            };
            let plan = (here.x - at.x).hypot(here.z - at.z) / 100.0;
            if destroyed(runtime, *handle) {
                if out.kills[k].1.is_none() {
                    out.kills[k].1 = Some(tick as f32 / SECOND);
                    wrecks[k] = Some((at.x, at.z));
                }
                if let Some((x, z)) = wrecks[k] {
                    out.wreck_least = out.wreck_least.min((here.x - x).hypot(here.z - z) / 100.0);
                }
                continue;
            }
            let now = hit_points(runtime, *handle);
            if now < points[k] {
                out.hits += 1;
                out.hit_near = out.hit_near.min(plan);
                out.hit_far = out.hit_far.max(plan);
                let bearing = (at.x - here.x).atan2(at.z - here.z).to_degrees();
                let off = ((bearing - heading + 540.0).rem_euclid(360.0) - 180.0).abs();
                if off > 60.0 && plan < 60.0 {
                    out.hits_passing += 1;
                }
            }
            points[k] = now;
            if attacking {
                if plan < out.nearest {
                    out.nearest = plan;
                    out.nearest_at = tick as f32 / SECOND;
                }
                if plan < 7.0 && here.y >= 450.0 {
                    out.on_top += 1;
                }
                if target == Some(*handle)
                    && let Some(course) = keep_off::course(&runtime.path_tasks[*task])
                {
                    let line =
                        keep_off::off_the_line([at.x, at.z], course, [here.x, here.z]) / 100.0;
                    if line < out.line_least {
                        out.line_least = line;
                        out.line_least_at = tick as f32 / SECOND;
                    }
                    if line < 10.0 {
                        out.near_line += 1;
                        if plan < 100.0 {
                            out.near_line_close += 1;
                        }
                    }
                }
            }
        }
        if attacking {
            out.attack += 1;
            out.first_attack.get_or_insert(tick);
            let arm = ai.manoeuvre.current;
            if let Ok(arm) = usize::try_from(arm)
                && arm < out.arms.len()
            {
                out.arms[arm] += 1;
            }
            if arm == mercs_sim::manoeuvre::UNSTICK {
                out.unstick += 1;
            }
            if ai.manoeuvre.request == i32::from(mercs_sim::manoeuvre::UNSTICK) {
                out.requests += 1;
            }
        }
        if out.kills.iter().all(|(_, t)| t.is_some()) && out.attack > 0 {
            // Five seconds past the last kill, then done.
            let last = out.last_kill().unwrap_or(0.0);
            if tick as f32 / SECOND > last + 5.0 {
                break;
            }
        }
    }
    out
}

/// **Dead-Eye keeps off the convoy** (`tra3scn1`): under Enhanced and
/// Classic he never charges a truck, never comes within the keep-off of a
/// live one's centre, never stands on one or within 10 m of the road, and
/// still destroys all six; with the charge (the control) he runs them down.
///
/// **The convoy took longer to die under RULE 116 alone**: from beside the
/// road he killed a truck about every 14 s with his launchers only (the last
/// at 238.6 s under Enhanced, 226.5 s under Classic, against the control's
/// 209.1 s here and 194.4 s in the owner's flight). **Under `RULE` 119** his
/// lasers fire with the launchers (`dead_eye_fires_his_lasers`) and he kills
/// all six from 67 to 193 m in twelve seconds (the last at 163.6 s under
/// Enhanced, 170.8 s under Classic), so the keep-off is exercised by that
/// test's cursor-trigger arm (nearest 33.1 m). Bounded here at the control's
/// last and 35 s.
#[test]
#[ignore = "archive test"]
fn dead_eye_keeps_off_the_convoy() {
    let bytes = archive();
    // The owner's flight: group 0's records 7 and 8 completed at ticks
    // 26658 and 29013, by the trucks 0x0402 and 0x040a identified.
    let identify = [(26_650, 0x0402), (29_005, 0x040a)];
    let end = 29_005 + (90.0 * SECOND) as i32;
    let mut results = Vec::new();
    for (label, ruleset) in [
        ("Enhanced", Ruleset::ENHANCED),
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced, the charge", charging()),
    ] {
        let (mut runtime, chassis) = mission(&bytes, "tra3scn1", ruleset);
        assert_eq!(chassis.get(1).map(String::as_str), Some("Catapult"));
        let out = engage(&mut runtime, 1, &identify, end);
        out.print(label);
        results.push((label, out));
    }
    let control_last = results[2].1.last_kill().expect("the control kills all six");
    for (label, out) in &results[..2] {
        assert!(out.attack > 0, "{label}: he attacks");
        assert!(
            out.nearest >= keep_off::KEEP_OFF / 100.0,
            "{label}: nearest {:.1} m",
            out.nearest
        );
        assert_eq!(out.on_top, 0, "{label}: on a truck");
        assert_eq!(out.near_line, 0, "{label}: within 10 m of the road");
        assert_eq!(out.unstick, 0, "{label}: the unstick");
        assert_eq!(out.requests, 0, "{label}: the request");
        let last = out.last_kill().expect("all six destroyed");
        assert!(
            last <= control_last + 35.0,
            "{label}: the last kill at {last:.1} s, the control's {control_last:.1} s"
        );
        assert!(out.hits > 0, "{label}: his shots land");
    }
    let (_, control) = &results[2];
    assert!(
        control.requests > 0 && control.unstick > 0,
        "the control charges"
    );
}

/// Enhanced with the cursor's trigger for every AI pilot: the rule before
/// `RULE` 119, a Custom ruleset.
fn cursor_trigger() -> Ruleset {
    Ruleset {
        rules: Rules {
            ai_group_fire: AiGroupFire::Cursor,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    }
}

/// **Dead-Eye fires his medium lasers at the convoy** (`RULE` 119, ADR 0241;
/// the owner's checklist 3 of `tra3scn1`: "He never fires his medium lasers
/// with this change"). Pilot record 3 has a mode, so the alpha strike marks
/// both LRM 15s and the four lasers into group 1 over 30 m and seats the
/// cursor on a launcher; under the group trigger the press fires every
/// ready weapon of the group, so the lasers fire from beside the road.
/// Under Enhanced and Classic: at least two laser slots fire, lasers fire
/// with every live truck 30 m or more away, he keeps RULE 116's keep-off,
/// stands on no truck and destroys all six. With the cursor's trigger (the
/// control, the rule before) no laser fires, as the owner flew it.
#[test]
#[ignore = "archive test"]
fn dead_eye_fires_his_lasers() {
    let bytes = archive();
    let identify = [(26_650, 0x0402), (29_005, 0x040a)];
    let end = 29_005 + (90.0 * SECOND) as i32;
    let mut results = Vec::new();
    for (label, ruleset) in [
        ("Enhanced", Ruleset::ENHANCED),
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced, the cursor's trigger", cursor_trigger()),
    ] {
        let (mut runtime, chassis) = mission(&bytes, "tra3scn1", ruleset);
        assert_eq!(chassis.get(1).map(String::as_str), Some("Catapult"));
        let out = engage(&mut runtime, 1, &identify, end);
        out.print(label);
        results.push((label, out));
    }
    for (label, out) in &results[..2] {
        assert!(
            out.lasers_fired() >= 2,
            "{label}: {} laser slots fired",
            out.lasers_fired()
        );
        assert!(out.laser_far > 0, "{label}: no laser from beside the road");
        // RULE 116's keep-off, and the 33 m he kept under it.
        assert!(out.nearest >= 33.0, "{label}: nearest {:.1} m", out.nearest);
        assert_eq!(out.on_top, 0, "{label}: on a truck");
        assert!(out.last_kill().is_some(), "{label}: all six destroyed");
    }
    let (_, control) = &results[2];
    assert_eq!(control.laser_cycles(), 0, "the control fires no laser");
}

/// **bet2scn1's Rebel Jenner against the cars** (the player standing): the
/// same measures before and after; printed, and under the rule the same
/// bounds as Dead-Eye's where he attacks them at all.
#[test]
#[ignore = "archive test"]
fn rebel_jenner_against_the_cars() {
    let bytes = archive();
    let end = (300.0 * SECOND) as i32;
    let mut results = Vec::new();
    for (label, ruleset) in [
        ("Enhanced", Ruleset::ENHANCED),
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced, the charge", charging()),
    ] {
        let (mut runtime, chassis) = mission(&bytes, "bet2scn1", ruleset);
        println!("bet2scn1 actor 1: {:?}", chassis.get(1));
        let out = engage(&mut runtime, 1, &[], end);
        out.print(label);
        results.push((label, out));
    }
    // Under the rule: no request, never within the keep-off, never on top.
    // (An unstick a collision forces still runs, to the place.)
    for (label, out) in &results[..2] {
        assert_eq!(out.requests, 0, "{label}: the request");
        assert!(
            out.attack == 0 || out.nearest >= keep_off::KEEP_OFF / 100.0,
            "{label}: nearest {:.1} m",
            out.nearest
        );
        assert_eq!(out.on_top, 0, "{label}: on a car");
    }
}
