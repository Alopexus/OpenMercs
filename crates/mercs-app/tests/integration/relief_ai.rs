#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **The AI over recipe 5's ground, measured per opportunity** (wave 5, R8).
//!
//! **Ignored by default**; it needs an original archive. An instrument and a
//! guard:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-app --release --test integration relief_ai:: -- --ignored --nocapture
//! ```
//!
//! The owner's T3 asked for ridges, troughs and hills inside the play area
//! "and it might require some improvements to the AI so that it knows how to
//! navigate those changes also". The brief: measure how the AI steers over
//! the new ground before changing it, per map, counting decisions with all
//! else held still (the memory note *measure a rule per opportunity*).
//!
//! **What is held still**: the scene, the Enhanced stand-ins, and the
//! player, who stands where his group put him, powered and idle, so the AI
//! is the only thing deciding. **What moves**: the ground (the original's
//! flat floor; recipe 4 at strength 20, the play area held flat; recipe 5 at
//! strength 20) and the AI's rule ([`ReliefAi`]).
//!
//! **What is counted**, over every AI Mech (class 1) while it lives:
//!
//! - *stalls*: seconds in which it was commanded at least half throttle the
//!   whole second and moved less than 3 m;
//! - *world contacts*: ticks in contact with a fixed thing;
//! - *nav legs*: a working target that is a nav marker, from the tick it is
//!   taken to the tick the actor comes within the marker's radius (or 5 m of
//!   it) or takes another; a leg that runs past [`LEG_LIMIT_TICKS`] without
//!   arriving has *failed*;
//! - *fire*: the recovered cadence's granted decisions, and of them the
//!   ones the world's line held and the ones a relief tile held
//!   ([`mercs_sim::mission_runtime::relief_ai::ReliefAiCounts`]);
//! - *probes*: relief tiles the avoidance probe met on walkable ground (the
//!   recovered pass stops there);
//! - *relief holds*: each actor's runs of granted shots the relief held in a
//!   row, how many ended, how many lasted two seconds or more, the longest,
//!   and the longest still open at the end;
//! - *cliff contacts* (R9, recipe 6): ticks in contact with a fixed thing
//!   while a cliff's riser stands within 12 m of the actor (the terrace's
//!   step strictly between 0 and 1 at any of nine points round it); and
//!   *drops*: seconds in which an actor fell more than 6 m (off a cliff's
//!   top, or anything else).
//!
//! And a second instrument, the controlled drive
//! (`measure_the_ai_driving_over_the_relief`): every AI Mech sent on one leg
//! to its group's farthest marker within 1.5 km, measured by arrival, path,
//! climb, stalls and contacts.
//!
//! Each case is one sample of a fight, so its totals are not compared as
//! outcomes; the ratios per opportunity are what the rule is judged by.

use std::collections::BTreeMap;

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::relief_install::{Features, Recipe, TerrainRelief, install_sharing_shaped};
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::ai::{TargetFamily, TargetHandle};
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::mission_runtime::relief_ai::{AiProbe, ReliefAi};
use mercs_sim::mission_runtime::steer_round::AiSteering;
use mercs_sim::player_attack::PlayerAttack;
use mercs_sim::weapons::WeaponClass;

/// Two minutes at 181 Hz.
const TICKS: i32 = 21_720;

/// A nav leg not reached in ninety seconds has failed.
const LEG_LIMIT_TICKS: i32 = 16_290;

/// The brief's six maps and two more with long open approaches.
const SCENES: &[&str] = &[
    "bet1scn1", "sig2scn1", "mcc1scn1", "tra1scn1", "out1scn1", "lut1scn1", "dou1scn1", "rog1scn1",
];

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// The Enhanced column's stand-ins, as a flight takes them.
fn stand_ins(relief: bool) -> StandIns {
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
        durability_scale: 2.0,
        difficulty: None,
        place_player_at_spawn: true,
        spawn_fall_is_harmless: true,
        convergence: mercs_sim::convergence::Convergence::Converged,
        convergence_minimum: mercs_sim::convergence::MINIMUM_CONVERGENCE_DISTANCE,
        heat_override_penalty: mercs_sim::mission_runtime::HeatOverridePenalty::CentreTorso,
        heat_override_share: mercs_sim::mission_runtime::OVERRIDE_STRUCTURE_SHARE,
        ai_needs_line_of_fire: true,
        ai_clears_wrecks: true,
        flyers_give_way: true,
        ground_relief: relief,
        reticle_takes_first_press: true,
        lock_with_any_launcher: true,
        lock_needs_sight: true,
        narc_plants_beacon: true,
        group_volleys: true,
    }
}

/// The ground a case flies over.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ground {
    Flat,
    At20(Recipe),
}

/// One case's counts.
#[derive(Debug, Default, Clone)]
struct Measure {
    mechs: usize,
    alive_ticks: u64,
    commanded_seconds: u64,
    stalled_seconds: u64,
    world_contacts: u64,
    legs: u64,
    arrived: u64,
    failed: u64,
    leg_ticks: u64,
    fire: u64,
    held_world: u64,
    held_relief: u64,
    closes: u64,
    probes_stopped: u64,
    player_destroyed_at: Option<i32>,
    relief_peak_m: f64,
    actor_contacts: u64,
    holds_ended: u64,
    holds_long: u64,
    longest_hold: i32,
    open_hold: i32,
    cliff_contacts: u64,
    drops: u64,
}

/// **Whether a cliff's riser stands within 12 m of `(x, z)`** (R9): the
/// terrace's step strictly between 0 and 1 at the point or at any of eight
/// round it 6 and 12 m off; never under a recipe without cliffs.
fn near_a_riser(relief: Option<&TerrainRelief>, x: f32, z: f32) -> bool {
    let Some(cliffs) = relief.and_then(|shared| shared.relief.cliffs()) else {
        return false;
    };
    let (x, z) = (f64::from(x), f64::from(z));
    [0.0, 600.0, 1_200.0].iter().any(|r| {
        [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
            .iter()
            .any(|(dx, dz)| {
                let step = cliffs.step(x + dx * r, z + dz * r);
                step > 0.0 && step < 1.0
            })
    })
}

impl Measure {
    fn row(&self, scene: &str, case: &str) -> String {
        let per = |a: u64, b: u64| {
            if b == 0 {
                "-".to_owned()
            } else {
                format!("{:.1}%", 100.0 * a as f64 / b as f64)
            }
        };
        format!(
            "| {scene} | {case} | {} | {} of {} ({}) | {} / {} | {} / {} / {} ({} s mean) | {} | {} ({}) | {} ({}) | {} / {} / {:.1} s / {:.1} s | {} | {} | {} / {} | {} |",
            self.mechs,
            self.stalled_seconds,
            self.commanded_seconds,
            per(self.stalled_seconds, self.commanded_seconds),
            self.world_contacts,
            self.actor_contacts,
            self.legs,
            self.arrived,
            self.failed,
            self.leg_ticks.checked_div(self.arrived).unwrap_or(0) / 181,
            self.fire,
            self.held_world,
            per(self.held_world, self.fire),
            self.held_relief,
            per(self.held_relief, self.fire),
            self.holds_ended,
            self.holds_long,
            f64::from(self.longest_hold) / 181.0,
            f64::from(self.open_hold) / 181.0,
            self.closes,
            self.probes_stopped,
            self.cliff_contacts,
            self.drops,
            self.player_destroyed_at
                .map_or("alive".to_owned(), |tick| format!("{} s", tick / 181)),
        )
    }
}

/// One case: `scene` over `ground` under the AI's `rule`, the player held
/// still or advancing, and published as attacking an actor by `attack`
/// (R19's mark; [`PlayerAttack::Struck`], both builds', is the runtime's
/// default and every flight's since `RULE` version 71).
fn run(
    bytes: &[u8],
    scene: &str,
    ground: Ground,
    rule: ReliefAi,
    advancing: bool,
    attack: PlayerAttack,
) -> Measure {
    run_in(bytes, scene, ground, rule, advancing, attack, None)
}

/// [`run`] with the actor sweep's pair frame set (`None` the runtime's
/// default).
fn run_in(
    bytes: &[u8],
    scene: &str,
    ground: Ground,
    rule: ReliefAi,
    advancing: bool,
    attack: PlayerAttack,
    frame: Option<mercs_sim::actor_pair_frame::PairFrame>,
) -> Measure {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    assert!(!closure.is_empty(), "{scene} resolved to nothing");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) = assembly::assemble(
        bytes,
        &closure,
        &groups,
        &catalog,
        stand_ins(ground != Ground::Flat),
    )
    .expect("the scene should assemble");
    if let Some(frame) = frame {
        runtime.pair_frame = frame;
    }
    measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    let mut measure = Measure::default();
    let mut relief = None;
    if let Ground::At20(recipe) = ground {
        let names = closure.iter().map(|(name, _)| name.as_str());
        let (installed, shared) = install_sharing_shaped(
            &scene_world,
            &mut runtime,
            scene,
            names,
            20.0,
            recipe,
            Features::DEFAULT,
        )
        .unwrap_or_else(|why| panic!("{scene}: no relief: {why:?}"));
        measure.relief_peak_m = shared.relief.peak_amplitude() / 100.0;
        println!("{installed}");
        relief = Some(shared);
    }
    runtime.relief_ai.rule = rule;
    runtime.relief_ai.probe = probe();
    runtime.relief_ai.steering = steering();
    runtime.slope_pull = slope_pull();
    runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
    runtime.player_attack = attack;
    // Held still, or advancing at 0.6 and firing its first weapon as
    // `mission_collision` drives it: the same inputs on every ground.
    let input = if advancing {
        MechInput {
            throttle: 0.6,
            selected_weapon: Some(0),
            fire: true,
            ..MechInput::default()
        }
    } else {
        MechInput::default()
    };

    let count = runtime.ai.len();
    let mechs: Vec<bool> = runtime
        .ai
        .iter()
        .map(|a| a.mech.spec.actor_class == 1)
        .collect();
    measure.mechs = mechs.iter().filter(|m| **m).count();
    let mut second_start: Vec<_> = runtime.ai.iter().map(|a| a.mech.position).collect();
    let mut commanded_all_second = vec![true; count];
    let mut leg: Vec<Option<(u16, i32, bool)>> = vec![None; count];
    // R10: each Mech's world contacts, where it first touched, and the
    // (state, manoeuvre) it touched in, printed with MERCS_RELIEF_AI_ACTORS.
    let mut touches: Vec<Touches> = vec![(0, None, BTreeMap::new()); count];

    for _ in 0..TICKS {
        runtime.step(&input);
        let tick = runtime.tick;
        if runtime.pilots[0].mech.destroyed {
            measure.player_destroyed_at.get_or_insert(tick);
        }
        for index in 0..count {
            if !mechs[index] {
                continue;
            }
            let actor = &runtime.ai[index];
            if actor.mech.destroyed {
                leg[index] = None;
                continue;
            }
            measure.alive_ticks += 1;
            // Commanded and able: half throttle or more with the reactor
            // running (a parked or starting actor is not stalled).
            if actor.input.throttle < 0.5
                || actor.mech.power.state != mercs_sim::movement::power::RUNNING
            {
                commanded_all_second[index] = false;
            }
            if actor.collision.collided() {
                if actor.collision.partner.is_none() {
                    measure.world_contacts += 1;
                    let at = actor.mech.position;
                    let touch = &mut touches[index];
                    touch.0 += 1;
                    touch.1.get_or_insert(at);
                    *touch
                        .2
                        .entry((actor.rules.state, actor.manoeuvre.current))
                        .or_default() += 1;
                    if near_a_riser(relief.as_deref(), at.x, at.z) {
                        measure.cliff_contacts += 1;
                    }
                } else {
                    measure.actor_contacts += 1;
                }
            }
            // The nav legs.
            let working = TargetHandle(actor.rules.targets.working);
            let on_marker =
                working.family() == Some(TargetFamily::NavigationMarker) && !working.is_invalid();
            if !on_marker {
                // Diverted (to a fight, or to nothing): the leg is not judged.
                leg[index] = None;
            } else if let Some((marker, since, arrived)) = leg[index]
                && marker == working.0
            {
                if !arrived {
                    let at = runtime.world.position(working);
                    let radius = runtime.world.marker_radius(working).unwrap_or(0.0);
                    let near = at.is_some_and(|at| {
                        let (dx, dz) = (at.x - actor.mech.position.x, at.z - actor.mech.position.z);
                        (dx * dx + dz * dz).sqrt() <= radius.max(100.0) + 500.0
                    });
                    if near {
                        measure.arrived += 1;
                        measure.leg_ticks += (tick - since) as u64;
                        leg[index] = Some((marker, since, true));
                    } else if tick - since == LEG_LIMIT_TICKS {
                        measure.failed += 1;
                    }
                }
            } else {
                // A new marker: the last leg, if unfinished and in time, was
                // advanced past by the actor's own arrival rule.
                if let Some((_, since, false)) = leg[index]
                    && tick - since < LEG_LIMIT_TICKS
                {
                    measure.arrived += 1;
                    measure.leg_ticks += (tick - since) as u64;
                }
                measure.legs += 1;
                leg[index] = Some((working.0, tick, false));
            }
        }
        if tick % 181 == 0 {
            for index in 0..count {
                if !mechs[index] || runtime.ai[index].mech.destroyed {
                    continue;
                }
                let now = runtime.ai[index].mech.position;
                if now.y < second_start[index].y - 600.0 {
                    measure.drops += 1;
                }
                if commanded_all_second[index] {
                    measure.commanded_seconds += 1;
                    let (dx, dz) = (now.x - second_start[index].x, now.z - second_start[index].z);
                    if (dx * dx + dz * dz).sqrt() < 300.0 {
                        measure.stalled_seconds += 1;
                    }
                }
                second_start[index] = now;
                commanded_all_second[index] = true;
            }
        }
    }
    let counts = &runtime.relief_ai.counts;
    measure.fire = counts.fire_opportunities;
    measure.held_world = counts.held_by_world;
    measure.held_relief = counts.held_by_relief;
    measure.closes = counts.closes_requested;
    measure.probes_stopped = counts.probes_stopped_by_relief.get();
    measure.holds_ended = counts.relief_holds_ended;
    measure.open_hold = runtime.relief_ai.longest_open_hold(runtime.tick);
    // Who holds the longest runs still open, and doing what.
    for (index, ticks) in runtime.relief_ai.open_holds(runtime.tick) {
        if ticks >= 362 {
            let actor = &runtime.ai[index];
            println!(
                "  {scene}: actor {index} (class {}, state {}) held by the relief for {:.1} s at the end",
                actor.mech.spec.actor_class,
                actor.rules.state,
                f64::from(ticks) / 181.0
            );
        }
    }
    measure.holds_long = counts.relief_holds_long;
    measure.longest_hold = counts.longest_relief_hold;
    println!("{}", steer_line(scene, &runtime));
    if std::env::var("MERCS_RELIEF_AI_ACTORS").is_ok() {
        for (index, (n, first, by)) in touches.iter().enumerate() {
            if *n == 0 {
                continue;
            }
            let at = first.unwrap_or_default();
            println!(
                "  {scene}: actor {index} touched the world {n} ticks, first at ({:.0}, {:.0}, {:.0}) m; by (state, manoeuvre): {by:?}",
                at.x / 100.0,
                at.y / 100.0,
                at.z / 100.0
            );
        }
    }
    measure
}

const HEADER: &str = "| scene | ground, rule | Mechs | stalled s of commanded s | world / actor contacts | nav legs / arrived / failed | fire granted | held by world | held by relief | relief holds: runs ended / 2 s or longer / longest / longest still open | closes | probes stopped on walkable relief | cliff contacts / drops | player |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |";

/// Whether `MERCS_RELIEF_AI_CASES` (a list, `;` between, of texts every
/// case kept holds one of, as `recipe 6;flat`) leaves `label` out.
/// L10: the avoidance probe every case runs with,
/// `MERCS_RELIEF_AI_PROBE=ground` for Enhanced's ground-following probe
/// (`relief_ai::AiProbe`), the recovered level one otherwise: the same
/// cases measured twice, the probe the only thing moved.
fn probe() -> AiProbe {
    if std::env::var("MERCS_RELIEF_AI_PROBE").is_ok_and(|v| v == "ground") {
        AiProbe::Ground
    } else {
        AiProbe::Level
    }
}

/// S12V: the player's attack mark the instrument's cases run with,
/// `MERCS_RELIEF_AI_ATTACK=aimed` for this project's stand-in before `RULE`
/// version 71 ([`PlayerAttack::Aimed`]), both builds' mark otherwise: the
/// same cases measured twice, the mark the only thing moved.
fn attack() -> PlayerAttack {
    if std::env::var("MERCS_RELIEF_AI_ATTACK").is_ok_and(|v| v == "aimed") {
        PlayerAttack::Aimed
    } else {
        PlayerAttack::Struck
    }
}

/// R10: a Mech's world contacts, where it first touched, and by (state,
/// manoeuvre).
type Touches = (
    u64,
    Option<mercs_sim::movement::Vector3>,
    BTreeMap<(i16, i16), u64>,
);

/// R10: the steering every case runs with, `MERCS_RELIEF_AI_STEER=round`
/// for Enhanced's (`steer_round::AiSteering::Round`), the recovered pass
/// otherwise: the same cases measured twice, the steering the only thing
/// moved.
fn steering() -> AiSteering {
    if std::env::var("MERCS_RELIEF_AI_STEER").is_ok_and(|v| v == "round") {
        AiSteering::Round
    } else {
        AiSteering::Recovered
    }
}

/// The slope pull every case runs with (`RULE` 99, ADR 0174),
/// `MERCS_RELIEF_AI_PULL=pulled` for both columns' pull, the level drive
/// otherwise: the same cases measured twice, the pull the only thing moved.
fn slope_pull() -> mercs_sim::slope_pull::SlopePull {
    if std::env::var("MERCS_RELIEF_AI_PULL").is_ok_and(|v| v == "pulled") {
        mercs_sim::slope_pull::SlopePull::Pulled
    } else {
        mercs_sim::slope_pull::SlopePull::Level
    }
}

/// R10: the steering rule's decisions in one case, counted.
fn steer_line(scene: &str, runtime: &mercs_sim::mission_runtime::MissionRuntime) -> String {
    let c = &runtime.relief_ai.steer_counts;
    format!(
        "  {scene}: steering {:?}: passes {}, sides by the clear diagonal {} / away from the centre {} ({} differ), crawls kept {} / lifted {}, hand-backs held {} / let through {}",
        runtime.relief_ai.steering,
        c.passes.get(),
        c.sides_by_clear.get(),
        c.sides_away.get(),
        c.sides_changed.get(),
        c.crawls_kept.get(),
        c.crawls_lifted.get(),
        c.holds.get(),
        c.hand_backs.get()
    )
}

fn skip_case(label: &str) -> bool {
    std::env::var("MERCS_RELIEF_AI_CASES")
        .is_ok_and(|cases| !cases.split(';').any(|case| label.contains(case.trim())))
}

/// **An instrument**: the table the brief asks for, before and after, per
/// map. `MERCS_RELIEF_AI_SCENES=a,b` narrows the scenes, and
/// `MERCS_RELIEF_AI_CASES=recipe 6;flat` the cases (R9).
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; an instrument"]
fn measure_the_ai_over_the_relief() {
    let bytes = archive();
    let scenes: Vec<String> = std::env::var("MERCS_RELIEF_AI_SCENES").map_or_else(
        |_| SCENES.iter().map(|s| (*s).to_owned()).collect(),
        |list| list.split(',').map(str::to_owned).collect(),
    );
    println!(
        "avoidance probe: {:?}, steering {:?}, the player's attack mark {:?}, slope pull {:?}",
        probe(),
        steering(),
        attack(),
        slope_pull()
    );
    for advancing in [false, true] {
        println!(
            "\nThe player {}:\n\n{HEADER}",
            if advancing {
                "advancing at 0.6, firing"
            } else {
                "held still"
            }
        );
        for scene in &scenes {
            for (label, ground, rule) in [
                ("flat, recovered", Ground::Flat, ReliefAi::Recovered),
                (
                    "recipe 4 at 20, recovered",
                    Ground::At20(Recipe::V4),
                    ReliefAi::Recovered,
                ),
                (
                    "recipe 5 at 20, recovered",
                    Ground::At20(Recipe::V5),
                    ReliefAi::Recovered,
                ),
                (
                    "recipe 5 at 20, aware",
                    Ground::At20(Recipe::V5),
                    ReliefAi::Aware,
                ),
                (
                    "recipe 6 at 20, recovered",
                    Ground::At20(Recipe::V6),
                    ReliefAi::Recovered,
                ),
                (
                    "recipe 6 at 20, aware",
                    Ground::At20(Recipe::V6),
                    ReliefAi::Aware,
                ),
            ] {
                if skip_case(label) {
                    continue;
                }
                let measure = run(&bytes, scene, ground, rule, advancing, attack());
                println!("{}", measure.row(scene, label));
            }
        }
    }
}

/// **The guard: under Enhanced's rule a crest no longer holds an attacking
/// actor's fire for long** (R8). `sig2scn1` over recipe 5 at strength 20,
/// the player advancing: under the recovered rules the relief holds the AI's
/// fire in runs past two seconds (the control: the fault exists, 13.9 s at
/// the longest ended when measured) and nothing sends an actor to close; under
/// [`ReliefAi::Aware`] actors are sent to close, no ended run lasts more than
/// a second past [`mercs_sim::mission_runtime::relief_ai::REGAIN_TICKS`], and
/// a smaller share of the granted shots is held by the relief.
///
/// **That fight is the one this project's stand-in attack mark made**
/// (S12V, after R19's `RULE` version 71). The stand-in published the
/// player as attacking the Mech under his reticle on the tick his shot left,
/// so `sig2scn1`'s AI 1 was turned on him at tick 60, 310 m off, and crossed
/// the relief firing (an ended run of 4.4 s; 146 of 1,384 shots held).
/// Both builds mark the Mech his shot strikes (R19), so his first hit
/// wakes it, at tick 498, 275 m off; it walks in over open
/// ground and the relief holds none of the AI's shots (0 of 1,425, both rules),
/// which starved the control. The relief rule is the same under either
/// mark: only when the actor wakes moved. So the guard runs `sig2scn1`
/// under the stand-in, where the fault exists; the corrected mark's result
/// there is pinned; and `lut1scn1`, where the fault exists under both marks,
/// is the control under the corrected one.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn an_aware_ai_closes_on_a_crest_that_holds_its_fire() {
    use mercs_sim::mission_runtime::relief_ai::REGAIN_TICKS;
    let bytes = archive();
    let ground = Ground::At20(Recipe::V5);
    let share = |m: &Measure| m.held_relief as f64 / m.fire.max(1) as f64;

    // The old fight, under the stand-in mark: every assertion as R8 wrote it.
    let stand_in = PlayerAttack::Aimed;
    let recovered = run(
        &bytes,
        "sig2scn1",
        ground,
        ReliefAi::Recovered,
        true,
        stand_in,
    );
    let aware = run(&bytes, "sig2scn1", ground, ReliefAi::Aware, true, stand_in);
    println!("{}", recovered.row("sig2scn1", "recovered, stand-in mark"));
    println!("{}", aware.row("sig2scn1", "aware, stand-in mark"));
    assert_eq!(recovered.closes, 0, "the recovered rules send nobody");
    assert!(
        recovered.longest_hold > REGAIN_TICKS,
        "the control: the relief held a run of {} ticks",
        recovered.longest_hold
    );
    assert!(aware.closes > 0, "the rule sent nobody to close");
    assert!(
        aware.longest_hold <= REGAIN_TICKS + 181,
        "a held run lasted {} ticks under the rule",
        aware.longest_hold
    );
    assert!(
        share(&aware) < share(&recovered),
        "the relief held {:.3} of the shots under the rule against {:.3}",
        share(&aware),
        share(&recovered)
    );

    // The same fight under both builds' mark. **With two Mechs compared at
    // their positions** (this project's pair frame until `RULE` 80) the AI
    // woke late and walked in over open ground: the relief held nothing, so
    // nobody was sent to close (0 of 1,425 shots, both rules, at 28be4269).
    // Pinned, as that frame's record.
    let struck = PlayerAttack::Struck;
    let vehicles = Some(mercs_sim::actor_pair_frame::PairFrame::Vehicles);
    let recovered = run_in(
        &bytes,
        "sig2scn1",
        ground,
        ReliefAi::Recovered,
        true,
        struck,
        vehicles,
    );
    let aware = run_in(
        &bytes,
        "sig2scn1",
        ground,
        ReliefAi::Aware,
        true,
        struck,
        vehicles,
    );
    println!(
        "{}",
        recovered.row(
            "sig2scn1",
            "recovered, both builds' mark, Mechs at their positions"
        )
    );
    println!(
        "{}",
        aware.row(
            "sig2scn1",
            "aware, both builds' mark, Mechs at their positions"
        )
    );
    for (case, m) in [("recovered", &recovered), ("aware", &aware)] {
        assert_eq!(
            (m.held_relief, m.longest_hold, m.closes),
            (0, 0, 0),
            "sig2scn1 under both builds' mark at the positions, {case}: the relief held shots"
        );
    }
    // **At their origins** (the original's pair frame, both builds', every
    // flight's since `RULE` 80) one contact at the edge of two Mechs' reach
    // re-phases the fight and it crosses the relief, so the fault shows under
    // both builds' mark too. The guard's properties are per run, not per
    // fight: the recovered rules hold a run past two seconds and send
    // nobody; the rule sends actors to close and no ended run passes the
    // bound. (Not a smaller share: the fights under the two rules re-phase
    // apart, and the share is proven by the stand-in case.) Measured
    // 2026-10-25: recovered 2,026 ticks, aware 542 against the bound of 543,
    // one tick inside. That run is no multiple of the 22-tick fire cadence,
    // so it likely ended outside the attack state, where the rule does not
    // act: a change elsewhere can tip it, and then read the run's state
    // before moving the bound.
    let recovered = run(
        &bytes,
        "sig2scn1",
        ground,
        ReliefAi::Recovered,
        true,
        struck,
    );
    let aware = run(&bytes, "sig2scn1", ground, ReliefAi::Aware, true, struck);
    println!(
        "{}",
        recovered.row("sig2scn1", "recovered, both builds' mark")
    );
    println!("{}", aware.row("sig2scn1", "aware, both builds' mark"));
    println!(
        "sig2scn1, both builds' mark: longest ended hold {} ticks recovered, {} aware (bound {})",
        recovered.longest_hold,
        aware.longest_hold,
        REGAIN_TICKS + 181
    );
    assert_eq!(
        recovered.closes, 0,
        "sig2scn1: the recovered rules send nobody"
    );
    assert!(
        recovered.longest_hold > REGAIN_TICKS,
        "the control under both builds' mark: sig2scn1's relief held a run of {} ticks",
        recovered.longest_hold
    );
    assert!(aware.closes > 0, "sig2scn1: the rule sent nobody to close");
    assert!(
        aware.longest_hold <= REGAIN_TICKS + 181,
        "sig2scn1 under both builds' mark: a held run lasted {} ticks under the rule",
        aware.longest_hold
    );

    // **The control under both builds' mark**: lut1scn1, where the fault
    // shows under either mark (the same rows under both, at 28be4269).
    // Under the recovered rules an ended run lasts 740 ticks (36 of 181
    // shots held) and nobody closes; under the rule AI 4 is sent to close at
    // tick 1,878 and no ended run passes the bound.
    let recovered = run(
        &bytes,
        "lut1scn1",
        ground,
        ReliefAi::Recovered,
        true,
        struck,
    );
    let aware = run(&bytes, "lut1scn1", ground, ReliefAi::Aware, true, struck);
    println!(
        "{}",
        recovered.row("lut1scn1", "recovered, both builds' mark")
    );
    println!("{}", aware.row("lut1scn1", "aware, both builds' mark"));
    assert_eq!(
        recovered.closes, 0,
        "lut1scn1: the recovered rules send nobody"
    );
    assert!(
        recovered.longest_hold > REGAIN_TICKS,
        "the control under both builds' mark: lut1scn1's relief held a run of {} ticks",
        recovered.longest_hold
    );
    assert!(aware.closes > 0, "lut1scn1: the rule sent nobody to close");
    assert!(
        aware.longest_hold <= REGAIN_TICKS + 181,
        "lut1scn1: a held run lasted {} ticks under the rule",
        aware.longest_hold
    );
    // **Not a smaller share there**: AI 4 was already in the close arm
    // (manoeuvre 2) when the request came, so the request restarts it and
    // nothing else moves (36 of 181 under both rules; the bound above holds
    // because the request ends the run's count). Pinned, so a rule that
    // does change it is seen; the share is proven by the stand-in case.
    assert_eq!(
        (aware.fire, aware.held_relief),
        (recovered.fire, recovered.held_relief),
        "lut1scn1: the close moved the fight (the relief held {:.3} under the rule against {:.3})",
        share(&aware),
        share(&recovered)
    );
}

/// One case of the controlled drive: every AI Mech sent on one leg.
#[derive(Debug, Default, Clone)]
struct Drive {
    legs: u64,
    arrived: u64,
    arrive_ticks: u64,
    straight_m: f64,
    path_m: f64,
    climb_m: f64,
    running_seconds: u64,
    stalled_seconds: u64,
    world_contacts: u64,
    actor_contacts: u64,
    probes_stopped: u64,
    /// Times a mission record took a driven actor off its leg, undone.
    reforced: u64,
    /// Actors still on their leg's state at the end (a mission record that
    /// took one back would not be the drive's doing).
    kept: u64,
    /// Contact ticks with a cliff's riser within 12 m, and seconds with a
    /// drop of more than 6 m (R9).
    cliff_contacts: u64,
    drops: u64,
}

impl Drive {
    fn row(&self, scene: &str, case: &str) -> String {
        format!(
            "| {scene} | {case} | {} | {} ({} s mean) | {} | {:.0} / {:.0} m ({:.2}) | {:.0} m | {} of {} | {} / {} | {} / {} | {} | {} ({} reforced) |",
            self.legs,
            self.arrived,
            self.arrive_ticks.checked_div(self.arrived).unwrap_or(0) / 181,
            self.legs - self.arrived,
            self.path_m,
            self.straight_m,
            if self.straight_m > 0.0 {
                self.path_m / self.straight_m
            } else {
                0.0
            },
            self.climb_m,
            self.stalled_seconds,
            self.running_seconds,
            self.world_contacts,
            self.actor_contacts,
            self.cliff_contacts,
            self.drops,
            self.probes_stopped,
            self.kept,
            self.reforced,
        )
    }
}

/// How far a drive leg reaches for its marker: the farthest in use within
/// this, and no nearer than [`LEG_LEAST`].
const LEG_REACH: f32 = 150_000.0;
const LEG_LEAST: f32 = 30_000.0;

/// **The controlled drive**: every AI Mech of the scene given one leg, to
/// the farthest nav marker its own group owns (the only ones it can resolve)
/// within 1.5 km (and past 300 m), as the
/// recovered `go-direct` state drives it, with its own rule table emptied
/// and its reactive acquisition off, so nothing but the ground and the rule
/// decides how it gets there. Two minutes; a leg not done in them failed.
fn drive(bytes: &[u8], scene: &str, ground: Ground, rule: ReliefAi) -> Drive {
    use mercs_sim::ai::AiState;
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) = assembly::assemble(
        bytes,
        &closure,
        &groups,
        &catalog,
        stand_ins(ground != Ground::Flat),
    )
    .expect("the scene should assemble");
    measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    let mut relief = None;
    if let Ground::At20(recipe) = ground {
        let names = closure.iter().map(|(name, _)| name.as_str());
        let (_, shared) = install_sharing_shaped(
            &scene_world,
            &mut runtime,
            scene,
            names,
            20.0,
            recipe,
            Features::DEFAULT,
        )
        .unwrap_or_else(|why| panic!("{scene}: no relief: {why:?}"));
        relief = Some(shared);
    }
    runtime.relief_ai.rule = rule;
    runtime.relief_ai.probe = probe();
    runtime.relief_ai.steering = steering();
    runtime.slope_pull = slope_pull();
    runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
    let markers: Vec<(TargetHandle, mercs_sim::movement::Vector3, f32, u32)> = runtime
        .world
        .markers
        .iter()
        .enumerate()
        .filter(|(_, marker)| marker.in_use)
        .map(|(slot, marker)| {
            (
                TargetHandle::new(TargetFamily::NavigationMarker, slot as u8),
                marker.position,
                marker.radius,
                marker.owning_group,
            )
        })
        .collect();
    let mut legs: Vec<Option<(TargetHandle, mercs_sim::movement::Vector3, f32)>> =
        vec![None; runtime.ai.len()];
    let mut out = Drive::default();
    for (index, actor) in runtime.ai.iter_mut().enumerate() {
        if actor.mech.spec.actor_class != 1 || actor.mech.destroyed {
            continue;
        }
        let at = actor.mech.position;
        let far = markers
            .iter()
            .map(|m| {
                let (dx, dz) = (m.1.x - at.x, m.1.z - at.z);
                (m, (dx * dx + dz * dz).sqrt())
            })
            .filter(|(m, d)| m.3 == u32::from(actor.group) && (LEG_LEAST..=LEG_REACH).contains(d))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((marker, distance)) = far else {
            continue;
        };
        actor.layers = mercs_sim::ai_rules::RuleLayers::default();
        actor.rules.state = AiState::GoDirect as i16;
        actor.rules.targets.working = marker.0.0;
        actor.rules.targets.persistent = marker.0.0;
        actor.order_flags |= 1;
        legs[index] = Some((marker.0, marker.1, marker.2));
        out.legs += 1;
        out.straight_m += f64::from(distance) / 100.0;
    }
    let input = MechInput::default();
    let count = runtime.ai.len();
    let mut done = vec![false; count];
    let mut last: Vec<_> = runtime.ai.iter().map(|a| a.mech.position).collect();
    let mut second_start = last.clone();
    let mut commanded = vec![true; count];
    for _ in 0..TICKS {
        // **The leg held**: a mission record that moves the actor elsewhere
        // (its opening records park most actors) is undone before the step,
        // and the reactor kept running, so only the ground and the rule
        // decide the drive.
        for index in 0..count {
            let Some((marker, _, _)) = legs[index] else {
                continue;
            };
            let actor = &mut runtime.ai[index];
            if done[index] || actor.mech.destroyed {
                continue;
            }
            if actor.rules.state != AiState::GoDirect as i16
                || actor.rules.targets.working != marker.0
            {
                actor.layers = mercs_sim::ai_rules::RuleLayers::default();
                actor.rules.state = AiState::GoDirect as i16;
                actor.rules.targets.working = marker.0;
                actor.rules.targets.persistent = marker.0;
                actor.order_flags |= 1;
                out.reforced += 1;
            }
            if actor.mech.power.state != mercs_sim::movement::power::RUNNING {
                actor.mech.power = mercs_sim::movement::PowerState::default();
            }
        }
        runtime.step(&input);
        let tick = runtime.tick;
        for index in 0..count {
            let Some((_, at, radius)) = legs[index] else {
                continue;
            };
            let actor = &runtime.ai[index];
            if done[index] || actor.mech.destroyed {
                continue;
            }
            let now = actor.mech.position;
            let (dx, dz) = (now.x - last[index].x, now.z - last[index].z);
            out.path_m += f64::from((dx * dx + dz * dz).sqrt()) / 100.0;
            out.climb_m += f64::from((now.y - last[index].y).abs()) / 100.0;
            last[index] = now;
            if actor.collision.collided() {
                if actor.collision.partner.is_none() {
                    out.world_contacts += 1;
                    if near_a_riser(relief.as_deref(), now.x, now.z) {
                        out.cliff_contacts += 1;
                    }
                } else {
                    out.actor_contacts += 1;
                }
            }
            if actor.input.throttle < 0.5
                || actor.mech.power.state != mercs_sim::movement::power::RUNNING
            {
                commanded[index] = false;
            }
            let (ax, az) = (at.x - now.x, at.z - now.z);
            if (ax * ax + az * az).sqrt() <= radius.max(100.0) + 500.0 {
                done[index] = true;
                out.arrived += 1;
                out.arrive_ticks += tick as u64;
            }
        }
        if tick % 181 == 0 {
            for index in 0..count {
                if legs[index].is_none() || done[index] || runtime.ai[index].mech.destroyed {
                    continue;
                }
                let now = runtime.ai[index].mech.position;
                if now.y < second_start[index].y - 600.0 {
                    out.drops += 1;
                }
                if commanded[index] {
                    out.running_seconds += 1;
                    let (dx, dz) = (now.x - second_start[index].x, now.z - second_start[index].z);
                    if (dx * dx + dz * dz).sqrt() < 300.0 {
                        out.stalled_seconds += 1;
                    }
                }
                second_start[index] = now;
                commanded[index] = true;
            }
        }
    }
    out.kept = (0..count)
        .filter(|i| legs[*i].is_some() && runtime.ai[*i].rules.state == AiState::GoDirect as i16)
        .count() as u64;
    out.probes_stopped = runtime.relief_ai.counts.probes_stopped_by_relief.get();
    println!("{}", steer_line(scene, &runtime));
    out
}

const DRIVE_HEADER: &str = "| scene | ground, rule | legs | arrived (mean time) | failed | path / straight (ratio) | climbed | stalled s of running s | world / actor contacts | cliff contacts / drops | probes stopped on walkable relief | kept go-direct |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |";

/// **An instrument**: the controlled drive over each ground and rule.
/// `MERCS_RELIEF_AI_SCENES=a,b` narrows the scenes, `MERCS_RELIEF_AI_CASES`
/// the cases.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; an instrument"]
fn measure_the_ai_driving_over_the_relief() {
    let bytes = archive();
    let scenes: Vec<String> = std::env::var("MERCS_RELIEF_AI_SCENES").map_or_else(
        |_| SCENES.iter().map(|s| (*s).to_owned()).collect(),
        |list| list.split(',').map(str::to_owned).collect(),
    );
    println!(
        "avoidance probe: {:?}, steering {:?}, slope pull {:?}
{DRIVE_HEADER}",
        probe(),
        steering(),
        slope_pull()
    );
    for scene in &scenes {
        for (label, ground, rule) in [
            ("flat, recovered", Ground::Flat, ReliefAi::Recovered),
            (
                "recipe 4 at 20, recovered",
                Ground::At20(Recipe::V4),
                ReliefAi::Recovered,
            ),
            (
                "recipe 5 at 20, recovered",
                Ground::At20(Recipe::V5),
                ReliefAi::Recovered,
            ),
            (
                "recipe 5 at 20, aware",
                Ground::At20(Recipe::V5),
                ReliefAi::Aware,
            ),
            (
                "recipe 6 at 20, recovered",
                Ground::At20(Recipe::V6),
                ReliefAi::Recovered,
            ),
            (
                "recipe 6 at 20, aware",
                Ground::At20(Recipe::V6),
                ReliefAi::Aware,
            ),
        ] {
            if skip_case(label) {
                continue;
            }
            println!("{}", drive(&bytes, scene, ground, rule).row(scene, label));
        }
    }
}
