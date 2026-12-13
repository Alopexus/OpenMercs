#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! **What an Elemental does to a Timber Wolf**, hit by hit.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-app --test integration elemental_diagnostic:: -- --ignored --nocapture
//! ```
//!
//! The owner's Timber Wolf was killed by an Elemental in seconds, with no run
//! log on. This stages that fight on `lut4scn1` (`MERCS_SCENE` picks another)
//! at the shipped settings: the player's Mech stands still, the nearest hostile
//! Elemental (`BODYARMR`) is put `MERCS_ELEMENTAL_RANGE` ahead of it (5,000 by
//! default), and every other actor is moved out of the fight. Each tick the
//! player's eight sections are compared with the tick before, and every loss is
//! printed with what else happened on that tick: how far away the Elemental
//! was, its shots in flight near the player, and the step's collision,
//! critical and ammunition counts.
//!
//! `MERCS_ELEMENTALS=all` brings every hostile Elemental in, spread across the
//! player's front; `MERCS_THROTTLE=<0..1>` walks the player forward into them.

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::{MechInput, SECTION_COUNT};
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::movement::Vector3;
use mercs_sim::weapons::WeaponClass;

const SECTION_NAMES: [&str; SECTION_COUNT] = [
    "head", "l.torso", "c.torso", "r.torso", "l.arm", "r.arm", "l.leg", "r.leg",
];

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn name_of(index: u32) -> Option<&'static str> {
    mercs_sim::weapon_catalog::entry_at(index).map(|record| record.name)
}

/// The client's shipped settings, so the fight is the one the owner flew.
fn stand_ins() -> StandIns {
    StandIns {
        // ADR 0014's doubling, as the client ships.
        durability_scale: 2.0,
        spawn_fall_is_harmless: true,
        convergence: mercs_sim::convergence::Convergence::Converged,
        ..crate::common::stand_ins()
    }
}

fn distance(a: Vector3, b: Vector3) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn an_elemental_against_a_standing_timber_wolf() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "lut4scn1".to_string());
    let range: f32 = std::env::var("MERCS_ELEMENTAL_RANGE")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(5_000.0);
    let closure = assembly::closure_of(&resources, &scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
            .expect("the scene assembles");
    measure_actors(&bytes, &mut runtime, &report);
    world::assemble(&bytes, &closure).install(&mut runtime, &report.statics);

    println!("scene {scene}, player {}", report.player_chassis);
    let player = runtime.pilots[0].mech.position;
    let elementals: Vec<usize> = (0..runtime.ai.len())
        .filter(|index| {
            report
                .actor_chassis
                .get(runtime.ai[*index].actor_index)
                .is_some_and(|name| name.eq_ignore_ascii_case("BODYARMR"))
        })
        .collect();
    let allegiance = |index: usize| {
        runtime
            .actor_handles
            .get(runtime.ai[index].actor_index)
            .copied()
            .flatten()
            .and_then(|handle| runtime.world.actors.get(i32::from(handle.slot())))
            .and_then(|object| object.allegiance)
    };
    for index in &elementals {
        println!(
            "  elemental ai {index}, actor {}, allegiance {:?}",
            runtime.ai[*index].actor_index,
            allegiance(*index)
        );
    }
    let chosen = *elementals
        .iter()
        .find(|index| allegiance(**index) == Some(mercs_sim::ai::ActorAllegiance::Opposing))
        .or(elementals.first())
        .expect("the scene fields an Elemental");

    // The Elemental, as built.
    let spec = &runtime.ai[chosen].mech.spec;
    println!(
        "BODYARMR: class {}, {} t, collision radius {}, vertical extent {}",
        spec.actor_class, spec.tonnage, spec.collision_radius, spec.vertical_extent
    );
    for mount in &spec.weapons {
        let class = mount.class;
        println!(
            "  {:>8} at {:?}: {} dmg x {} per cycle, recycle {}, cadence {}, speed {}, range {}..{}, splash-type {}",
            mount.catalog_index.and_then(name_of).unwrap_or("?"),
            mount.location,
            class.damage_per_projectile,
            class.projectiles_per_cycle,
            class.recycle_ticks,
            class.cadence_ticks,
            class.projectile_speed,
            class.minimum_range_units,
            class.maximum_range_units,
            class.weapon_type,
        );
    }
    let wolf = runtime.pilots[0].mech.spec.sections;
    println!("the player's sections (front / rear / internal):");
    for (name, section) in SECTION_NAMES.iter().zip(wolf.iter()) {
        println!(
            "  {name:>8}: {:>6.1} / {:>6.1} / {:>6.1}",
            section.front_armor, section.rear_armor, section.internal
        );
    }

    // Everyone else out of the fight, and the Elemental ahead of the player.
    let heading = runtime.pilots[0].mech.heading_degrees.to_radians();
    let every = std::env::var("MERCS_ELEMENTALS").is_ok_and(|value| value == "all");
    let fielded: Vec<usize> = if every {
        elementals
            .iter()
            .copied()
            .filter(|index| allegiance(*index) == Some(mercs_sim::ai::ActorAllegiance::Opposing))
            .collect()
    } else {
        vec![chosen]
    };
    println!("fielding {} Elemental(s)", fielded.len());
    for index in 0..runtime.ai.len() {
        let Some(handle) = runtime
            .actor_handles
            .get(runtime.ai[index].actor_index)
            .copied()
            .flatten()
        else {
            continue;
        };
        let at = if let Some(order) = fielded.iter().position(|chosen| *chosen == index) {
            // Spread across the front, 20 degrees apart.
            let bearing = heading + (order as f32 - (fielded.len() as f32 - 1.0) / 2.0) * 0.35;
            Vector3 {
                x: player.x + bearing.sin() * range,
                y: player.y,
                z: player.z + bearing.cos() * range,
            }
        } else {
            Vector3 {
                x: player.x + 2_000_000.0 + index as f32 * 10_000.0,
                y: player.y,
                z: player.z + 2_000_000.0,
            }
        };
        runtime.place_actor(handle, at);
    }
    let elemental_handle = runtime
        .actor_handles
        .get(runtime.ai[chosen].actor_index)
        .copied()
        .flatten()
        .expect("the Elemental has a handle");
    let elemental_source = u32::from(elemental_handle.0);

    let throttle: f32 = std::env::var("MERCS_THROTTLE")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0.0);
    let still = MechInput {
        throttle,
        ..MechInput::default()
    };
    let mut before = runtime.pilots[0].mech.sections;
    let mut before_slots = runtime.pilots[0].mech.critical_slots.clone();
    let mut before_marks = runtime.pilots[0].mech.destroyed_marks;
    println!("the player's live sections at the start:");
    for (name, section) in SECTION_NAMES.iter().zip(before.iter()) {
        println!(
            "  {name:>8}: {:>6.1} / {:>6.1} / {:>6.1}",
            section.front_armor, section.rear_armor, section.internal
        );
    }
    let mut total_lost = 0.0f32;
    let mut first_loss: Option<i32> = None;
    // The first fielded Elemental's own state: its sections, its height over
    // the player and whether it is standing on anything.
    let watched = fielded[0];
    let mut its_before = runtime.ai[watched].mech.sections;
    let mut its_peak = f32::MIN;
    let mut its_state = (i16::MIN, -1, false);
    for step in 0..40_000u32 {
        let report = runtime.step(&still);
        let now = runtime.pilots[0].mech.sections;
        let elemental = &runtime.ai[chosen].mech;
        let mut lines = Vec::new();
        for (section, (was, is)) in before.iter().zip(now.iter()).enumerate() {
            let front = was.front_armor - is.front_armor;
            let rear = was.rear_armor - is.rear_armor;
            let internal = was.internal - is.internal;
            if front != 0.0 || rear != 0.0 || internal != 0.0 {
                total_lost += front + rear + internal;
                lines.push(format!(
                    "{}: -{front:.1} front, -{rear:.1} rear, -{internal:.1} internal",
                    SECTION_NAMES[section]
                ));
            }
        }
        if !lines.is_empty() {
            first_loss.get_or_insert(runtime.tick);
            let near = runtime
                .projectiles
                .iter()
                .filter(|projectile| {
                    projectile.source == elemental_source
                        && distance(projectile.position, runtime.pilots[0].mech.position) < 3_000.0
                })
                .count();
            println!(
                "tick {:>6} (+{:>5.2} s since the first loss): range {:>6.0}, elemental dy {:>6.0}, \
                 its shots near {near}, impacts {}, rear hits {}, criticals {}, ammo {}, \
                 heat {:.1}, collided {}: {}",
                runtime.tick,
                (runtime.tick - first_loss.unwrap_or(runtime.tick)) as f32 / 182.0,
                distance(elemental.position, runtime.pilots[0].mech.position),
                elemental.position.y - runtime.pilots[0].mech.position.y,
                report.impacts,
                report.rear_hits,
                report.critical_hits,
                report.ammunition_explosions,
                runtime.pilots[0].mech.heat.current,
                runtime.pilots[0].collision.collided(),
                lines.join("; "),
            );
        }
        if report.critical_hits > 0 || before_marks != runtime.pilots[0].mech.destroyed_marks {
            println!(
                "    criticals {}, weapons destroyed {}, redirected {}, equipment deaths {}, marks {:?}, hobbled {:?}",
                report.critical_hits,
                report.weapons_destroyed,
                report.criticals_redirected,
                report.equipment_deaths,
                runtime.pilots[0].mech.destroyed_marks,
                runtime.pilots[0].mech.hobbled,
            );
            for (section, (was, is)) in before_slots
                .iter()
                .zip(runtime.pilots[0].mech.critical_slots.iter())
                .enumerate()
            {
                if was != is {
                    println!(
                        "    {:>8}: slots {was:?} -> {is:?}, now {:.1} / {:.1} / {:.1}",
                        SECTION_NAMES[section],
                        now[section].front_armor,
                        now[section].rear_armor,
                        now[section].internal
                    );
                }
            }
        }
        {
            let actor = &runtime.ai[watched];
            let state = (
                actor.manoeuvre.current,
                actor.manoeuvre.phase,
                actor.input.jump,
            );
            if state != its_state {
                println!(
                    "  ELEMENTAL tick {:>6}: manoeuvre {} phase {} jets {}, fuel {}, y over the player {:.0}, vertical speed {:.2}",
                    runtime.tick,
                    state.0,
                    state.1,
                    state.2,
                    actor.mech.jump_fuel,
                    actor.mech.position.y - runtime.pilots[0].mech.position.y,
                    actor.mech.motion_y.velocity,
                );
                its_state = state;
            }
        }
        {
            let it = &runtime.ai[watched].mech;
            its_peak = its_peak.max(it.position.y - runtime.pilots[0].mech.position.y);
            if it.sections != its_before {
                let lost: f32 = its_before
                    .iter()
                    .zip(it.sections.iter())
                    .map(|(was, is)| {
                        (was.front_armor - is.front_armor)
                            + (was.rear_armor - is.rear_armor)
                            + (was.internal - is.internal)
                    })
                    .sum();
                println!(
                    "  ELEMENTAL tick {:>6}: lost {lost:.1}, y over the player {:.0} (peak {its_peak:.0}), supported {}, vertical speed {:.1}, destroyed {}",
                    runtime.tick,
                    it.position.y - runtime.pilots[0].mech.position.y,
                    it.supported,
                    it.motion_y.velocity,
                    it.destroyed,
                );
                its_before = it.sections;
            }
        }
        before_slots = runtime.pilots[0].mech.critical_slots.clone();
        before_marks = runtime.pilots[0].mech.destroyed_marks;
        before = now;
        if runtime.pilots[0].mech.destroyed {
            println!(
                "the Timber Wolf is destroyed at tick {} ({:.1} s after the first loss), {total_lost:.1} lost in all",
                runtime.tick,
                (runtime.tick - first_loss.unwrap_or(runtime.tick)) as f32 / 182.0
            );
            break;
        }
        if fielded
            .iter()
            .all(|index| runtime.ai[*index].mech.destroyed)
        {
            println!(
                "every fielded Elemental is destroyed at tick {}",
                runtime.tick
            );
            break;
        }
        if step == 39_999 {
            println!("no kill in 40,000 ticks; {total_lost:.1} lost");
        }
    }
}
