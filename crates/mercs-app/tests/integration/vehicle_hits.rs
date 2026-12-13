#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **What a vehicle is to the damage path, and what a fight against one
//! counts** (round nine's lane vehicle-hits; the owner's report that
//! bet4scn1's SRM Carriers keep firing weapons that have been destroyed,
//! and that the damage a vehicle takes before it dies is inconsistent).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration vehicle_hits:: -- --ignored --nocapture
//! ```
//!
//! `VEHICLE_HITS_SCENE` names the scene (default `bet4scn1`).

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use std::collections::HashMap;

pub(crate) const SECTIONS: [&str; 8] = ["HD", "LT", "CT", "RT", "LA", "RA", "LL", "RL"];

fn stand_ins(leg_loss: mercs_sim::mission_runtime::LegLoss) -> StandIns {
    StandIns {
        leg_loss,
        ..crate::common::stand_ins()
    }
}

fn scene() -> String {
    std::env::var("VEHICLE_HITS_SCENE").unwrap_or_else(|_| "bet4scn1".to_owned())
}

/// `scene` assembled as a flight is, its actors measured and given the
/// client's part boxes.
pub(crate) fn flight(
    bytes: &[u8],
    scene: &str,
    leg_loss: mercs_sim::mission_runtime::LegLoss,
) -> (
    MissionRuntime,
    assembly::AssemblyReport,
    HashMap<String, ChassisModel>,
) {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins(leg_loss))
            .unwrap_or_else(|| panic!("{scene} assembles"));
    let models = measure_actors(bytes, &mut runtime, &report);
    for (index, name) in report.actor_chassis.iter().enumerate() {
        if let (Some(slot), Some(model)) = (runtime.section_throws.get_mut(index), models.get(name))
        {
            *slot = crate::hitbox_diagnostic::section_throws_of(model);
        }
        // Which throws carry each muzzle, as the session gives them (`RULE`
        // 95's second column; read only when such a weapon goes).
        if let (Some(slot), Some(model)) =
            (runtime.muzzle_carriers.get_mut(index), models.get(name))
        {
            *slot = mercs_sim::thrown_muzzles::carriers(
                model.muzzle_carriers(),
                model.aim_node_carriers(),
            );
        }
    }
    if let Some(model) = models.get(&report.player_chassis) {
        runtime.pilots[0].section_throws = crate::hitbox_diagnostic::section_throws_of(model);
        runtime.pilots[0].muzzle_carriers =
            mercs_sim::thrown_muzzles::carriers(model.muzzle_carriers(), model.aim_node_carriers());
    }
    world::assemble(bytes, &closure).install(&mut runtime, &report.statics);
    (runtime, report, models)
}

fn weapon_name(index: Option<u32>) -> &'static str {
    index
        .and_then(mercs_sim::weapon_catalog::entry_at)
        .map_or("?", |e| e.name)
}

/// **The census of what each actor in the scene is**: its class, its eight
/// sections' armour and structure, every weapon with the section its
/// critical code lives in and the section it fires from, and the parts of
/// its model by the section tag a hit on them lands on.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_each_actor_is_to_the_damage_path() {
    let bytes = archive();
    let scene = scene();
    let (runtime, report, models) = flight(
        &bytes,
        &scene,
        mercs_sim::mission_runtime::LegLoss::TwoStage,
    );
    for (ai, actor) in runtime.ai.iter().enumerate() {
        let mech = &actor.mech;
        let chassis = report
            .actor_chassis
            .get(actor.actor_index)
            .cloned()
            .unwrap_or_default();
        let configuration = report
            .actor_configurations
            .get(actor.actor_index)
            .cloned()
            .unwrap_or_default();
        let label = report
            .actor_labels
            .get(actor.actor_index)
            .cloned()
            .unwrap_or_default();
        println!(
            "== AI {ai} actor {} {chassis} {configuration} \"{label}\" class {} mech {} emplacement {}",
            actor.actor_index,
            mech.spec.actor_class,
            mech.is_mech(),
            mech.is_emplacement()
        );
        let sections: Vec<String> = mech
            .sections
            .iter()
            .zip(SECTIONS)
            .map(|(s, n)| format!("{n}({},{},{})", s.front_armor, s.rear_armor, s.internal))
            .collect();
        println!("   sections {}", sections.join(" "));
        let total: f32 = mech
            .sections
            .iter()
            .map(|s| s.front_armor + s.rear_armor + s.internal)
            .sum();
        println!("   total armour+structure {total}");
        for (s, codes) in mech.critical_slots.iter().enumerate() {
            if !codes.is_empty() {
                println!("   crits {} {:?}", SECTIONS[s], codes);
            }
        }
        for (w, slot) in mech.slots.iter().enumerate() {
            let code = slot.mount.equipment_code;
            let in_sections: Vec<&str> = mech
                .critical_slots
                .iter()
                .enumerate()
                .filter(|(_, codes)| codes.contains(&code))
                .map(|(s, _)| SECTIONS[s])
                .collect();
            println!(
                "   weapon {w} {} code {code} fires from {:?} crit in {:?}",
                weapon_name(slot.mount.catalog_index),
                slot.mount.location.map(|l| SECTIONS[l as usize]),
                in_sections
            );
        }
        if let Some(model) = models.get(&chassis) {
            // **Where each location's shots leave from**, and which thrown
            // section takes that muzzle's node (or an ancestor) with it.
            let throws = runtime.section_throws.get(actor.actor_index);
            for (location, node) in model.fire_origin_nodes.iter().enumerate() {
                let Some(node) = *node else { continue };
                let mut chain = vec![node];
                let mut at = node;
                while let Some(&parent) = model.node_parents.get(&at) {
                    if parent == at || chain.len() > 32 {
                        break;
                    }
                    chain.push(parent);
                    at = parent;
                }
                let mut carried: Vec<String> = Vec::new();
                if let Some(throws) = throws {
                    for (s, list) in throws.iter().enumerate() {
                        for t in list {
                            if chain.contains(&t.node) {
                                let name = t
                                    .part
                                    .and_then(|p| model.part_names.get(p).cloned())
                                    .unwrap_or_else(|| format!("node{}", t.node));
                                carried.push(format!("{}:{name}", SECTIONS[s]));
                            }
                        }
                    }
                }
                println!(
                    "   muzzle {} node {node} at {:?}, thrown with {}",
                    SECTIONS[location],
                    model.fire_origins[location].map(|o| o.map(|v| v.round())),
                    if carried.is_empty() {
                        "nothing".to_owned()
                    } else {
                        carried.join(" ")
                    }
                );
            }
            let mut by_tag: Vec<Vec<String>> = vec![Vec::new(); 9];
            for (part, name) in model.part_names.iter().enumerate() {
                let tag = model.part_sections.get(part).copied().flatten();
                let slot = tag.map_or(8, |t| (t as usize).min(8));
                by_tag[slot].push(name.clone());
            }
            for (slot, names) in by_tag.iter().enumerate() {
                if names.is_empty() {
                    continue;
                }
                let tag = if slot == 8 {
                    "untagged"
                } else {
                    SECTIONS[slot]
                };
                println!("   parts tagged {tag}: {}", names.join(" "));
            }
            if let Some(throws) = runtime.section_throws.get(actor.actor_index) {
                for (s, list) in throws.iter().enumerate() {
                    if list.is_empty() {
                        continue;
                    }
                    let parts: Vec<String> = list
                        .iter()
                        .map(|t| {
                            format!(
                                "{}[{}]",
                                t.part
                                    .and_then(|p| model.part_names.get(p).cloned())
                                    .unwrap_or_else(|| format!("node{}", t.node)),
                                SECTIONS.get(t.section as usize).copied().unwrap_or("?")
                            )
                        })
                        .collect();
                    println!("   throws {}: {}", SECTIONS[s], parts.join(" "));
                }
            }
        } else {
            println!("   no model");
        }
    }
}

/// One shot's kind, from the catalog.
#[derive(Clone, Copy)]
struct Shot {
    name: &'static str,
    damage: f32,
    impact_effect: i32,
    weapon_type: i32,
}

fn shot_of(name: &'static str) -> Shot {
    let index = mercs_sim::weapon_catalog::index_of(name)
        .unwrap_or_else(|| panic!("{name} in the catalog"));
    let class = mercs_sim::weapon_catalog::class(index).expect("class");
    Shot {
        name,
        damage: class.damage_per_projectile,
        impact_effect: class.impact_effect,
        weapon_type: class.weapon_type,
    }
}

fn armour_and_structure(mech: &mercs_sim::mech::MechState) -> [f32; 8] {
    std::array::from_fn(|s| {
        let d = mech.sections[s];
        d.front_armor + d.rear_armor + d.internal
    })
}

/// What one trial against one vehicle counted.
#[derive(Debug, Default, Clone)]
struct Trial {
    shots: u32,
    /// Shots after which the vehicle's sections did not change at all.
    no_change: u32,
    /// Shots that changed more than one section (a splash among them).
    several: u32,
    /// Damage the sections lost, armour and structure, below zero included.
    taken: f32,
    /// The same, counted only where the section still had something.
    taken_live: f32,
    /// Per section, the shots that changed it.
    by_section: [u32; 8],
    died_at_shot: Option<u32>,
    /// The order the sections' marks were first set in.
    marks: Vec<usize>,
    /// Ticks a destroyed weapon left its phase after it was destroyed.
    destroyed_fired: u32,
    weapons_destroyed: usize,
    weapons: usize,
    cause: String,
    /// Every projectile's end before the death, any shooter's: on an
    /// actor, on the world, on the ground.
    ends: [u64; 3],
    /// Cycles a weapon opened (left its ready phase) while the part its
    /// muzzle hangs under was already thrown (`RULE` 95's second column):
    /// both builds fire them on, the owner's rule none.
    stranded_fired: u32,
    /// Per weapon: its name and the section it is assigned to, the cycles
    /// it opened, the shot after which it was destroyed, and the shot after
    /// which its muzzle's part was thrown.
    states: Vec<(String, u32, Option<u32>, Option<u32>)>,
}

/// The two presets' damage rules that differ: the leg loss and the
/// missiles' aim; the torso draw (`RULE` 95), whose salted roll is a
/// control; and whether a weapon whose muzzle is thrown fires on (95's
/// second column), whose firing on is the other.
type Rules = (
    mercs_sim::mission_runtime::LegLoss,
    mercs_sim::projectiles::MissileAim,
    mercs_sim::torso_draw::TorsoDraw,
    mercs_sim::thrown_muzzles::ThrownMuzzles,
);

/// One vehicle fired on from `bearing` with `shot` until it dies or
/// `limit` shots have been fired, a shot every 24 ticks from 15 m.
fn trial(
    bytes: &[u8],
    scene: &str,
    ai: usize,
    bearing_degrees: f32,
    shot: Shot,
    limit: u32,
    rules: Rules,
) -> Trial {
    let (mut runtime, report, models) = flight(bytes, scene, rules.0);
    runtime.missile_aim = rules.1;
    runtime.torso_draw = rules.2;
    runtime.thrown_muzzles = rules.3;
    // Blows land from the first shot, not from the player's start-up.
    runtime.open_damage_gate();
    let chassis = report.actor_chassis[runtime.ai[ai].actor_index].clone();
    let model = models.get(&chassis).expect("model");
    // Each weapon's muzzle's carriers, by its fire location.
    let carriers = model.muzzle_carriers();
    let carried_by: Vec<u8> = runtime.ai[ai]
        .mech
        .slots
        .iter()
        .map(|s| s.mount.location.map_or(0, |l| carriers[usize::from(l)]))
        .collect();
    // `VEHICLE_HITS_ENGAGE=1`: the player stands on the shots' bearing and
    // takes no harm, so the vehicle fights back and its weapons' cycles
    // count.
    let engage = std::env::var("VEHICLE_HITS_ENGAGE").is_ok_and(|e| e == "1");
    let centre_y = (model.bounds.min[1] + model.bounds.max[1]) / 2.0;
    let source = runtime.player_shot_source();
    // A medium laser's recycle is 90 ticks; any multiple of three is the
    // salted roll's worst case, and 25 its control.
    let every: u32 = std::env::var("VEHICLE_HITS_EVERY")
        .ok()
        .and_then(|e| e.parse().ok())
        .unwrap_or(24);
    let mut out = Trial {
        weapons: runtime.ai[ai].mech.slots.len(),
        ..Trial::default()
    };
    let mut marked = [false; 8];
    let mut before = armour_and_structure(&runtime.ai[ai].mech);
    let mut phases: Vec<_> = runtime.ai[ai]
        .mech
        .slots
        .iter()
        .map(|s| (s.destroyed, s.phase, s.projectiles_remaining))
        .collect();
    let mut states: Vec<(String, u32, Option<u32>, Option<u32>)> = runtime.ai[ai]
        .mech
        .slots
        .iter()
        .map(|s| {
            (
                format!(
                    "{}@{}",
                    weapon_name(s.mount.catalog_index),
                    s.mount.location.map_or("?", |l| SECTIONS[usize::from(l)])
                ),
                0,
                None,
                None,
            )
        })
        .collect();
    // The sections whose own throw has come (a mark standing at a tick's
    // end on a section that throws: a held leg's is cleared at once).
    let mut thrown = [false; 8];
    for tick in 0..(limit * every + 200) {
        if tick % every == 0 && out.shots < limit && out.died_at_shot.is_none() {
            let at = runtime.ai[ai].mech.position;
            let target = mercs_sim::movement::Vector3 {
                x: at.x,
                y: at.y + centre_y,
                z: at.z,
            };
            let r = bearing_degrees.to_radians();
            let from = mercs_sim::movement::Vector3 {
                x: target.x + r.sin() * 1_500.0,
                y: target.y + 150.0,
                z: target.z + r.cos() * 1_500.0,
            };
            let d = [target.x - from.x, target.y - from.y, target.z - from.z];
            let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let _ = runtime.projectiles.spawn(mercs_sim::projectiles::Spawn {
                position: from,
                velocity: mercs_sim::movement::Vector3 {
                    x: d[0] / length * 300.0,
                    y: d[1] / length * 300.0,
                    z: d[2] / length * 300.0,
                },
                acceleration: mercs_sim::movement::Vector3::default(),
                damage: shot.damage,
                heat_payload: 0.0,
                source,
                impact_effect: shot.impact_effect,
                lifetime_ticks: 200,
                cadence_remainder: 0,
                weapon_type: shot.weapon_type,
                streak: false,
                carries_light: false,
                target: None,
            });
            out.shots += 1;
        }
        if engage {
            let at = runtime.ai[ai].mech.position;
            let r = bearing_degrees.to_radians();
            runtime.pilots[0].mech.position = mercs_sim::movement::Vector3 {
                x: at.x + r.sin() * 1_500.0,
                y: at.y,
                z: at.z + r.cos() * 1_500.0,
            };
            for section in &mut runtime.pilots[0].mech.sections {
                section.front_armor = 1.0e6;
                section.rear_armor = 1.0e6;
                section.internal = 1.0e6;
            }
        }
        let step = runtime.step(&mercs_sim::mech::MechInput::default());
        if out.died_at_shot.is_none() {
            let world = step.scenery_impacts + step.ground_impacts;
            out.ends[0] += step.impacts.saturating_sub(world);
            out.ends[1] += step.scenery_impacts;
            out.ends[2] += step.ground_impacts;
        }
        let mech = &runtime.ai[ai].mech;
        for (w, slot) in mech.slots.iter().enumerate() {
            let now = (slot.destroyed, slot.phase, slot.projectiles_remaining);
            // Destroyed before this tick and changed in it.
            if phases[w].0 && now != phases[w] {
                out.destroyed_fired += 1;
            }
            // A cycle opened.
            let opened = phases[w].1 == mercs_sim::weapons::SlotPhase::Ready
                && now.1 != mercs_sim::weapons::SlotPhase::Ready;
            if opened {
                states[w].1 += 1;
                if (0..8).any(|s| thrown[s] && carried_by[w] & (1 << s) != 0) {
                    out.stranded_fired += 1;
                }
            }
            if now.0 && states[w].2.is_none() {
                states[w].2 = Some(out.shots);
            }
            phases[w] = now;
        }
        for s in [0, 2, 4, 5, 6, 7] {
            if mech.destroyed_marks[s] && !thrown[s] {
                thrown[s] = true;
                for (w, state) in states.iter_mut().enumerate() {
                    if carried_by[w] & (1 << s) != 0 && state.3.is_none() {
                        state.3 = Some(out.shots);
                    }
                }
            }
        }
        for (s, m) in mech.destroyed_marks.iter().enumerate() {
            if *m && !marked[s] {
                marked[s] = true;
                out.marks.push(s);
            }
        }
        if tick % every == every - 1 && out.died_at_shot.is_none() {
            let now = armour_and_structure(mech);
            let mut changed = 0;
            for s in 0..8 {
                let lost = before[s] - now[s];
                if lost.abs() > 1e-4 {
                    changed += 1;
                    out.by_section[s] += 1;
                    out.taken += lost;
                    out.taken_live += lost.min(before[s].max(0.0));
                }
            }
            if out.shots > 0 && out.died_at_shot.is_none() {
                match changed {
                    0 => out.no_change += 1,
                    1 => {}
                    _ => out.several += 1,
                }
            }
            before = now;
            if mech.destroyed && out.died_at_shot.is_none() {
                out.died_at_shot = Some(out.shots);
                out.cause = format!(
                    "marks {:?}",
                    out.marks.iter().map(|s| SECTIONS[*s]).collect::<Vec<_>>()
                );
            }
        }
    }
    let mech = &runtime.ai[ai].mech;
    out.weapons_destroyed = mech.slots.iter().filter(|s| s.destroyed).count();
    out.states = states;
    out
}

/// **The fight census**: every vehicle of the scene (every AI actor that is
/// not a Mech) fired on from eight bearings with each weapon of
/// `VEHICLE_HITS_SHOTS`, under each preset's damage rules, until it dies; the
/// shots, the damage and the sections it took, the shots that changed
/// nothing, and any destroyed weapon that fired. `VEHICLE_HITS_CHASSIS` names one
/// chassis.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_fight_against_each_vehicle() {
    use mercs_sim::mission_runtime::LegLoss;
    use mercs_sim::projectiles::MissileAim;
    let bytes = archive();
    let scene = scene();
    let (runtime, report, _) = flight(&bytes, &scene, LegLoss::TwoStage);
    let vehicles: Vec<(usize, String)> = runtime
        .ai
        .iter()
        .enumerate()
        .filter(|(_, a)| !a.mech.is_mech())
        .map(|(i, a)| (i, report.actor_chassis[a.actor_index].clone()))
        .collect();
    drop(runtime);
    let only = std::env::var("VEHICLE_HITS_CHASSIS").ok();
    let names = std::env::var("VEHICLE_HITS_SHOTS").unwrap_or_else(|_| "MLAS,SRM6".to_owned());
    let weapons: Vec<Shot> = names
        .split(',')
        .map(|n| shot_of(Box::leak(n.to_owned().into_boxed_str())))
        .collect();
    use mercs_sim::thrown_muzzles::ThrownMuzzles;
    use mercs_sim::torso_draw::TorsoDraw;
    // Every column with the torso drawn (`RULE` 95's first); the thrown
    // muzzles firing on (both builds', `-fire`) against destroyed (the
    // owner's, both presets).
    let presets: [(&str, Rules); 4] = [
        (
            "classic-fire",
            (
                LegLoss::ClassicRoll,
                MissileAim::Original,
                TorsoDraw::Drawn,
                ThrownMuzzles::FireOn,
            ),
        ),
        (
            "enhanced-fire",
            (
                LegLoss::TwoStage,
                MissileAim::SphereCentre,
                TorsoDraw::Drawn,
                ThrownMuzzles::FireOn,
            ),
        ),
        (
            "classic",
            (
                LegLoss::ClassicRoll,
                MissileAim::Original,
                TorsoDraw::Drawn,
                ThrownMuzzles::Destroyed,
            ),
        ),
        (
            "enhanced",
            (
                LegLoss::TwoStage,
                MissileAim::SphereCentre,
                TorsoDraw::Drawn,
                ThrownMuzzles::Destroyed,
            ),
        ),
    ];
    let bearings: u32 = std::env::var("VEHICLE_HITS_BEARINGS")
        .ok()
        .and_then(|b| b.parse().ok())
        .unwrap_or(8);
    let mut violations = 0;
    let mut stranded = std::collections::BTreeMap::<&str, u32>::new();
    for (ai, chassis) in &vehicles {
        if only
            .as_deref()
            .is_some_and(|o| !o.eq_ignore_ascii_case(chassis))
        {
            continue;
        }
        for shot in &weapons {
            for (preset, rules) in presets {
                let mut kills = Vec::new();
                for b in 0..bearings {
                    let bearing = b as f32 * 360.0 / bearings as f32;
                    let t = trial(&bytes, &scene, *ai, bearing, *shot, 400, rules);
                    println!(
                        "AI {ai} {chassis} {} {preset} bearing {bearing:>5.1}: shots {} died {:?} taken {:.0} live {:.0} no-change {} several {} by {:?} {} weapons {}/{} destroyed-fired {} stranded-fired {} ends (actor, world, ground) {:?}",
                        shot.name,
                        t.shots,
                        t.died_at_shot,
                        t.taken,
                        t.taken_live,
                        t.no_change,
                        t.several,
                        t.by_section,
                        t.cause,
                        t.weapons_destroyed,
                        t.weapons,
                        t.destroyed_fired,
                        t.stranded_fired,
                        t.ends
                    );
                    // (name, cycles opened, destroyed after shot, its
                    // muzzle's part thrown after shot)
                    println!("    weapons {:?}", t.states);
                    violations += t.destroyed_fired;
                    *stranded.entry(preset).or_default() += t.stranded_fired;
                    kills.push(t.died_at_shot);
                }
                println!(
                    "AI {ai} {chassis} {} {preset}: shots to kill {kills:?}",
                    shot.name
                );
            }
        }
    }
    println!("destroyed weapons that changed after destruction: {violations}");
    println!("cycles opened by a weapon whose muzzle's part was thrown, by column: {stranded:?}");
}

/// **A carrier fights on after its turret** (`RULE` 95's second column):
/// every SRM Carrier of the scene (`VEHICLE_HITS_SCENE`, bet4scn1 by
/// default) with the player standing 50 m off and taking no harm, so it
/// wakes and fires; after `VEHICLE_HITS_WAKE` ticks (2,000) the turret alone
/// is shot from straight above, a medium laser every 25 ticks, until the
/// right arm goes; then `VEHICLE_HITS_AFTER` ticks (3,000) more with no shot.
/// Per weapon, the cycles it opened before the throw and after it, and
/// whether it ended destroyed, under each preset's damage rules with the
/// thrown muzzles firing on (both builds') and destroyed (the owner's).
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_carrier_fights_on_after_its_turret() {
    use mercs_sim::mission_runtime::LegLoss;
    use mercs_sim::projectiles::MissileAim;
    use mercs_sim::thrown_muzzles::ThrownMuzzles;
    use mercs_sim::torso_draw::TorsoDraw;
    let bytes = archive();
    let scene = scene();
    let env = |name: &str, default: u32| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let (wake, after) = (
        env("VEHICLE_HITS_WAKE", 2_000),
        env("VEHICLE_HITS_AFTER", 3_000),
    );
    let laser = shot_of("MLAS");
    let (runtime, report, _) = flight(&bytes, &scene, LegLoss::TwoStage);
    let carriers: Vec<usize> = runtime
        .ai
        .iter()
        .enumerate()
        .filter(|(_, a)| report.actor_chassis[a.actor_index].eq_ignore_ascii_case("tankc"))
        .map(|(i, _)| i)
        .collect();
    drop(runtime);
    let columns: [(&str, Rules); 4] = [
        (
            "classic-fire",
            (
                LegLoss::ClassicRoll,
                MissileAim::Original,
                TorsoDraw::Drawn,
                ThrownMuzzles::FireOn,
            ),
        ),
        (
            "enhanced-fire",
            (
                LegLoss::TwoStage,
                MissileAim::SphereCentre,
                TorsoDraw::Drawn,
                ThrownMuzzles::FireOn,
            ),
        ),
        (
            "classic",
            (
                LegLoss::ClassicRoll,
                MissileAim::Original,
                TorsoDraw::Drawn,
                ThrownMuzzles::Destroyed,
            ),
        ),
        (
            "enhanced",
            (
                LegLoss::TwoStage,
                MissileAim::SphereCentre,
                TorsoDraw::Drawn,
                ThrownMuzzles::Destroyed,
            ),
        ),
    ];
    let mut stranded_by_column = std::collections::BTreeMap::<&str, u32>::new();
    for &ai in &carriers {
        for (column, rules) in columns {
            let (mut runtime, _, _) = flight(&bytes, &scene, rules.0);
            runtime.missile_aim = rules.1;
            runtime.torso_draw = rules.2;
            runtime.thrown_muzzles = rules.3;
            runtime.open_damage_gate();
            let actor = runtime.ai[ai].actor_index;
            let turret = runtime.section_throws[actor][5]
                .first()
                .copied()
                .expect("the turret is the right arm's part");
            let source = runtime.player_shot_source();
            let slots = runtime.ai[ai].mech.slots.len();
            let names: Vec<String> = runtime.ai[ai]
                .mech
                .slots
                .iter()
                .map(|s| {
                    format!(
                        "{}@{}",
                        weapon_name(s.mount.catalog_index),
                        s.mount.location.map_or("?", |l| SECTIONS[usize::from(l)])
                    )
                })
                .collect();
            let mut before = vec![0u32; slots];
            let mut later = vec![0u32; slots];
            let mut phases: Vec<_> = runtime.ai[ai].mech.slots.iter().map(|s| s.phase).collect();
            let (mut thrown_at, mut shots, mut ended) = (None::<u32>, 0u32, None::<u32>);
            for tick in 0..(wake + 20_000) {
                let at = runtime.ai[ai].mech.position;
                runtime.pilots[0].mech.position = mercs_sim::movement::Vector3 {
                    x: at.x + 5_000.0,
                    y: at.y,
                    z: at.z,
                };
                for section in &mut runtime.pilots[0].mech.sections {
                    section.front_armor = 1.0e6;
                    section.rear_armor = 1.0e6;
                    section.internal = 1.0e6;
                }
                if tick >= wake && thrown_at.is_none() && tick % 25 == 0 {
                    let heading = runtime.ai[ai].mech.heading_degrees;
                    let target = turret.place(at, heading);
                    let from = mercs_sim::movement::Vector3 {
                        x: target.x,
                        y: target.y + 3_000.0,
                        z: target.z,
                    };
                    let _ = runtime.projectiles.spawn(mercs_sim::projectiles::Spawn {
                        position: from,
                        velocity: mercs_sim::movement::Vector3 {
                            x: 0.0,
                            y: -300.0,
                            z: 0.0,
                        },
                        acceleration: mercs_sim::movement::Vector3::default(),
                        damage: laser.damage,
                        heat_payload: 0.0,
                        source,
                        impact_effect: laser.impact_effect,
                        lifetime_ticks: 200,
                        cadence_remainder: 0,
                        weapon_type: laser.weapon_type,
                        streak: false,
                        carries_light: false,
                        target: None,
                    });
                    shots += 1;
                }
                let _ = runtime.step(&mercs_sim::mech::MechInput::default());
                let mech = &runtime.ai[ai].mech;
                for (w, slot) in mech.slots.iter().enumerate() {
                    let opened = phases[w] == mercs_sim::weapons::SlotPhase::Ready
                        && slot.phase != mercs_sim::weapons::SlotPhase::Ready;
                    if opened {
                        if thrown_at.is_some() {
                            later[w] += 1;
                        } else {
                            before[w] += 1;
                        }
                    }
                    phases[w] = slot.phase;
                }
                if thrown_at.is_none() && mech.destroyed_marks[5] {
                    thrown_at = Some(tick);
                }
                if mech.destroyed && ended.is_none() {
                    ended = Some(tick);
                }
                if ended.is_some() || thrown_at.is_some_and(|t| tick >= t + after) {
                    break;
                }
            }
            let mech = &runtime.ai[ai].mech;
            let destroyed: Vec<bool> = mech.slots.iter().map(|s| s.destroyed).collect();
            // A weapon whose muzzle the right arm's throw carries and whose
            // own section is not the right arm.
            let carriers = runtime.muzzle_carriers[actor];
            let stranded: u32 = mech
                .slots
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    s.mount
                        .location
                        .is_some_and(|l| l != 5 && carriers[usize::from(l)] & (1 << 5) != 0)
                })
                .map(|(w, _)| later[w])
                .sum();
            *stranded_by_column.entry(column).or_default() += stranded;
            println!(
                "AI {ai} tankc {column}: turret thrown at tick {thrown_at:?} after {shots} shots, dead at {ended:?}; weapons {names:?} cycles before {before:?} after {later:?} destroyed {destroyed:?}; cycles from under the gone turret {stranded}"
            );
        }
    }
    println!(
        "cycles opened after the turret's throw by a weapon whose muzzle went with it, by column: {stranded_by_column:?}"
    );
}

/// The node chain from `node` up to the model's root.
fn ancestry(model: &ChassisModel, node: i32) -> Vec<i32> {
    let mut chain = vec![node];
    let mut at = node;
    while let Some(&parent) = model.node_parents.get(&at) {
        if parent == at || chain.len() > 64 {
            break;
        }
        chain.push(parent);
        at = parent;
    }
    chain
}

/// **The corpus census, by the situation**: every distinct spawned chassis
/// and loadout of the 108 mission scenes, and for each of its weapons
/// whether a direct hit can reach the section its critical code lives in
/// (some part the resolver meets is tagged to it) and whether its muzzle
/// comes off with another section's throw while the weapon stays live.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_spawned_weapon_against_the_parts_that_carry_it() {
    use mercs_sim::mission_runtime::LegLoss;
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let mut seen = std::collections::BTreeSet::new();
    let (mut loadouts, mut weapons, mut unreachable, mut stranded) = (0, 0, 0, 0);
    // Weapons whose location authors no muzzle on a chassis that authors
    // some (the original's fire slot refuses them), and on one that
    // authors none (`DUMBFUCK` and `VEHICLEI`: the archive's records agree,
    // `every_authored_muzzle_record_against_the_decode`).
    let (mut unmuzzled, mut bare) = (0, 0);
    let mut by_class: std::collections::BTreeMap<i32, [usize; 4]> = Default::default();
    for scene in assembly::mission_scenes(&resources) {
        let (runtime, report, models) = flight(&bytes, &scene, LegLoss::TwoStage);
        for actor in &runtime.ai {
            let chassis = report.actor_chassis[actor.actor_index].to_ascii_lowercase();
            let configuration = report.actor_configurations[actor.actor_index].to_ascii_lowercase();
            if !seen.insert((chassis.clone(), configuration.clone())) {
                continue;
            }
            let Some(model) = models.get(&report.actor_chassis[actor.actor_index]) else {
                continue;
            };
            let Some(throws) = runtime.section_throws.get(actor.actor_index) else {
                continue;
            };
            loadouts += 1;
            let mech = &actor.mech;
            let class = mech.spec.actor_class;
            let mut reachable: std::collections::BTreeSet<usize> = throws
                .iter()
                .flatten()
                .filter(|t| t.part.is_some() && t.radius > 0.0)
                .map(|t| usize::from(t.section))
                .collect();
            // A part tagged to the centre torso is code 3, which the
            // dispatcher draws over all three torsos.
            if reachable.contains(&2) {
                reachable.extend([1, 3]);
            }
            let row = by_class.entry(class).or_default();
            row[0] += 1;
            let mut notes = Vec::new();
            let (mut row_unreachable, mut row_stranded) = (false, false);
            for slot in &mech.slots {
                weapons += 1;
                let Some(location) = slot.mount.location.map(usize::from) else {
                    continue;
                };
                let name = weapon_name(slot.mount.catalog_index);
                if !reachable.contains(&location) {
                    unreachable += 1;
                    row_unreachable = true;
                    notes.push(format!("{name}@{} unreachable", SECTIONS[location]));
                }
                if let Some(node) = model.fire_origin_nodes[location] {
                    let chain = ancestry(model, node);
                    let others: std::collections::BTreeSet<&str> = throws
                        .iter()
                        .enumerate()
                        // The sections whose own throw comes while the
                        // actor lives: the arms and the legs (a side torso
                        // throws nothing of its own, the head and the centre
                        // torso only with the death).
                        .filter(|(s, list)| {
                            *s != location
                                && *s >= 4
                                && list.iter().any(|t| chain.contains(&t.node))
                        })
                        .map(|(s, _)| SECTIONS[s])
                        .collect();
                    // The rule's own reckoning (`RULE` 95's second column)
                    // finds the same sections.
                    let bits = model.muzzle_carriers()[location];
                    let by_rule: std::collections::BTreeSet<&str> = (4..8)
                        .filter(|s| *s != location && bits & (1 << s) != 0)
                        .map(|s| SECTIONS[s])
                        .collect();
                    assert_eq!(by_rule, others, "{chassis} {configuration} {location}");
                    if !others.is_empty() {
                        stranded += 1;
                        row_stranded = true;
                        notes.push(format!(
                            "{name}@{} muzzle thrown with {others:?}",
                            SECTIONS[location]
                        ));
                    }
                } else if model.fire_origin_nodes.iter().any(Option::is_some) {
                    unmuzzled += 1;
                    notes.push(format!("{name}@{} no muzzle", SECTIONS[location]));
                } else {
                    bare += 1;
                }
            }
            if row_unreachable {
                row[1] += 1;
            }
            if row_stranded {
                row[2] += 1;
            }
            if !notes.is_empty() {
                row[3] += 1;
                println!(
                    "{scene:<9} {chassis:<9} {configuration:<9} class {class} reachable {:?}: {}",
                    reachable.iter().map(|s| SECTIONS[*s]).collect::<Vec<_>>(),
                    notes.join("; ")
                );
            }
        }
    }
    for (class, row) in &by_class {
        println!(
            "class {class}: {} loadouts, {} with a weapon no direct hit reaches, {} with a muzzle another section throws",
            row[0], row[1], row[2]
        );
    }
    println!(
        "{loadouts} distinct AI loadouts, {weapons} weapons: {unreachable} in a section no part is tagged to, {stranded} whose muzzle another section throws (the arms' and legs' throws, which come while it lives)"
    );
    println!(
        "{unmuzzled} weapons in a location with no muzzle on a chassis that authors some; {bare} on a chassis that authors none"
    );
}

/// Every chassis stem the shell's catalogue names (`mercs_campaign::catalog::CHASSIS`,
/// its 71 entries, the duplicate Commando once): the Mechs a player can buy
/// and fly, whatever the scenes spawn.
const CATALOGUE_STEMS: [&str; 70] = [
    "bodyarmr",
    "hornet",
    "commando",
    "mongoose",
    "bttlhawk",
    "javelin",
    "urbanMec",
    "isjenner",
    "panther",
    "raven",
    "assassin",
    "cicada",
    "clint",
    "sentinel",
    "whitworth",
    "vindicator",
    "wolftrap",
    "centurion",
    "crab",
    "hnchback",
    "trebuchet",
    "grimreap",
    "dragon",
    "quikdraw",
    "bombader",
    "catapult",
    "jagermec",
    "flashman",
    "orion",
    "rakshasa",
    "awesome",
    "hatamoto",
    "salamndr",
    "thug",
    "victor",
    "zeus",
    "stalker",
    "cyclops",
    "highlander",
    "mauler",
    "anihilat",
    "atlas",
    "elementl",
    "firemoth",
    "kitfox",
    "jenner",
    "phantom",
    "nova",
    "strmcrow",
    "maddog",
    "cauldron",
    "hellbrgr",
    "lineback",
    "grizzly",
    "summoner",
    "timbrwlf",
    "gargoyle",
    "naga",
    "warhawk",
    "executnr",
    "direwolf",
    "kodiak",
    "stuka",
    "riever",
    "slayer",
    "thrush",
    "chippewa",
    "stingray",
    "shilone",
    "sholagar",
];

/// **The chassis census** (`RULE` 95's second column): for every chassis
/// of the catalogue and every chassis the 108 scenes spawn, each fire
/// location's muzzle against the throws that carry it, so whatever a
/// player mounts there is covered and not only the loadouts the scenes
/// spawn. A location is **stranded** when an arm's or a leg's throw (the
/// ones that come while the actor lives) carries it and the location is
/// not that section: a weapon there fires on under both builds' rule and
/// goes with the part under the owner's.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_chassis_muzzle_against_the_throws_that_carry_it() {
    use mercs_assets::chassis_model;
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    // **Truncated to eight, as the game names the resource**
    // (`mercs_session::launch::chassis_of`): the archive's `BWD` names are
    // eight characters (`CENTURIO`, `HIGHLAND`), so a full stem finds none.
    let mut names: std::collections::BTreeSet<String> = CATALOGUE_STEMS
        .iter()
        .map(|s| s.chars().take(8).collect::<String>().to_ascii_lowercase())
        .collect();
    for scene in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
        if let Some((_, report)) = assembly::assemble(
            &bytes,
            &closure,
            &groups,
            &catalog,
            stand_ins(mercs_sim::mission_runtime::LegLoss::TwoStage),
        ) {
            names.extend(report.actor_chassis.iter().map(|n| n.to_ascii_lowercase()));
            names.insert(report.player_chassis.to_ascii_lowercase());
        }
    }
    names.remove("");
    let (mut chassis, mut origins, mut stranded) = (0, 0, 0);
    for name in &names {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let carriers = model.muzzle_carriers();
        let authored = model
            .fire_origin_nodes
            .iter()
            .filter(|n| n.is_some())
            .count();
        if model.parts == 0 {
            println!("{name:<10} no BWD of that name");
            continue;
        }
        if authored == 0 {
            println!("{name:<10} no fire origins");
            continue;
        }
        chassis += 1;
        origins += authored;
        let mut notes = Vec::new();
        for (location, bits) in carriers.iter().enumerate() {
            if model.fire_origin_nodes[location].is_none() {
                continue;
            }
            let by: Vec<&str> = (0..8)
                .filter(|s| bits & (1 << s) != 0)
                .map(|s| SECTIONS[s])
                .collect();
            let others: Vec<&str> = (4..8)
                .filter(|s| *s != location && bits & (1 << s) != 0)
                .map(|s| SECTIONS[s])
                .collect();
            if !others.is_empty() {
                stranded += 1;
                notes.push(format!(
                    "{} STRANDED by {others:?} (all {by:?})",
                    SECTIONS[location]
                ));
            } else {
                notes.push(format!("{} {by:?}", SECTIONS[location]));
            }
        }
        println!("{name:<10} {}", notes.join("; "));
    }
    println!(
        "{chassis} chassis with fire origins, {origins} origins: {stranded} carried by an arm's or a leg's throw not their own"
    );
}

/// **Every `POFO` record read raw against the decode.** An independent pass
/// over the chunk stream (the namespace rebase and the store by location
/// alone, as both builds' dispatcher arm does it: `0x100723EC`, 8-bit
/// `0x10064CFA`, a later record for a location overwriting an earlier one),
/// compared with `ChassisModel::fire_origin_nodes` for every `BWD` resource
/// that authors any. The counts are the scratch Python walk's, which shares
/// no code with the crates; the 8-bit archive's records are the same.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_authored_muzzle_record_against_the_decode() {
    use mercs_assets::chassis_model;
    use mercs_formats::{bwd, bwd_scene, prj_directory};
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group");
    let (mut resources, mut records, mut disagreements) = (0, 0, Vec::new());
    for symbol in &group.symbols {
        let Some(entry) = group.resources.iter().find(|r| r.id == symbol.resource_id) else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(chunks) = bwd_scene::scene_chunks(content, &file) else {
            continue;
        };
        let (mut counter, mut base) = (0i32, 0i32);
        let mut raw: [Option<i32>; 8] = [None; 8];
        let mut here = 0;
        for chunk in &chunks {
            match chunk.tag() {
                Some("MON\0") => {
                    counter += 0x1_0000;
                    base = counter;
                }
                Some("MOFF") => base = 0,
                Some("POFO") if chunk.bytes.len() >= 12 => {
                    let key = i32::from(i16::from_le_bytes([chunk.bytes[8], chunk.bytes[9]]));
                    let location = i16::from_le_bytes([chunk.bytes[10], chunk.bytes[11]]);
                    here += 1;
                    let slot = usize::try_from(location).expect("a location the array holds");
                    raw[slot] = Some(base + key);
                }
                _ => {}
            }
        }
        if here == 0 {
            continue;
        }
        resources += 1;
        records += here;
        let model =
            chassis_model::geometry(&bytes, &symbol.name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.fire_origin_nodes != raw {
            disagreements.push(format!(
                "{}: raw {raw:?} decoded {:?}",
                symbol.name, model.fire_origin_nodes
            ));
        }
        let map: String = (0..8)
            .map(|l| {
                format!(
                    "{}{} ",
                    SECTIONS[l],
                    if raw[l].is_some() { '+' } else { '-' }
                )
            })
            .collect();
        if raw.iter().any(Option::is_none) {
            println!("{:<9} {map}", symbol.name);
        }
    }
    println!(
        "{resources} resources author {records} POFO records; {} disagree with the decode",
        disagreements.len()
    );
    for line in &disagreements {
        println!("  {line}");
    }
    assert!(disagreements.is_empty());
    assert_eq!((resources, records), (115, 709));
}

/// The authored fire origins nearest a location that has none: the first
/// whose node hangs under a part tagged to that location, and the nearest by
/// distance to the location's tagged parts (or to the aim node, when no part
/// is tagged to it).
fn muzzle_candidates(model: &ChassisModel, location: usize) -> (Option<usize>, String) {
    // `node_sections` and `part_sections` are zero-based, as the location is.
    let tag = u8::try_from(location).expect("eight locations");
    let tagged: Vec<i32> = model
        .node_sections
        .iter()
        .filter(|(_, s)| **s == tag)
        .map(|(n, _)| *n)
        .collect();
    let authored: Vec<usize> = (0..8)
        .filter(|l| model.fire_origin_nodes[*l].is_some())
        .collect();
    let on_part = authored.iter().copied().find(|l| {
        let node = model.fire_origin_nodes[*l].expect("authored");
        ancestry(model, node).iter().any(|n| tagged.contains(n))
    });
    // The location's tagged parts' box, by their own triangles.
    let mut min = [f32::MAX; 3];
    let mut max = [f32::MIN; 3];
    for (index, section) in model.part_sections.iter().enumerate() {
        if *section != Some(tag) {
            continue;
        }
        if let Some(b) = model.part_bounds.get(index).filter(|b| !b.is_empty()) {
            for axis in 0..3 {
                min[axis] = min[axis].min(b.min[axis]);
                max[axis] = max[axis].max(b.max[axis]);
            }
        }
    }
    let (reference, against) = if min[0] <= max[0] {
        (
            [0, 1, 2].map(|a| f32::midpoint(min[a], max[a])),
            "its parts' centre",
        )
    } else if let Some(eye) = model.eye_origin {
        (eye, "the aim node, no part tagged")
    } else {
        (model.sphere_centre, "the sphere's centre")
    };
    let distance = |l: usize| {
        let o = model.fire_origins[l].expect("authored");
        ((o[0] - reference[0]).powi(2)
            + (o[1] - reference[1]).powi(2)
            + (o[2] - reference[2]).powi(2))
        .sqrt()
    };
    let nearest = authored
        .iter()
        .copied()
        .min_by(|a, b| distance(*a).total_cmp(&distance(*b)));
    let parts: Vec<&str> = model
        .part_sections
        .iter()
        .enumerate()
        .filter(|(_, s)| **s == Some(tag))
        .filter_map(|(i, _)| model.part_names.get(i).map(String::as_str))
        .collect();
    let note = format!(
        "parts tagged {}: {parts:?}; reference {reference:.0?} ({against}); nearest {}",
        SECTIONS[location],
        nearest.map_or("none".into(), |l| format!(
            "{} at {:.0} ({:.0?})",
            SECTIONS[l],
            distance(l),
            model.fire_origins[l].expect("authored")
        ))
    );
    (on_part, note)
}

/// **The weapons whose location authors no muzzle, record by record**: over
/// the 108 mission scenes, every distinct AI loadout's weapon whose body
/// location has no `POFO` node. Both builds' fire slot returns at a null
/// muzzle (`0x1006C573`, 8-bit `0x10061006`) before the ammunition, the
/// projectile, the sounds and the heat, so the original never fires one;
/// this project fires it from the stand-in height. For each: how many
/// actors carry it, the nearest authored muzzle a correction could give it,
/// and its sustained damage a minute (ammunition and heat aside). See
/// `docs/behavior/weapons-without-a-muzzle.md`.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_weapon_without_a_muzzle_and_its_nearest() {
    use mercs_sim::mission_runtime::LegLoss;
    use std::collections::{BTreeMap, BTreeSet};
    type Loadout = (String, String);
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let mut spawned: BTreeMap<Loadout, (usize, BTreeSet<String>)> = BTreeMap::new();
    let mut rows: BTreeMap<Loadout, Vec<String>> = BTreeMap::new();
    let mut unfired: BTreeMap<Loadout, f32> = BTreeMap::new();
    let (mut unmuzzled, mut bare, mut legs) = (0, 0, Vec::new());
    for scene in assembly::mission_scenes(&resources) {
        let (runtime, report, models) = flight(&bytes, &scene, LegLoss::TwoStage);
        for actor in &runtime.ai {
            let chassis = report.actor_chassis[actor.actor_index].to_ascii_lowercase();
            let configuration = report.actor_configurations[actor.actor_index].to_ascii_lowercase();
            let key = (chassis.clone(), configuration.clone());
            let entry = spawned.entry(key.clone()).or_default();
            entry.0 += 1;
            entry.1.insert(scene.to_string());
            if entry.0 > 1 {
                continue;
            }
            let Some(model) = models.get(&report.actor_chassis[actor.actor_index]) else {
                continue;
            };
            for slot in &actor.mech.slots {
                let Some(location) = slot.mount.location.map(usize::from) else {
                    continue;
                };
                let name = weapon_name(slot.mount.catalog_index);
                if location >= 6 {
                    legs.push(format!(
                        "{chassis} {configuration} {name}@{}",
                        SECTIONS[location]
                    ));
                }
                if model.fire_origin_nodes[location].is_some() {
                    continue;
                }
                let class = &slot.mount.class;
                let period =
                    class.recycle_ticks + class.cadence_ticks * class.projectiles_per_cycle;
                let per_minute = if period > 0 {
                    class.damage_per_projectile * class.projectiles_per_cycle as f32 * 181.0 * 60.0
                        / period as f32
                } else {
                    0.0
                };
                *unfired.entry(key.clone()).or_default() += per_minute;
                let authored: Vec<&str> = (0..8)
                    .filter(|l| model.fire_origin_nodes[*l].is_some())
                    .map(|l| SECTIONS[l])
                    .collect();
                let row = if authored.is_empty() {
                    bare += 1;
                    format!(
                        "{name}@{}: the chassis authors no muzzle; {per_minute:.0}/min",
                        SECTIONS[location]
                    )
                } else {
                    unmuzzled += 1;
                    let (on_part, note) = muzzle_candidates(model, location);
                    format!(
                        "{name}@{}: authored {authored:?}; under its own part {}; {note}; {per_minute:.0}/min",
                        SECTIONS[location],
                        on_part.map_or("none", |l| SECTIONS[l])
                    )
                };
                rows.entry(key.clone()).or_default().push(row);
            }
        }
    }
    for (key, list) in &rows {
        let (count, scenes) = &spawned[key];
        println!(
            "{} {}: {count} actors in {} scenes {scenes:?}; {:.0}/min unfired in the original",
            key.0,
            key.1,
            scenes.len(),
            unfired[key]
        );
        for row in list {
            println!("    {row}");
        }
    }
    println!(
        "{} distinct AI loadouts; {unmuzzled} weapons in a location with no muzzle on a chassis that authors some, {bare} on a chassis that authors none; leg weapons {legs:?}",
        spawned.len()
    );
}

/// **`RULE` 97's census** (ADR 0177): every weapon on a spawned AI loadout
/// whose location its chassis authors no muzzle for, over the 108 mission
/// scenes, with the muzzle the rule gives it
/// (`mercs_sim::missing_muzzles`): its side pair's, else the aim node, and
/// where that sits in the chassis's frame against the stand-in's. Under the
/// rule before (the control) every one is the stand-in's. See
/// `docs/behavior/weapons-without-a-muzzle.md`.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_weapon_without_a_muzzle_and_the_muzzle_the_rule_gives_it() {
    use mercs_sim::missing_muzzles::{MissingMuzzles, MuzzleSource};
    use mercs_sim::mission_runtime::LegLoss;
    use std::collections::{BTreeMap, BTreeSet};
    type Loadout = (String, String);
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let mut spawned: BTreeMap<Loadout, (usize, BTreeSet<String>)> = BTreeMap::new();
    let mut rows: BTreeMap<Loadout, Vec<String>> = BTreeMap::new();
    let (mut weapons, mut paired, mut aimed) = (0, 0, 0);
    for scene in assembly::mission_scenes(&resources) {
        let (runtime, report, models) = flight(&bytes, &scene, LegLoss::TwoStage);
        for actor in &runtime.ai {
            let chassis = report.actor_chassis[actor.actor_index].to_ascii_lowercase();
            let configuration = report.actor_configurations[actor.actor_index].to_ascii_lowercase();
            let key = (chassis.clone(), configuration.clone());
            let entry = spawned.entry(key.clone()).or_default();
            entry.0 += 1;
            entry.1.insert(scene.to_string());
            if entry.0 > 1 {
                continue;
            }
            let Some(model) = models.get(&report.actor_chassis[actor.actor_index]) else {
                continue;
            };
            let origins = runtime.actor_muzzles[actor.actor_index];
            for slot in &actor.mech.slots {
                let Some(location) = slot.mount.location else {
                    continue;
                };
                if model.fire_origin_nodes[usize::from(location)].is_some() {
                    continue;
                }
                weapons += 1;
                let name = weapon_name(slot.mount.catalog_index);
                let origins = origins.unwrap_or_else(|| {
                    panic!("{chassis} {configuration}: no fire origins measured")
                });
                assert_eq!(
                    origins.muzzle_source(Some(location), MissingMuzzles::StandIn),
                    MuzzleSource::StandIn,
                    "{chassis} {configuration} {name}: the control is the stand-in"
                );
                let source = origins.muzzle_source(Some(location), MissingMuzzles::Borrowed);
                let from = match source {
                    MuzzleSource::SidePair(pair) => {
                        paired += 1;
                        format!("side pair {}", SECTIONS[usize::from(pair)])
                    }
                    MuzzleSource::AimNode => {
                        aimed += 1;
                        "aim node".to_owned()
                    }
                    other => panic!("{chassis} {configuration} {name}: {other:?}"),
                };
                let at = origins
                    .source_offset(source, 0.0, 0.0, 0.0, 0.0)
                    .expect("a borrowed muzzle has a place");
                // And the throws that take it under `RULE` 95's second
                // column, as the runtime reads them for this weapon.
                let carriers = runtime.muzzle_carriers[actor.actor_index];
                let bits = source.carrier_index().map_or(0, |index| carriers[index]);
                let goes_with: Vec<&str> = (0..8)
                    .filter(|s| bits & (1 << s) != 0)
                    .map(|s| SECTIONS[s])
                    .collect();
                rows.entry(key.clone()).or_default().push(format!(
                    "{name}@{}: {from}, at ({:.0}, {:.0}, {:.0}) against the stand-in's (0, {:.0}, 0); goes with the throw of {goes_with:?}",
                    SECTIONS[usize::from(location)],
                    at.x,
                    at.y,
                    at.z,
                    runtime.stand_ins().muzzle_height
                ));
            }
        }
    }
    for (key, list) in &rows {
        let (count, scenes) = &spawned[key];
        println!(
            "{} {}: {count} actors in {} scenes {scenes:?}",
            key.0,
            key.1,
            scenes.len()
        );
        for row in list {
            println!("    {row}");
        }
    }
    println!(
        "{weapons} weapons with no muzzle of their own on {} of {} distinct AI loadouts: {paired} take their side pair's, {aimed} the aim node; the stand-in for every one under the control",
        rows.len(),
        spawned.len()
    );
    assert_eq!(weapons, 39, "the census's 39 (round ten's muzzle-census)");
    assert_eq!(rows.len(), 14, "on its 14 loadouts");
    assert_eq!(paired + aimed, weapons, "none left to the stand-in");
}

/// **The five weapons the original's `MEK` join places differently, and
/// what moves with them** (`RULE` 98, `mercs_sim::mek_join`): for each, its
/// location under the join before and under the original's, the muzzle each
/// gives it under `RULE` 97 (own, side pair, aim node) and where that muzzle
/// sits on the model, the throws that take it under `RULE` 95's second
/// column, and the locations whose critical slots hold its code, which is
/// what a critical hit and a section's loss find it by under either join.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_weapon_the_original_join_moves_and_its_muzzle() {
    use mercs_assets::chassis_model;
    use mercs_sim::mek_join::MekJoin;
    use mercs_sim::missing_muzzles::MissingMuzzles;
    let bytes = archive();
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let mut moved = 0;
    for (chassis, configuration) in [
        ("assassin", "asafastd"),
        ("catapult", "cat01std"),
        ("naga", "nga00std"),
    ] {
        let mech = assembly::mech_from_pair(&bytes, chassis, configuration, &catalog, 1.0)
            .unwrap_or_else(|| panic!("{configuration} on {chassis} builds"));
        let model = chassis_model::geometry(&bytes, chassis, chassis_model::NEAREST_DETAIL_LEVEL);
        let origins = mercs_app::geometry::fire_origins(&model)
            .unwrap_or_else(|| panic!("{chassis} authors fire origins"));
        let carriers =
            mercs_sim::thrown_muzzles::carriers(model.muzzle_carriers(), model.aim_node_carriers());
        let authored: Vec<&str> = (0..8)
            .filter(|l| model.fire_origin_nodes[*l].is_some())
            .map(|l| SECTIONS[l])
            .collect();
        println!("{configuration} on {chassis}: muzzles authored at {authored:?}");
        for mount in &mech.spec.weapons {
            if mount.location == mount.original_location {
                continue;
            }
            moved += 1;
            let name = weapon_name(mount.catalog_index);
            let held_by: Vec<&str> = mech
                .critical_slots
                .iter()
                .enumerate()
                .filter(|(_, codes)| codes.contains(&mount.equipment_code))
                .map(|(s, _)| SECTIONS[s])
                .collect();
            println!(
                "  {name} code {}: critical slots in {held_by:?}",
                mount.equipment_code
            );
            for join in [MekJoin::FirstMatch, MekJoin::Original] {
                let location = mount.location_under(join);
                let source = origins.muzzle_source(location, MissingMuzzles::Borrowed);
                let at = origins
                    .source_offset(source, 0.0, 0.0, 0.0, 0.0)
                    .expect("a muzzle has a place");
                let bits = source.carrier_index().map_or(0, |index| carriers[index]);
                let goes_with: Vec<&str> = (0..8)
                    .filter(|s| bits & (1 << s) != 0)
                    .map(|s| SECTIONS[s])
                    .collect();
                println!(
                    "    {join:?}: @{} fires from {source:?} at ({:.0}, {:.0}, {:.0}); its muzzle goes with the throw of {goes_with:?}",
                    location.map_or("?", |l| SECTIONS[usize::from(l)]),
                    at.x,
                    at.y,
                    at.z,
                );
            }
        }
    }
    assert_eq!(moved, 5, "the moved weapons have changed");
}
