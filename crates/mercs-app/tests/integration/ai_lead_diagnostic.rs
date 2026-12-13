#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! **Who leads, and what leading does to a fight** (`RULE` 118, ADR 0240),
//! measured rather than flown.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-app --test integration ai_lead_diagnostic:: -- --ignored --nocapture --test-threads 1
//! ```
//!
//! **The census** walks every mission scene's spawns and prints each whose
//! pilot slot (serialized slot 6) names record 6 or 8, the records whose
//! `+0x18` selects the leading aim routine `0x100053AF`.
//!
//! **The duel** stands one such actor of a real scene, on its own chassis
//! and muzzles, with every slot carrying one class (a medium laser, a large
//! laser, a PPC, an AC/10), and moves the player's Mech round it on a circle at 200 m or 400 m,
//! always crossing its line of fire, at 6 a tick (a walk) or 12 (a run). Every
//! other actor is taken 20 km away. It counts the shots the actor fires and
//! the impacts on the player, for 180 s after a 10 s start, under the rule
//! before 118 and under each column's value, with each column's convergence
//! (Classic the recovered aim, Enhanced the closing one) and lead velocity
//! (`RULE` 115). The player is moved kinematically (its position and its
//! integration velocity written each tick), so the velocity the lead reads is
//! the one the player crosses at; the shooter is held where it stands.
//! `MERCS_LEAD_SCENE` names the scene (`lut4scn1` by default: its Mad Cat flies record 6).

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::ai_lead::AiLead;
use mercs_sim::convergence::Convergence;
use mercs_sim::lead_rise::LeadRise;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::weapons::WeaponClass;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// `mission_fight`'s settings, MEDIUM, with the column's convergence.
fn stand_ins(convergence: Convergence) -> StandIns {
    StandIns {
        difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
        place_player_at_spawn: false,
        convergence,
        ..crate::common::stand_ins()
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn census_of_leading_pilots() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let mut rows = 0usize;
    let mut by_record = [0usize; 9];
    let mut spawns = 0usize;
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        for member in &groups.members {
            spawns += 1;
            let record = (member.serialized_state[6] & 0xFF) as usize;
            if record < 9 {
                by_record[record] += 1;
            }
            if record != 6 && record != 8 {
                continue;
            }
            rows += 1;
            let allegiance = groups
                .groups
                .iter()
                .find(|g| g.index == member.group_index)
                .and_then(|g| g.allegiance);
            println!(
                "LEAD {scene:<9} | g{:<2} | {:<12} | record {record} | {:<10} | {:<10} | {:?} {:?}",
                member.group_index,
                format!("{allegiance:?}"),
                member.chassis_resource,
                member.configuration,
                member.label_a,
                member.resource,
            );
        }
    }
    println!(
        "scenes {}, spawns {spawns}, by pilot record {by_record:?}, leading {rows}",
        scenes.len()
    );
}

/// One duel's counts.
#[derive(Debug, Default, Clone, Copy)]
struct Duel {
    shots: u64,
    hits: u64,
    attacking_ticks: u64,
    ticks: u64,
    /// The player's speed as the lead reads it after each step, summed.
    speed_read: f64,
}

const START_TICKS: u64 = 1_810;
const COUNT_TICKS: u64 = 32_580;
const AWAY: f32 = 2_000_000.0;

#[allow(clippy::too_many_arguments)]
fn duel(
    bytes: &[u8],
    scene: &str,
    class_name: &str,
    range: f32,
    speed: f32,
    convergence: Convergence,
    lead_rise: LeadRise,
    rule: AiLead,
) -> Duel {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins(convergence))
            .expect("the scene assembles");
    measure_actors(bytes, &mut runtime, &report);
    runtime.ai_lead = rule;
    runtime.lead_rise = lead_rise;
    let k = runtime
        .ai
        .iter()
        .position(|a| {
            mercs_sim::pilot::record(a.config.pilot_index).leads && a.mech.spec.actor_class == 1
        })
        .unwrap_or_else(|| panic!("{scene} places no leading Mech"));
    let index = mercs_sim::weapon_catalog::index_of(class_name).expect("the class");
    let class = catalog(index).expect("the class");
    for slot in &mut runtime.ai[k].mech.slots {
        slot.mount.class = class;
        slot.mount.catalog_index = Some(index);
    }
    runtime.ai[k]
        .mech
        .ammunition
        .push(mercs_sim::ammunition::Bin {
            class_index: index,
            rounds: mercs_sim::ammunition::UNLIMITED,
        });
    let others: Vec<usize> = (0..runtime.ai.len()).filter(|j| *j != k).collect();
    let centre = runtime.ai[k].mech.position;
    let player = runtime.shot_source(0);
    let shooter = runtime.actor_handles[runtime.ai[k].actor_index].map(|h| u32::from(h.0));
    let mut theta = 0.0f32;
    let mut out = Duel::default();
    for tick in 0..START_TICKS + COUNT_TICKS {
        for (n, j) in others.iter().enumerate() {
            let mech = &mut runtime.ai[*j].mech;
            mech.position.x = AWAY + n as f32 * 20_000.0;
            mech.position.z = AWAY;
            mech.motion_x.velocity = 0.0;
            mech.motion_z.velocity = 0.0;
        }
        {
            let mech = &mut runtime.ai[k].mech;
            mech.position.x = centre.x;
            mech.position.z = centre.z;
            mech.motion_x.velocity = 0.0;
            mech.motion_z.velocity = 0.0;
        }
        theta += speed / range;
        let (s, c) = theta.sin_cos();
        let mech = &mut runtime.pilots[0].mech;
        mech.position.x = centre.x + range * s;
        mech.position.z = centre.z + range * c;
        mech.motion_x.velocity = speed * c;
        mech.motion_z.velocity = -speed * s;
        mech.heading_degrees = (c).atan2(-s).to_degrees();
        let step = runtime.step(&MechInput::default());
        if tick < START_TICKS {
            continue;
        }
        out.ticks += 1;
        out.shots += step.ai_fired;
        out.hits += runtime
            .step_impacts
            .iter()
            .filter(|i| i.target == player && shooter.is_none_or(|s| i.source == s))
            .count() as u64;
        let read = runtime.lead_velocity(&runtime.pilots[0].mech);
        out.speed_read += f64::from((read.x * read.x + read.z * read.z).sqrt());
        if runtime.ai[k].state() == mercs_sim::ai::AiState::Attack as i16 {
            out.attacking_ticks += 1;
        }
    }
    out
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_leading_pilot_against_a_crossing_mech() {
    let bytes = archive();
    let scene = std::env::var("MERCS_LEAD_SCENE").unwrap_or_else(|_| "lut4scn1".into());
    let classes: Vec<String> = std::env::var("MERCS_LEAD_CLASSES")
        .map(|v| v.split(',').map(str::to_owned).collect())
        .unwrap_or_else(|_| vec!["MLAS".into(), "LLAS".into(), "PPC".into(), "AC10".into()]);
    // `MERCS_LEAD_PRESETS=Classic` (or `Enhanced`) flies one preset's rows.
    let presets = std::env::var("MERCS_LEAD_PRESETS").ok();
    println!("scene {scene}; {COUNT_TICKS} ticks counted after {START_TICKS}");
    println!(
        "ROW preset | class | range m | speed | rule | shots | hits | hit % | shots/min | attack % | speed read"
    );
    // Classic's rows fly its column before `RULE` 127 (the 16-bit build's
    // tilt) against its column from 127 (the 8-bit build's led tilt); its
    // unled rows are ADR 0240's.
    for (preset, convergence, rise, rules) in [
        (
            "Classic",
            Convergence::Classic,
            LeadRise::Level,
            [AiLead::Bearing, AiLead::BearingAndPitch],
        ),
        (
            "Enhanced",
            Convergence::Converged,
            LeadRise::Ground,
            [AiLead::Unled, AiLead::BearingAndPitch],
        ),
    ] {
        if presets
            .as_deref()
            .is_some_and(|p| !p.eq_ignore_ascii_case(preset))
        {
            continue;
        }
        for class in &classes {
            for range in [40_000.0f32, 20_000.0] {
                for speed in [6.0f32, 12.0] {
                    for rule in rules {
                        let d = duel(&bytes, &scene, class, range, speed, convergence, rise, rule);
                        let minutes = d.ticks as f32 / 181.0 / 60.0;
                        println!(
                            "ROW {preset} | {class} | {:.0} | {speed} | {rule:?} | {} | {} | {:.1} | {:.1} | {:.0} | {:.2}",
                            range / 100.0,
                            d.shots,
                            d.hits,
                            if d.shots > 0 {
                                100.0 * d.hits as f32 / d.shots as f32
                            } else {
                                0.0
                            },
                            d.shots as f32 / minutes,
                            100.0 * d.attacking_ticks as f32 / d.ticks as f32,
                            d.speed_read / d.ticks as f64,
                        );
                    }
                }
            }
        }
    }
}
