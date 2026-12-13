#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! **Who the group trigger reaches** (`RULE` 119, ADR 0241): an AI pilot
//! whose record has a mode (records 2, 3 and 4) presses the current group's
//! trigger, `+0x27`, and every ready weapon of the group the alpha strike
//! marked fires together, where under the rule before the cursor's one slot
//! fired.
//!
//! - `mode_pilots_by_scene`: the census, every mission scene's AI actors by
//!   pilot record, and the ones whose record has a mode.
//! - `who_the_group_trigger_reaches`: each scene with a mode pilot flown
//!   with the player standing, under Enhanced (the rule) and Enhanced with
//!   the cursor's trigger (the rule before, a Custom ruleset): the mode
//!   pilots' firing cycles a minute by weapon, the player's damage taken and
//!   the mode pilots' heat, over the first minutes of contact.
//!
//! Archive tests: `MERCS_PRJ` names the archive. `MERCS_GROUP_FIRE_SCENES`
//! (comma-separated) narrows the second.
//!
//! ```text
//! cargo test --release -p mercs-session --test ai_group_fire -- --ignored --nocapture
//! ```

use std::collections::BTreeMap;

use mercs_campaign::ruleset::{AiGroupFire, Rules, Ruleset};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::weapons::SlotPhase;

/// Ticks a second.
const SECOND: f32 = 181.0;
/// The window measured from first contact: three minutes.
const WINDOW: i32 = 3 * 60 * 181;
/// The longest a scene is flown waiting for contact.
const CONTACT_BY: i32 = 6 * 60 * 181;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// `scene` as a flight under `ruleset` starts it.
fn mission(bytes: &[u8], scene: &str, ruleset: Ruleset) -> MissionRuntime {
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
    runtime
}

/// Enhanced with the cursor's trigger: the rule before, a Custom ruleset.
fn cursor_trigger() -> Ruleset {
    Ruleset {
        rules: Rules {
            ai_group_fire: AiGroupFire::Cursor,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    }
}

fn scenes(bytes: &[u8]) -> Vec<String> {
    let resources = mercs_assets::mission_runtime::bwd_resources(bytes);
    let mut scenes = mercs_assets::mission_runtime::mission_scenes(&resources);
    scenes.sort();
    scenes
}

/// The AI slots whose pilot record has a mode.
fn mode_pilots(runtime: &MissionRuntime) -> Vec<usize> {
    (0..runtime.ai.len())
        .filter(|&i| mercs_sim::pilot::record(runtime.ai[i].config.pilot_index).mode != 0)
        .collect()
}

/// **The census**: every mission scene's AI actors by pilot record (record
/// x count), and those whose record has a mode.
#[test]
#[ignore = "archive census"]
fn mode_pilots_by_scene() {
    let bytes = archive();
    let mut with = 0;
    let all = scenes(&bytes);
    for scene in &all {
        let runtime = mission(&bytes, scene, Ruleset::ENHANCED);
        let mut records: BTreeMap<u8, usize> = BTreeMap::new();
        for actor in &runtime.ai {
            *records.entry(actor.config.pilot_index).or_default() += 1;
        }
        let modes = mode_pilots(&runtime);
        if !modes.is_empty() {
            with += 1;
        }
        let records: Vec<String> = records
            .iter()
            .map(|(r, n)| {
                format!(
                    "{r}x{n}{}",
                    if mercs_sim::pilot::record(*r).mode != 0 {
                        "*"
                    } else {
                        ""
                    }
                )
            })
            .collect();
        println!(
            "CENSUS {scene}: {} AI; records {}; mode pilots {}",
            runtime.ai.len(),
            records.join(" "),
            modes.len()
        );
    }
    println!("CENSUS scenes with a mode pilot: {with} of {}", all.len());
}

/// What one flight of one scene produced over its window.
#[derive(Debug, Default)]
struct Window {
    /// The tick of the first cycle any AI actor opened, the window's start.
    contact: Option<i32>,
    /// The ticks measured from it.
    ticks: i32,
    /// The mode pilots' cycles by weapon record name.
    cycles: BTreeMap<String, u32>,
    /// Every AI actor's cycles.
    all_cycles: u32,
    /// The player's armour and structure lost in the window.
    damage: f32,
    /// The mode pilots' hottest, against their tolerance, and their ticks
    /// shut down by heat.
    peak_heat: f32,
    peak_share: f32,
    shut_down: u32,
    /// Mode pilots that opened a cycle at all.
    firing_pilots: usize,
}

fn player_remaining(runtime: &MissionRuntime) -> f32 {
    runtime.pilots[0]
        .mech
        .sections
        .iter()
        .map(|s| s.front_armor + s.rear_armor + s.internal)
        .sum()
}

fn name_of(slot: &mercs_sim::weapons::WeaponSlot) -> String {
    slot.mount
        .catalog_index
        .and_then(mercs_sim::weapon_catalog::entry_at)
        .map_or("?".to_owned(), |e| e.name.to_owned())
}

/// Fly `runtime` with the player standing: wait for the first AI cycle, then
/// measure [`WINDOW`] ticks.
fn fly(runtime: &mut MissionRuntime) -> Window {
    let modes = mode_pilots(runtime);
    let mut out = Window::default();
    let firing = |runtime: &MissionRuntime| -> Vec<Vec<bool>> {
        runtime
            .ai
            .iter()
            .map(|a| {
                a.mech
                    .slots
                    .iter()
                    .map(|s| s.phase == SlotPhase::Firing)
                    .collect()
            })
            .collect()
    };
    let mut was = firing(runtime);
    let mut fired_pilot = vec![false; runtime.ai.len()];
    let mut opened_at = 0.0;
    let idle = MechInput::default();
    loop {
        let _ = runtime.step(&idle);
        let tick = runtime.tick;
        let now = firing(runtime);
        let mut opened_any = false;
        for (i, (now_a, was_a)) in now.iter().zip(&was).enumerate() {
            for (k, (n, w)) in now_a.iter().zip(was_a).enumerate() {
                if *n && !*w {
                    opened_any = true;
                    if out.contact.is_some() {
                        out.all_cycles += 1;
                        if modes.contains(&i) {
                            fired_pilot[i] = true;
                            *out.cycles
                                .entry(name_of(&runtime.ai[i].mech.slots[k]))
                                .or_default() += 1;
                        }
                    }
                }
            }
        }
        was = now;
        if out.contact.is_none() {
            if opened_any {
                out.contact = Some(tick);
                opened_at = player_remaining(runtime);
                // The cycles of the contact tick itself.
                for (i, actor) in runtime.ai.iter().enumerate() {
                    for slot in &actor.mech.slots {
                        if slot.phase == SlotPhase::Firing {
                            out.all_cycles += 1;
                            if modes.contains(&i) {
                                fired_pilot[i] = true;
                                *out.cycles.entry(name_of(slot)).or_default() += 1;
                            }
                        }
                    }
                }
            } else if tick >= CONTACT_BY {
                break;
            }
            continue;
        }
        out.ticks += 1;
        for &i in &modes {
            let actor = &runtime.ai[i];
            let tolerance = mercs_sim::pilot::record(actor.config.pilot_index).heat_tolerance();
            out.peak_heat = out.peak_heat.max(actor.mech.heat.current);
            if tolerance > 0.0 {
                out.peak_share = out.peak_share.max(actor.mech.heat.current / tolerance);
            }
            if actor.mech.heat.shut_down && !actor.mech.destroyed {
                out.shut_down += 1;
            }
        }
        if out.ticks >= WINDOW || runtime.pilots[0].mech.destroyed {
            break;
        }
    }
    if out.contact.is_some() {
        out.damage = opened_at - player_remaining(runtime);
    }
    out.firing_pilots = fired_pilot.iter().filter(|f| **f).count();
    out
}

impl Window {
    fn print(&self, scene: &str, label: &str) {
        let minutes = (self.ticks as f32 / SECOND / 60.0).max(1.0 / 60.0);
        let by: Vec<String> = self
            .cycles
            .iter()
            .map(|(name, n)| format!("{name} {:.1}", *n as f32 / minutes))
            .collect();
        println!(
            "WINDOW {scene} {label}: contact {} s, {:.2} min; mode pilots firing {}; their cycles a minute [{}] = {:.1}; all AI cycles a minute {:.1}; player damage {:.0} ({:.1} a minute); mode pilots' peak heat {:.1} ({:.0}% of tolerance), shut down {:.1} s",
            self.contact
                .map_or("none".to_owned(), |t| format!("{:.1}", t as f32 / SECOND)),
            minutes,
            self.firing_pilots,
            by.join(", "),
            self.cycles.values().sum::<u32>() as f32 / minutes,
            self.all_cycles as f32 / minutes,
            self.damage,
            self.damage / minutes,
            self.peak_heat,
            self.peak_share * 100.0,
            self.shut_down as f32 / SECOND
        );
    }
}

/// **Each scene with a mode pilot, before and after**: printed, a measure
/// and not a gate. The two flights re-phase the shared random stream at the
/// first sweep, so each figure is one sample of a fight.
#[test]
#[ignore = "archive measure"]
fn who_the_group_trigger_reaches() {
    let bytes = archive();
    let only: Option<Vec<String>> = std::env::var("MERCS_GROUP_FIRE_SCENES")
        .ok()
        .map(|s| s.split(',').map(str::to_owned).collect());
    for scene in scenes(&bytes) {
        if only.as_ref().is_some_and(|o| !o.contains(&scene)) {
            continue;
        }
        let probe = mission(&bytes, &scene, Ruleset::ENHANCED);
        if mode_pilots(&probe).is_empty() {
            continue;
        }
        drop(probe);
        for (label, ruleset) in [("group", Ruleset::ENHANCED), ("cursor", cursor_trigger())] {
            let mut runtime = mission(&bytes, &scene, ruleset);
            let out = fly(&mut runtime);
            out.print(&scene, label);
        }
    }
}
