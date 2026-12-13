#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! Where focused fire on a leg actually lands, on a real chassis in a real
//! scene: the instrument for the owner's report that a Timber Wolf's leg
//! would not come off under any amount of fire.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-app --test integration leg_diagnostic:: -- --ignored --nocapture
//! ```

use std::collections::HashMap;

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::{PartThrow, SectionThrows, StandIns};
use mercs_sim::movement::Vector3;
use mercs_sim::weapons::WeaponClass;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins() -> StandIns {
    StandIns {
        place_player_at_spawn: false,
        ..crate::common::stand_ins()
    }
}

/// The client's own throw lists, for the resolver.
fn section_throws_of(model: &ChassisModel) -> SectionThrows {
    let lift = model.feet_offset();
    let mut throws = SectionThrows::default();
    for (section, slot) in throws.iter_mut().enumerate() {
        *slot = model
            .section_part_throws(section as u8)
            .iter()
            .filter(|t| t.flies)
            .map(|t| PartThrow {
                node: t.node,
                part: t.part,
                section: model
                    .node_sections
                    .get(&t.node)
                    .copied()
                    .unwrap_or(section as u8),
                offset: Vector3 {
                    x: t.centre[0],
                    y: t.centre[1] + lift,
                    z: t.centre[2],
                },
                radius: t.radius,
                turns_with_torso: model.turns_with_torso(t.node),
                tilts_with_mount: false,
                half_extents: Vector3 {
                    x: t.half_extents[0],
                    y: t.half_extents[1],
                    z: t.half_extents[2],
                },
            })
            .collect();
    }
    throws
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn focused_fire_on_a_leg() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "lut4scn1".to_string());
    let wanted = std::env::var("MERCS_TARGET").unwrap_or_else(|_| "TIMBRWLF".to_string());
    let closure = assembly::closure_of(&resources, &scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins()).expect("assembles");
    let models: HashMap<String, ChassisModel> = measure_actors(&bytes, &mut runtime, &report);
    let scene_world = world::assemble(&bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    for (index, name) in report.actor_chassis.iter().enumerate() {
        if let (Some(slot), Some(model)) = (runtime.section_throws.get_mut(index), models.get(name))
        {
            *slot = section_throws_of(model);
        }
    }
    if let Some(model) = models.get(&report.player_chassis) {
        runtime.pilots[0].section_throws = section_throws_of(model);
    }
    println!("scene {scene}: chassis {:?}", report.actor_chassis);

    // The target: the first AI actor of the wanted chassis. Every AI is parked
    // so nothing moves or shoots back.
    let target_ai = runtime
        .ai
        .iter()
        .position(|actor| {
            report
                .actor_chassis
                .get(actor.actor_index)
                .is_some_and(|name| name.eq_ignore_ascii_case(&wanted))
        })
        .unwrap_or_else(|| panic!("no {wanted} on {scene}"));
    for actor in &mut runtime.ai {
        actor.rules.state = mercs_sim::ai::UNASSIGNED_STATE;
        actor.input = MechInput::default();
    }
    let target_index = runtime.ai[target_ai].actor_index;
    let model = &models[&report.actor_chassis[target_index]];
    let target_position = runtime.ai[target_ai].mech.position;
    let target_heading = runtime.ai[target_ai].mech.heading_degrees;

    // The leg part to aim at: the lower leg, by suffix; its centre lifted and
    // turned as the chassis is drawn.
    let leg_part = model
        .part_names
        .iter()
        .position(|n| n.ends_with("LLLEG"))
        .expect("a lower leg part");
    let leg_section = model.part_sections[leg_part].expect("tagged");
    let centre = model.part_bounds[leg_part].centre();
    let lift = model.feet_offset();
    let (sin, cos) = target_heading.to_radians().sin_cos();
    let aim_at = Vector3 {
        x: target_position.x + centre[0] * cos + centre[2] * sin,
        y: target_position.y + centre[1] + lift,
        z: target_position.z - centre[0] * sin + centre[2] * cos,
    };
    println!(
        "target {wanted} at ({:.0}, {:.0}, {:.0}) heading {:.0}; leg part {} section {} at ({:.0}, {:.0}, {:.0}), sphere r {:.0}",
        target_position.x,
        target_position.y,
        target_position.z,
        target_heading,
        model.part_names[leg_part],
        leg_section,
        aim_at.x,
        aim_at.y,
        aim_at.z,
        model.part_sphere_radius(leg_part)
    );
    let throws = runtime.section_throws[target_index].clone();
    for (section, list) in throws.iter().enumerate() {
        for t in list {
            if t.part.is_some() {
                println!(
                    "  section {section} part {:?} tag {} offset ({:.0}, {:.0}, {:.0}) r {:.0}",
                    t.part.map(|p| model.part_names[p].as_str()),
                    t.section,
                    t.offset.x,
                    t.offset.y,
                    t.offset.z,
                    t.radius
                );
            }
        }
    }

    // The player, 3,000 units in front of the target, facing it.
    let range = 3_000.0f32;
    let (fx, fz) = (
        target_heading.to_radians().sin(),
        target_heading.to_radians().cos(),
    );
    let player_position = Vector3 {
        x: target_position.x + fx * range,
        y: target_position.y,
        z: target_position.z + fz * range,
    };
    runtime.pilots[0].mech.position = player_position;
    runtime.pilots[0].mech.heading_degrees = (target_position.x - player_position.x)
        .atan2(target_position.z - player_position.z)
        .to_degrees();
    if let Some(index) = runtime.pilots[0].actor_index {
        if let Some(placement) = runtime.actors.get_mut(index) {
            placement.x = player_position.x;
            placement.y = player_position.y;
            placement.z = player_position.z;
            placement.heading_degrees = runtime.pilots[0].mech.heading_degrees;
        }
    }

    // The weapon: the heaviest torso-mounted one, so its muzzle sits near the
    // centre line and its shot lands near the aim.
    let (slot, mount) = runtime.pilots[0]
        .mech
        .spec
        .weapons
        .iter()
        .enumerate()
        .filter(|(_, m)| matches!(m.location, Some(1..=3)))
        .max_by(|a, b| {
            a.1.class
                .damage_per_projectile
                .total_cmp(&b.1.class.damage_per_projectile)
        })
        .expect("a torso weapon");
    let muzzle = runtime
        .actor_muzzles
        .get(runtime.pilots[0].actor_index.unwrap_or(usize::MAX))
        .copied()
        .flatten()
        .and_then(|origins| {
            origins.offset(
                mount.location,
                runtime.pilots[0].mech.heading_degrees,
                runtime.pilots[0].mech.heading_degrees,
                runtime.pilots[0].mech.torso_articulation().pitch,
            )
        })
        .map_or(
            Vector3 {
                x: player_position.x,
                y: player_position.y + 800.0,
                z: player_position.z,
            },
            |o| Vector3 {
                x: player_position.x + o.x,
                y: player_position.y + o.y,
                z: player_position.z + o.z,
            },
        );
    let to = Vector3 {
        x: aim_at.x - muzzle.x,
        y: aim_at.y - muzzle.y,
        z: aim_at.z - muzzle.z,
    };
    let flat = (to.x * to.x + to.z * to.z).sqrt();
    let aim_heading = to.x.atan2(to.z).to_degrees();
    let pitch = to.y.atan2(flat).to_degrees();
    let pan = {
        let mut d = aim_heading - runtime.pilots[0].mech.heading_degrees;
        while d > 180.0 {
            d -= 360.0;
        }
        while d < -180.0 {
            d += 360.0;
        }
        d
    };
    println!(
        "player at ({:.0}, {:.0}, {:.0}) heading {:.1}; weapon slot {slot} ({:?}, {} damage, {} speed) at muzzle ({:.0}, {:.0}, {:.0}); aim heading {:.1} pitch {:.2} -> pan {:.2}, tilt input {:.2}",
        player_position.x,
        player_position.y,
        player_position.z,
        runtime.pilots[0].mech.heading_degrees,
        mount.location,
        mount.class.damage_per_projectile,
        mount.class.projectile_speed,
        muzzle.x,
        muzzle.y,
        muzzle.z,
        aim_heading,
        pitch,
        pan,
        pitch * 2.0
    );

    let aim = MechInput {
        torso_pan: pan,
        torso_tilt: pitch * 2.0,
        selected_weapon: Some(slot),
        ..MechInput::default()
    };
    let fire = MechInput { fire: true, ..aim };

    // Settle the torso, then hold the trigger.
    for _ in 0..180 {
        runtime.step(&aim);
    }
    let dir = runtime.pilots[0].mech.aim_direction();
    println!(
        "settled aim direction ({:.3}, {:.3}, {:.3})",
        dir.x, dir.y, dir.z
    );

    // What the resolver sees: the ray from the muzzle along the settled aim
    // enters the target's box where, and how far in radii is that point from
    // every part?
    let volume = runtime.actor_volumes[target_index].expect("a measured volume");
    let target = volume.in_world(
        0,
        target_position,
        target_heading,
        runtime.ai[target_ai].mech.pitch_degrees,
    );
    println!(
        "target box x {:.0}..{:.0} y {:.0}..{:.0} z {:.0}..{:.0}; model bounds {:?}",
        target.min.x,
        target.max.x,
        target.min.y,
        target.max.y,
        target.min.z,
        target.max.z,
        model.bounds
    );
    let far = Vector3 {
        x: muzzle.x + dir.x * 6_000.0,
        y: muzzle.y + dir.y * 6_000.0,
        z: muzzle.z + dir.z * 6_000.0,
    };
    if let Some(hit) = mercs_sim::projectiles::segment_hit(muzzle, far, &target, &[]) {
        let along = hit.distance / 6_000.0;
        let entry = Vector3 {
            x: muzzle.x + (far.x - muzzle.x) * along,
            y: muzzle.y + (far.y - muzzle.y) * along,
            z: muzzle.z + (far.z - muzzle.z) * along,
        };
        let (sin, cos) = target_heading.to_radians().sin_cos();
        let (dx, dy, dz) = (
            entry.x - target_position.x,
            entry.y - target_position.y,
            entry.z - target_position.z,
        );
        let local = Vector3 {
            x: dx * cos - dz * sin,
            y: dy,
            z: dx * sin + dz * cos,
        };
        println!(
            "entry at ({:.0}, {:.0}, {:.0}) = local ({:.0}, {:.0}, {:.0}), normal ({:.1}, {:.1}, {:.1})",
            entry.x,
            entry.y,
            entry.z,
            local.x,
            local.y,
            local.z,
            hit.normal.x,
            hit.normal.y,
            hit.normal.z
        );
        let mut radii: Vec<(f32, String, u8)> = Vec::new();
        for list in throws.iter() {
            for t in list {
                if let Some(p) = t.part {
                    let (ex, ey, ez) = (
                        local.x - t.offset.x,
                        local.y - t.offset.y,
                        local.z - t.offset.z,
                    );
                    let r = (ex * ex + ey * ey + ez * ez).sqrt() / t.radius.max(1.0);
                    radii.push((r, model.part_names[p].clone(), t.section));
                }
            }
        }
        radii.sort_by(|a, b| a.0.total_cmp(&b.0));
        radii.dedup_by(|a, b| a.1 == b.1);
        for (r, name, section) in radii.iter().take(6) {
            println!("  {name} (section {section}): {r:.2} radii");
        }
    } else {
        println!("the aim ray misses the target box entirely");
    }

    let mut hits = [0u32; 8];
    let mut damage = [0f32; 8];
    let (mut restored, mut thrown, mut impacts, mut shot_parts) = (0u64, 0u64, 0u64, 0u64);
    let mut leg_zeroed = 0u32;
    let mut first_events = Vec::new();
    for tick in 0..6_000u32 {
        let before: Vec<f32> = runtime.ai[target_ai]
            .mech
            .sections
            .iter()
            .map(|s| s.front_armor + s.rear_armor + s.internal)
            .collect();
        let before_internal = runtime.ai[target_ai].mech.sections[leg_section as usize].internal;
        let report = runtime.step(&fire);
        let after: Vec<f32> = runtime.ai[target_ai]
            .mech
            .sections
            .iter()
            .map(|s| s.front_armor + s.rear_armor + s.internal)
            .collect();
        for s in 0..8 {
            if after[s] < before[s] {
                hits[s] += 1;
                damage[s] += before[s] - after[s];
            }
        }
        let after_internal = runtime.ai[target_ai].mech.sections[leg_section as usize].internal;
        if before_internal > 0.0 && after_internal <= 1.0 && after_internal != before_internal {
            leg_zeroed += 1;
        }
        restored += report.sections_restored;
        thrown += report.parts_thrown;
        impacts += report.impacts;
        shot_parts += report.parts_shot;
        if after_internal != before_internal && first_events.len() < 40 {
            let gone: Vec<i32> = runtime
                .thrown_nodes_of_actor(target_index)
                .iter()
                .copied()
                .collect();
            let leg_nodes: Vec<i32> = runtime.section_throws[target_index][leg_section as usize]
                .iter()
                .map(|t| t.node)
                .collect();
            first_events.push(format!(
                "   gone {gone:?}; leg list nodes {leg_nodes:?}; pitch {:.1}",
                runtime.ai[target_ai].mech.pitch_degrees
            ));
            let m = &runtime.ai[target_ai].mech;
            let other = if leg_section == 7 { 6 } else { 7 };
            first_events.push(format!(
                "tick {tick}: leg {:.1} -> {:.1} (armour {:.1}), other leg internal {:.1}, restored {} thrown {} impacts {} impairment {:.2}",
                before_internal, after_internal, m.sections[leg_section as usize].front_armor,
                m.sections[other].internal, report.sections_restored, report.parts_thrown, report.impacts, m.impairment
            ));
        }
        if tick % 1_000 == 999 {
            let m = &runtime.ai[target_ai].mech;
            println!(
                "tick {}: impacts {impacts}, hits per section {:?}, damage {:?}; leg internal {:.1}, impairment {:.2}, fall {:?}, restored {restored}, thrown {thrown}, parts shot {shot_parts}",
                tick + 1,
                hits,
                damage.map(|d| d.round()),
                m.sections[leg_section as usize].internal,
                m.impairment,
                m.fall
            );
        }
    }
    for line in first_events {
        println!("{line}");
    }
    println!(
        "leg reached zero-or-restored {leg_zeroed} times; sections restored {restored}; parts thrown {thrown}"
    );
}
