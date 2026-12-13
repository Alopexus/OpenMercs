#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! **Which side of an obstacle the AI turns to, measured per decision**
//! (wave 5, R11; `mercs_sim::mission_runtime::steer_round::ObstacleSide`,
//! `RULE` version 54, a placeholder).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration obstacle_side:: -- --ignored --nocapture
//! ```
//!
//! **Ignored by default**; it needs an original archive. The owner's Q11 of
//! stage 9: both originals turn an AI toward an obstacle's centre, "this
//! strikes me as a bug (if an AI hits an obstacle, it should attempt to go
//! around it, not through it, obviously) so we'll treat this as a bug fix for
//! Classic as well", and in the session "clear-side turn only is
//! acceptable". So Classic keeps the recovered pass and changes its side
//! alone.
//!
//! **What is held still**: the scene, Classic's stand-ins, the flat floor
//! (Classic's ground), the player standing powered and idle where his group
//! put him, and the steering. **What moves**: the side alone,
//! [`ObstacleSide::Centre`] (both builds') against [`ObstacleSide::Clear`]
//! (the correction). Enhanced's steering ([`AiSteering::Round`], which takes
//! the clear side itself) runs as a third case, and with its start beside a
//! building ([`SpawnPlacement::Beside`]) as a fourth.
//!
//! **What is counted**, over every AI ground actor (every raw class but 2, 3
//! and 8) while it lives:
//! - *decisions*: each new obstacle the pass takes a side for (its cached
//!   side going from none to one), by what blocks it: a box (a building or
//!   static, `Target::polygons` `None`), any other scenery (a terrain sheet's
//!   polygons), or an actor;
//! - *box contacts*: ticks in contact with the world while a box stands
//!   within the actor's radius and a metre; *other contacts* the rest of its
//!   world contacts; *actor contacts*;
//! - *contacts after a decision*: box contacts within ten seconds of a
//!   decision taken for a box;
//! - *stalls*: seconds commanded at half throttle or more, reactor running,
//!   moving under 3 m;
//! - the rule's own counts (`SteerCounts`): sides by the clear diagonal, away
//!   from the centre, and how many differ from the recovered side.
//!
//! `MERCS_R11_SCENES=a,b` narrows the scenes (every `STAR` scene by
//! default); `MERCS_R11_CASES=centre;clear;round;beside` the cases;
//! `MERCS_R11_TICKS` the length (two minutes); `MERCS_R11_TRACE=<dir>`
//! writes each actor's trace, every tenth of a second, for bet4, tra3 and
//! mcc1 (`<scene>-<case>.tsv`).

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::steer_round::{AiHold, AiReach, AiSteering, ObstacleSide};
use mercs_sim::mission_runtime::{MissionRuntime, SCENERY_TARGET_BASE, StandIns};
use mercs_sim::spawn_beside::SpawnPlacement;
use mercs_sim::weapons::WeaponClass;

/// Two minutes at 181 Hz.
const TICKS: i32 = 21_720;

/// A contact within this long of a decision is the decision's.
const AFTER_TICKS: i32 = 1_810;

/// The scenes traced.
const TRACED: &[&str] = &[
    "bet4scn1", "tra3scn1", "mcc1scn1", "bet2scn1", "bet5scn1", "mcc5scn1",
];

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// Classic's stand-ins, as a Classic flight takes them; Enhanced's where
/// `enhanced`.
fn stand_ins(enhanced: bool) -> StandIns {
    StandIns {
        target_radius: 3_000.0,
        target_range: 10_000.0,
        destruction_threshold: 40.0,
        player_actor: 0,
        muzzle_height: 800.0,
        stand_in_actor: None,
        ai_circle_strafe: false,
        leg_loss: mercs_sim::mission_runtime::LegLoss::TwoStage,
        facing_heading: mercs_sim::mission_runtime::FacingHeading::Torso,
        durability_scale: 1.0,
        difficulty: None,
        place_player_at_spawn: true,
        spawn_fall_is_harmless: true,
        convergence: if enhanced {
            mercs_sim::convergence::Convergence::Converged
        } else {
            mercs_sim::convergence::Convergence::Classic
        },
        convergence_minimum: mercs_sim::convergence::MINIMUM_CONVERGENCE_DISTANCE,
        heat_override_penalty: mercs_sim::mission_runtime::HeatOverridePenalty::CentreTorso,
        heat_override_share: mercs_sim::mission_runtime::OVERRIDE_STRUCTURE_SHARE,
        ai_needs_line_of_fire: enhanced,
        ai_clears_wrecks: enhanced,
        flyers_give_way: enhanced,
        ground_relief: false,
        reticle_takes_first_press: enhanced,
        lock_with_any_launcher: enhanced,
        lock_needs_sight: enhanced,
        narc_plants_beacon: true,
        group_volleys: true,
    }
}

/// One case: the steering, the recovered pass's corrections, the start.
#[derive(Debug, Clone, Copy)]
struct Case {
    name: &'static str,
    steering: AiSteering,
    side: ObstacleSide,
    hold: AiHold,
    reach: AiReach,
    placement: SpawnPlacement,
}

const fn classic(
    name: &'static str,
    side: ObstacleSide,
    hold: AiHold,
    reach: AiReach,
    placement: SpawnPlacement,
) -> Case {
    Case {
        name,
        steering: AiSteering::Recovered,
        side,
        hold,
        reach,
        placement,
    }
}

const fn enhanced(name: &'static str, placement: SpawnPlacement) -> Case {
    Case {
        name,
        steering: AiSteering::Round,
        side: ObstacleSide::Clear,
        hold: AiHold::HandedBack,
        reach: AiReach::FromCentre,
        placement,
    }
}

/// Classic as both builds (`centre`), with the clear side alone (`clear`,
/// R11's first build), then each correction on top with the start beside a
/// building (`clear-beside`, `held`, `reach`); Enhanced as authored and
/// beside.
const CASES: &[Case] = &[
    classic(
        "centre",
        ObstacleSide::Centre,
        AiHold::HandedBack,
        AiReach::FromCentre,
        SpawnPlacement::Authored,
    ),
    classic(
        "clear",
        ObstacleSide::Clear,
        AiHold::HandedBack,
        AiReach::FromCentre,
        SpawnPlacement::Authored,
    ),
    classic(
        "clear-beside",
        ObstacleSide::Clear,
        AiHold::HandedBack,
        AiReach::FromCentre,
        SpawnPlacement::Beside,
    ),
    classic(
        "held",
        ObstacleSide::Clear,
        AiHold::Held,
        AiReach::FromCentre,
        SpawnPlacement::Beside,
    ),
    classic(
        "reach",
        ObstacleSide::Clear,
        AiHold::Held,
        AiReach::PastSize,
        SpawnPlacement::Beside,
    ),
    classic(
        "short",
        ObstacleSide::Clear,
        AiHold::Held,
        AiReach::PastSizeWhereShort,
        SpawnPlacement::Beside,
    ),
    enhanced("round", SpawnPlacement::Authored),
    enhanced("beside", SpawnPlacement::Beside),
];

/// One case's counts.
#[derive(Debug, Default, Clone)]
struct Measure {
    actors: usize,
    decisions_box: u64,
    decisions_scenery: u64,
    decisions_actor: u64,
    box_contacts: u64,
    other_contacts: u64,
    actor_contacts: u64,
    contacts_after_box_decision: u64,
    commanded_seconds: u64,
    stalled_seconds: u64,
    sides_by_clear: u64,
    sides_away: u64,
    sides_changed: u64,
    moved_beside: usize,
    holds: u64,
    hand_backs: u64,
    reaches_where_short: u64,
}

impl Measure {
    fn add(&mut self, other: &Measure) {
        self.actors += other.actors;
        self.decisions_box += other.decisions_box;
        self.decisions_scenery += other.decisions_scenery;
        self.decisions_actor += other.decisions_actor;
        self.box_contacts += other.box_contacts;
        self.other_contacts += other.other_contacts;
        self.actor_contacts += other.actor_contacts;
        self.contacts_after_box_decision += other.contacts_after_box_decision;
        self.commanded_seconds += other.commanded_seconds;
        self.stalled_seconds += other.stalled_seconds;
        self.sides_by_clear += other.sides_by_clear;
        self.sides_away += other.sides_away;
        self.sides_changed += other.sides_changed;
        self.moved_beside += other.moved_beside;
        self.holds += other.holds;
        self.hand_backs += other.hand_backs;
        self.reaches_where_short += other.reaches_where_short;
    }

    fn row(&self, scene: &str, case: &str) -> String {
        let per = |a: u64, b: u64| {
            if b == 0 {
                "-".to_owned()
            } else {
                format!("{:.1}", a as f64 / b as f64)
            }
        };
        format!(
            "| {scene} | {case} | {} | {} / {} / {} | {} / {} / {} | {} ({} a box decision) | {} of {} | {} / {} ({} differ) | {} | {} / {} | {} |",
            self.actors,
            self.decisions_box,
            self.decisions_scenery,
            self.decisions_actor,
            self.box_contacts,
            self.other_contacts,
            self.actor_contacts,
            self.contacts_after_box_decision,
            per(self.contacts_after_box_decision, self.decisions_box),
            self.stalled_seconds,
            self.commanded_seconds,
            self.sides_by_clear,
            self.sides_away,
            self.sides_changed,
            self.moved_beside,
            self.holds,
            self.hand_backs,
            self.reaches_where_short,
        )
    }
}

const HEADER: &str = "| scene | case | actors | decisions: box / other scenery / actor | contacts: box / other world / actor ticks | box contacts within 10 s of a box decision (per decision) | stalled s of commanded | rule's sides: clear diagonal / away (differ from the centre's) | moved beside | hand-backs held / let through | reaches where short |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |";

fn assemble(bytes: &[u8], scene: &str, case: Case) -> Option<(MissionRuntime, Vec<String>)> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    if closure.is_empty() {
        return None;
    }
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let enhanced = case.steering == AiSteering::Round;
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins(enhanced))?;
    measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    runtime.relief_ai.steering = case.steering;
    runtime.relief_ai.obstacle_side = case.side;
    runtime.relief_ai.hold = case.hold;
    runtime.relief_ai.reach = case.reach;
    runtime.spawn_placement = case.placement;
    runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
    let labels = runtime
        .ai
        .iter()
        .map(|actor| {
            report
                .actor_chassis
                .get(actor.actor_index)
                .cloned()
                .unwrap_or_default()
        })
        .collect();
    Some((runtime, labels))
}

fn ground_actor(class: i32) -> bool {
    !matches!(class, 2 | 3 | 8)
}

/// Whether a box collider stands within `reach` of `(x, z)` in plan, across
/// the height `y` (the actor's body).
fn box_near(runtime: &MissionRuntime, x: f32, y0: f32, y1: f32, z: f32, reach: f32) -> bool {
    runtime.scenery.iter().any(|target| {
        if target.polygons.is_some() || target.max.y <= y0 || target.min.y >= y1 {
            return false;
        }
        let dx = (target.min.x - x).max(x - target.max.x).max(0.0);
        let dz = (target.min.z - z).max(z - target.max.z).max(0.0);
        dx * dx + dz * dz <= reach * reach
    })
}

/// What blocks: 0 a box, 1 other scenery, 2 an actor.
fn blocking_kind(runtime: &MissionRuntime, id: u32) -> usize {
    if id >= SCENERY_TARGET_BASE {
        match runtime.scenery.get((id - SCENERY_TARGET_BASE) as usize) {
            Some(target) if target.polygons.is_none() => 0,
            _ => 1,
        }
    } else {
        2
    }
}

fn run(bytes: &[u8], scene: &str, case: Case, ticks: i32, trace: Option<&str>) -> Option<Measure> {
    let (mut runtime, labels) = assemble(bytes, scene, case)?;
    let input = MechInput::default();
    let mut measure = Measure::default();
    let count = runtime.ai.len();
    let ground: Vec<bool> = runtime
        .ai
        .iter()
        .map(|a| ground_actor(a.mech.spec.actor_class))
        .collect();
    measure.actors = ground.iter().filter(|g| **g).count();
    let mut last_side: Vec<i16> = vec![0; count];
    let mut last_box_decision: Vec<Option<i32>> = vec![None; count];
    let mut second_start: Vec<_> = runtime.ai.iter().map(|a| a.mech.position).collect();
    let mut previous: Vec<_> = second_start.clone();
    let mut commanded_all_second = vec![true; count];
    let mut lines: Vec<String> = Vec::new();
    // Per actor: stalled s, commanded s, box, world and actor contact ticks.
    let mut per_actor: Vec<(u64, u64, u64, u64, u64)> = vec![(0, 0, 0, 0, 0); count];
    if trace.is_some() {
        lines.push("tick\tslot\tchassis\tclass\tx_m\tz_m\tspeed_mps\theading\tthrottle\tturn\tside\tblocking\tcontact\tstate\tmanoeuvre".to_owned());
    }
    for _ in 0..ticks {
        runtime.step(&input);
        let tick = runtime.tick;
        if measure.moved_beside == 0 {
            measure.moved_beside = runtime.spawns_moved_beside.len();
        }
        for index in 0..count {
            if !ground[index] {
                continue;
            }
            let actor = &runtime.ai[index];
            if actor.mech.destroyed {
                continue;
            }
            let side = actor.avoidance.side;
            if last_side[index] == 0 && side != 0 {
                match actor
                    .avoidance
                    .blocking
                    .map(|id| blocking_kind(&runtime, id))
                {
                    Some(0) => {
                        measure.decisions_box += 1;
                        last_box_decision[index] = Some(tick);
                    }
                    Some(2) => measure.decisions_actor += 1,
                    _ => measure.decisions_scenery += 1,
                }
            }
            last_side[index] = side;
            let at = actor.mech.position;
            let radius = actor.mech.spec.collision_radius.max(0.0);
            let contact = if actor.collision.collided() {
                if actor.collision.partner.is_some() {
                    measure.actor_contacts += 1;
                    per_actor[index].4 += 1;
                    "actor"
                } else if box_near(
                    &runtime,
                    at.x,
                    at.y + 50.0,
                    at.y + actor.mech.spec.vertical_extent.max(200.0),
                    at.z,
                    radius + 100.0,
                ) {
                    measure.box_contacts += 1;
                    per_actor[index].2 += 1;
                    if last_box_decision[index].is_some_and(|t| tick - t <= AFTER_TICKS) {
                        measure.contacts_after_box_decision += 1;
                    }
                    "box"
                } else {
                    measure.other_contacts += 1;
                    per_actor[index].3 += 1;
                    "world"
                }
            } else {
                ""
            };
            if actor.input.throttle < 0.5
                || actor.mech.power.state != mercs_sim::movement::power::RUNNING
            {
                commanded_all_second[index] = false;
            }
            if trace.is_some() && tick % 18 == 0 {
                let p = previous[index];
                let speed = (at.x - p.x).hypot(at.z - p.z) * 181.0 / 18.0 / 100.0;
                lines.push(format!(
                    "{tick}\t{index}\t{}\t{}\t{:.1}\t{:.1}\t{speed:.2}\t{:.1}\t{:.3}\t{:.3}\t{side}\t{}\t{contact}\t{}\t{}",
                    labels[index],
                    actor.mech.spec.actor_class,
                    at.x / 100.0,
                    at.z / 100.0,
                    actor.mech.heading_degrees,
                    actor.input.throttle,
                    actor.input.turn,
                    actor
                        .avoidance
                        .blocking
                        .map_or("-".to_owned(), |id| match blocking_kind(&runtime, id) {
                            0 => format!("box{}", id - SCENERY_TARGET_BASE),
                            1 => format!("scenery{}", id - SCENERY_TARGET_BASE),
                            _ => format!("actor{id}"),
                        }),
                    actor.rules.state,
                    actor.manoeuvre.current,
                ));
                previous[index] = at;
            }
        }
        if tick % 181 == 0 {
            for index in 0..count {
                if !ground[index] || runtime.ai[index].mech.destroyed {
                    continue;
                }
                let now = runtime.ai[index].mech.position;
                if commanded_all_second[index] {
                    measure.commanded_seconds += 1;
                    per_actor[index].1 += 1;
                    let (dx, dz) = (now.x - second_start[index].x, now.z - second_start[index].z);
                    if (dx * dx + dz * dz).sqrt() < 300.0 {
                        measure.stalled_seconds += 1;
                        per_actor[index].0 += 1;
                    }
                }
                second_start[index] = now;
                commanded_all_second[index] = true;
            }
        }
    }
    let c = &runtime.relief_ai.steer_counts;
    measure.sides_by_clear = c.sides_by_clear.get();
    measure.sides_away = c.sides_away.get();
    measure.sides_changed = c.sides_changed.get();
    measure.holds = c.holds.get();
    measure.hand_backs = c.hand_backs.get();
    measure.reaches_where_short = c.reaches_where_short.get();
    // Per actor (`MERCS_R11_ACTORS`): its stalls and contacts, and whether
    // its own size reaches its recovered probe's length at a standstill (the
    // probe's floor), the narrower longer probe's census.
    if std::env::var("MERCS_R11_ACTORS").is_ok() {
        for index in 0..count {
            if !ground[index] {
                continue;
            }
            let mech = &runtime.ai[index].mech;
            let radius = mech.spec.collision_radius.max(0.0);
            let floor = mercs_sim::steering::classic_probe_length(
                mercs_sim::steering::classic_lookahead(0.0, mech.spec.actor_class),
            );
            let a = &per_actor[index];
            println!(
                "ACTOR\t{scene}\t{}\t{index}\t{}\t{}\t{:.1}\t{:.1}\t{}\t{}\t{}\t{}\t{}\t{}",
                case.name,
                labels[index],
                mech.spec.actor_class,
                radius / 100.0,
                floor / 100.0,
                radius >= floor,
                a.0,
                a.1,
                a.2,
                a.3,
                a.4
            );
        }
    }
    if let Some(dir) = trace {
        let path = format!("{dir}/{scene}-{}.tsv", case.name);
        std::fs::write(&path, lines.join("\n") + "\n").expect("the trace is written");
        for moved in &runtime.spawns_moved_beside {
            println!(
                "  {scene} {}: {:?} moved beside box {} by {:.1} m",
                case.name,
                moved.slot,
                moved.collider,
                moved.distance() / 100.0
            );
        }
    }
    Some(measure)
}

#[test]
#[ignore = "needs an original MW2.PRJ; an instrument"]
fn measure_the_side_an_obstacle_is_turned_to() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes: Vec<String> = std::env::var("MERCS_R11_SCENES").map_or_else(
        |_| assembly::mission_scenes(&resources),
        |list| list.split(',').map(str::to_owned).collect(),
    );
    let cases: Vec<Case> = std::env::var("MERCS_R11_CASES").map_or_else(
        |_| CASES.to_vec(),
        |list| {
            CASES
                .iter()
                .copied()
                .filter(|case| list.split(';').any(|name| name.trim() == case.name))
                .collect()
        },
    );
    let ticks = std::env::var("MERCS_R11_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(TICKS);
    let trace_dir = std::env::var("MERCS_R11_TRACE").ok();
    let mut totals: Vec<Measure> = vec![Measure::default(); cases.len()];
    println!("{HEADER}");
    for scene in &scenes {
        let traced = trace_dir
            .as_deref()
            .filter(|_| TRACED.iter().any(|t| t.eq_ignore_ascii_case(scene)));
        for (n, case) in cases.iter().enumerate() {
            let Some(measure) = run(&bytes, scene, *case, ticks, traced) else {
                println!("| {scene} | {} | (does not assemble) |", case.name);
                continue;
            };
            println!("{}", measure.row(scene, case.name));
            totals[n].add(&measure);
        }
    }
    for (n, case) in cases.iter().enumerate() {
        println!("{}", totals[n].row("ALL", case.name));
    }
    // The control: under the centre the rule decides nothing; under the
    // clear side it decides every side it takes.
    if let Some(n) = cases.iter().position(|c| c.name == "centre") {
        assert_eq!(totals[n].sides_by_clear + totals[n].sides_away, 0);
    }
    if let Some(n) = cases.iter().position(|c| c.name == "clear") {
        let decided = totals[n].sides_by_clear + totals[n].sides_away;
        assert!(decided > 0, "the clear side decided something");
    }
}
