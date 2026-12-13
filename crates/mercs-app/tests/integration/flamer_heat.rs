#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **What one flamer shot heats its target by, measured per shot** (wave 5's
//! D9; the owner's note of 2026-10-22: "the flamer appears to proc against a
//! target many many more times than it should ... taking the player's heat
//! up to 180+ nearly instantly").
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration flamer_heat:: -- --ignored --nocapture
//! ```
//!
//! A flamer's record (`FLAMER`, `cFLAMER`) fires a cycle of ten projectiles
//! four ticks apart, each carrying `+0x48`'s 3 heat and no damage, and every
//! one that dies spawns effect 10, the persistent fire, which rides on the
//! Mech it struck for 905 ticks and authors 1/64 heat a tick. Both original
//! builds add a projectile's payload to the struck Mech's heat input
//! (`+0xDC4`; 16-bit `0x100114BA`, 8-bit `0x1000BF76`) and the splash
//! sweep's heat to `+0xDC8` (16-bit `0x10012CFF`, 8-bit `0x1000D1F8`), a
//! field nothing else reads. These tests measure what this project does
//! with both, per projectile and per trigger pull, for the player's flamer
//! and for an AI Flashman's, under each splash-heat rule
//! (`mercs_sim::splash_heat`).

use mercs_sim::effects::Effect;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::weapons::WeaponMount;

use crate::common::{archive, stand_ins};
use crate::helicopters::{flight, scenes};
use crate::splash_sphere::{effect_models, give_radii};

/// The persistent fire's effect index, the flamer's and both infernos'
/// impact.
const FIRE: usize = 10;

/// Whether a mount's class is one of the three whose impact is the fire.
fn burns(mount: &WeaponMount) -> bool {
    mount.class.impact_effect == FIRE as i32
}

fn name_of(mount: &WeaponMount) -> &'static str {
    mount
        .catalog_index
        .and_then(mercs_sim::weapon_catalog::entry_at)
        .map_or("?", |entry| entry.name)
}

/// **Who carries a flamer or an inferno**, over the 108 mission scenes: every
/// actor whose loadout has a mount whose impact is the fire, with its
/// chassis and those mounts. The scenes with a Flashman are where the
/// owner met it.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn who_carries_a_flamer_over_the_corpus() {
    let bytes = archive();
    let mut scenes_with = 0;
    let mut actors = 0;
    for scene in scenes(&bytes) {
        let Some(flight) = flight(&bytes, &scene, stand_ins()) else {
            continue;
        };
        let mut lines = Vec::new();
        let player: Vec<&str> = flight.runtime.pilots[0]
            .mech
            .spec
            .weapons
            .iter()
            .filter(|m| burns(m))
            .map(name_of)
            .collect();
        if !player.is_empty() {
            lines.push(format!("  player ({}): {player:?}", flight.player_chassis));
        }
        for (slot, actor) in flight.runtime.ai.iter().enumerate() {
            let fire: Vec<&str> = actor
                .mech
                .spec
                .weapons
                .iter()
                .filter(|m| burns(m))
                .map(name_of)
                .collect();
            if fire.is_empty() {
                continue;
            }
            actors += 1;
            let chassis = flight
                .chassis
                .get(actor.actor_index)
                .cloned()
                .unwrap_or_default();
            lines.push(format!(
                "  AI {slot} ({chassis}, group {}): {fire:?} of {} mounts",
                actor.group,
                actor.mech.spec.weapons.len()
            ));
        }
        if !lines.is_empty() {
            scenes_with += 1;
            println!("{scene}");
            for line in lines {
                println!("{line}");
            }
        }
    }
    println!("{scenes_with} scenes, {actors} AI actors carry a flamer or an inferno");
}

/// The first scene whose AI carries a Flashman (or `MERCS_FLAMER_SCENE`),
/// with the AI slot of its first flamer carrier.
fn flashman_scene(bytes: &[u8]) -> (String, usize) {
    let wanted = std::env::var("MERCS_FLAMER_SCENE").ok();
    for scene in scenes(bytes) {
        if wanted.as_ref().is_some_and(|w| *w != scene) {
            continue;
        }
        let Some(flight) = flight(bytes, &scene, stand_ins()) else {
            continue;
        };
        let carrier = flight.runtime.ai.iter().position(|actor| {
            let chassis = flight
                .chassis
                .get(actor.actor_index)
                .cloned()
                .unwrap_or_default()
                .to_ascii_lowercase();
            actor.mech.spec.weapons.iter().any(burns)
                && (wanted.is_some() || chassis.starts_with("fla"))
        });
        if let Some(slot) = carrier {
            return (scene, slot);
        }
    }
    panic!("no scene with a Flashman (set MERCS_FLAMER_SCENE)");
}

/// Stand a Mech at `(x, z)` on the ground, at rest, whole, facing `heading`.
fn stand(mech: &mut mercs_sim::mech::MechState, at: Vector3, heading: f32) {
    mech.sections = mech.undamaged;
    mech.position = at;
    mech.integrated_position = at;
    mech.heading_degrees = heading;
    mech.motion_x.velocity = 0.0;
    mech.motion_y.velocity = 0.0;
    mech.motion_z.velocity = 0.0;
    mech.heat.current = 0.0;
    mech.heat.input = 0.0;
}

/// Step the scene, idle, until the player's Mech and AI `slot`'s have both
/// powered up (the start-up is 1,086 ticks and a jitter), at most 4,000.
fn settle(runtime: &mut MissionRuntime, slot: usize) {
    for _ in 0..4_000 {
        if runtime.pilots[0].mech.power.running() && runtime.ai[slot].mech.power.running() {
            return;
        }
        runtime.step(&MechInput::default());
    }
    panic!("the pair never powered up");
}

/// Every AI but `keep` sent 5 km away, so the measured pair are alone.
fn clear_the_field(runtime: &mut MissionRuntime, keep: Option<usize>) {
    let at = runtime.pilots[0].mech.position;
    for slot in 0..runtime.ai.len() {
        if Some(slot) == keep {
            continue;
        }
        let angle = slot as f32 * 0.7;
        let x = at.x + 500_000.0 * angle.sin();
        let z = at.z + 500_000.0 * angle.cos();
        let y = runtime.support.height_below(x, z, 1.0e6);
        stand(&mut runtime.ai[slot].mech, Vector3 { x, y, z }, 0.0);
    }
}

/// The world handle of the player's Mech or AI `slot`'s.
fn handle_of(runtime: &MissionRuntime, slot: Option<usize>) -> Option<u32> {
    match slot {
        None => Some(runtime.player_shot_source()),
        Some(slot) => runtime
            .actor_handles
            .get(runtime.ai[slot].actor_index)
            .copied()
            .flatten()
            .map(|h| u32::from(h.0)),
    }
}

/// Fires riding on `handle`.
fn fires_on(runtime: &MissionRuntime, handle: Option<u32>) -> usize {
    runtime
        .effects
        .live()
        .filter(|e: &&Effect| e.index == FIRE && e.anchor.is_some() && e.anchor == handle)
        .count()
}

/// What one trial measured on its target.
#[derive(Debug, Default)]
struct Ledger {
    /// Projectiles the measured flamer emitted.
    emitted: u32,
    /// Cycles (trigger pulls taken) the flamer opened, and the ticks they
    /// opened on.
    cycles: Vec<u32>,
    /// Impacts on the target that carried a payload, and their heat.
    impacts: u32,
    impact_heat: f32,
    /// Splash heat the target took (the fires' sweep), and on how many
    /// ticks.
    splash_heat: f32,
    splash_ticks: u32,
    /// The most fires riding on the target at once.
    most_fires: usize,
    /// The first and last ticks the target took any heat.
    first: Option<u32>,
    last: Option<u32>,
    /// The target's heat at the end, and at its highest.
    heat_end: f32,
    heat_peak: f32,
    /// Ticks to the target's heat first passing 100.
    over_100: Option<u32>,
}

impl Ledger {
    fn print(&self, label: &str) {
        let span = match (self.first, self.last) {
            (Some(a), Some(b)) => b - a + 1,
            _ => 0,
        };
        println!(
            "{label}: cycles {} (opened at {:?}), projectiles emitted {}, payload impacts {} ({:.2} heat, {:.2} each), fire splash {:.2} heat over {} ticks (most fires at once {}), total {:.2}, heat taken over {} ticks (ticks {:?}..{:?}), target heat peak {:.2} end {:.2}, over 100 at {:?}",
            self.cycles.len(),
            &self.cycles[..self.cycles.len().min(12)],
            self.emitted,
            self.impacts,
            self.impact_heat,
            if self.impacts > 0 {
                self.impact_heat / self.impacts as f32
            } else {
                0.0
            },
            self.splash_heat,
            self.splash_ticks,
            self.most_fires,
            self.impact_heat + self.splash_heat,
            span,
            self.first,
            self.last,
            self.heat_peak,
            self.heat_end,
            self.over_100,
        );
    }
}

/// The flamer slot's emission this step: projectiles that left it, and
/// whether a cycle opened.
fn emission(
    before: &mercs_sim::weapons::WeaponSlot,
    after: &mercs_sim::weapons::WeaponSlot,
) -> (u32, bool) {
    use mercs_sim::weapons::SlotPhase;
    let per_cycle = after.class().projectiles_per_cycle;
    let opened = after.projectiles_remaining > before.projectiles_remaining
        || (before.phase != SlotPhase::Firing && after.phase == SlotPhase::Firing);
    let from = if opened {
        per_cycle
    } else {
        before.projectiles_remaining
    };
    let left = after.projectiles_remaining.max(0);
    (u32::try_from((from - left).max(0)).unwrap_or(0), opened)
}

/// Which rule the trial flies (`mercs_sim::splash_heat`).
fn rule_from_env() -> Vec<mercs_sim::splash_heat::SplashHeat> {
    use mercs_sim::splash_heat::SplashHeat;
    match std::env::var("MERCS_FLAMER_RULE").as_deref() {
        Ok("delivered") => vec![SplashHeat::Delivered],
        Ok("unread") => vec![SplashHeat::Unread],
        _ => vec![SplashHeat::Delivered, SplashHeat::Unread],
    }
}

/// **One trigger pull of the player's flamer** at a weaponless AI Mech 30 m
/// ahead, idle, alone on the map: the player's first mount made a
/// `FLAMER`, the trigger held for one step (a flamer's cycle runs to its
/// end once opened), then everything is watched until the last fire has
/// burnt out. And the same with a single projectile: the cycle cut to
/// one.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn one_flamer_shot_end_to_end() {
    let bytes = archive();
    let (scene, target) = flashman_scene(&bytes);
    let flamer = mercs_sim::weapon_catalog::index_of("FLAMER").expect("FLAMER");
    let class = mercs_sim::weapon_catalog::class(flamer).expect("its class");
    println!("scene {scene}, the target AI {target}");
    for rule in rule_from_env() {
        for per_cycle in [class.projectiles_per_cycle, 1] {
            let shipped = mercs_sim::mission_runtime::StandIns {
                difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
                ..stand_ins()
            };
            let mut flight = flight(&bytes, &scene, shipped).expect("the scene assembles");
            let runtime = &mut flight.runtime;
            give_radii(&effect_models(&bytes, &scene), &mut runtime.effects);
            runtime.splash_heat = rule;
            // Settle the scene, then stand the pair 30 m apart.
            settle(runtime, target);
            let at = runtime.pilots[0].mech.position;
            stand(&mut runtime.pilots[0].mech, at, 0.0);
            let (x, z) = (at.x, at.z + 3_000.0);
            let y = runtime.support.height_below(x, z, at.y + 1.0e5);
            stand(&mut runtime.ai[target].mech, Vector3 { x, y, z }, 180.0);
            clear_the_field(runtime, Some(target));
            // The target fires nothing, so its heat input is what it took.
            for slot in &mut runtime.ai[target].mech.slots {
                slot.destroyed = true;
            }
            // The player's first mount, a flamer.
            let mut mounted = class;
            mounted.projectiles_per_cycle = per_cycle;
            runtime.pilots[0].mech.slots[0].mount = WeaponMount {
                catalog_index: Some(flamer),
                ..WeaponMount::ungrouped(mounted)
            };
            runtime.pilots[0].mech.spec.weapons[0] = runtime.pilots[0].mech.slots[0].mount;
            let handle = handle_of(runtime, Some(target));
            let mut ledger = Ledger::default();
            for tick in 0..1_200u32 {
                let input = MechInput {
                    selected_weapon: Some(0),
                    fire: tick == 0,
                    ..MechInput::default()
                };
                let before = runtime.pilots[0].mech.slots[0];
                let report = runtime.step(&input);
                let (emitted, opened) = emission(&before, &runtime.pilots[0].mech.slots[0]);
                ledger.emitted += emitted;
                if opened {
                    ledger.cycles.push(tick);
                }
                let fires = fires_on(runtime, handle);
                ledger.most_fires = ledger.most_fires.max(fires);
                // The target's input after the step is what this step
                // delivered: its heat update ran first and zeroed it.
                let input_heat = runtime.ai[target].mech.heat.input;
                let impact = report.heating_impacts as f32 * class.target_heat_payload;
                ledger.impacts += report.heating_impacts as u32;
                ledger.impact_heat += impact;
                let splash = input_heat - impact;
                if splash > 1.0e-6 {
                    ledger.splash_heat += splash;
                    ledger.splash_ticks += 1;
                }
                if input_heat > 1.0e-6 {
                    ledger.first.get_or_insert(tick);
                    ledger.last = Some(tick);
                }
                let heat = runtime.ai[target].mech.heat.current;
                ledger.heat_peak = ledger.heat_peak.max(heat);
                if heat > 100.0 && ledger.over_100.is_none() {
                    ledger.over_100 = Some(tick);
                }
            }
            ledger.heat_end = runtime.ai[target].mech.heat.current;
            println!(
                "  the pool: {} slots bound to effect 10, {} spawns refused in the run",
                runtime.effects.bound_slots(FIRE),
                runtime.effects.refused()
            );
            ledger.print(&format!(
                "{rule:?}, the player's flamer, one trigger pull, {per_cycle} a cycle"
            ));
        }
    }
}

/// **An AI Flashman firing at the stood player**: the scene's first
/// Flashman (or `MERCS_FLAMER_SCENE`'s; spa3scn1's attacks) 30 m from the
/// player, every other AI 5 km off, the player idle,
/// `MERCS_FLAMER_TICKS` (1,810, ten seconds). Each tick the player is stood
/// 30 m from wherever the Flashman has gone, whole, and the Flashman is kept
/// cool so its heat never refuses a weapon (`MERCS_FLAMER_FREE` leaves both
/// alone). Every blow the player took is split by what it carried: 3 is a
/// flamer projectile's payload, 1/64 a fire's tick. Every mount's cycles
/// are counted, the flamer's with the ticks they opened on (its rate of
/// fire).
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn an_ai_flashman_at_a_stood_player() {
    let bytes = archive();
    let (scene, flashman) = flashman_scene(&bytes);
    let ticks: u32 = std::env::var("MERCS_FLAMER_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_810);
    for rule in rule_from_env() {
        let shipped = mercs_sim::mission_runtime::StandIns {
            difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
            ..stand_ins()
        };
        let mut flight = flight(&bytes, &scene, shipped).expect("the scene assembles");
        let chassis = flight
            .chassis
            .get(flight.runtime.ai[flashman].actor_index)
            .cloned()
            .unwrap_or_default();
        let runtime = &mut flight.runtime;
        give_radii(&effect_models(&bytes, &scene), &mut runtime.effects);
        runtime.splash_heat = rule;
        settle(runtime, flashman);
        let at = runtime.pilots[0].mech.position;
        stand(&mut runtime.pilots[0].mech, at, 0.0);
        let (x, z) = (at.x, at.z + 3_000.0);
        let y = runtime.support.height_below(x, z, at.y + 1.0e5);
        stand(&mut runtime.ai[flashman].mech, Vector3 { x, y, z }, 180.0);
        let post = Vector3 { x, y, z };
        let pinned = std::env::var("MERCS_FLAMER_FREE").is_err();
        clear_the_field(runtime, Some(flashman));
        let mounts: Vec<&str> = runtime.ai[flashman]
            .mech
            .spec
            .weapons
            .iter()
            .map(name_of)
            .collect();
        let flamers: Vec<usize> = (0..runtime.ai[flashman].mech.slots.len())
            .filter(|s| burns(&runtime.ai[flashman].mech.slots[*s].mount))
            .collect();
        println!(
            "{rule:?}: {scene}, AI {flashman} ({chassis}) mounts {mounts:?}, flamer slots {flamers:?}"
        );
        let handle = handle_of(runtime, None);
        let mut ledger = Ledger::default();
        let mut other_heat = 0.0f32;
        let mut ai_shots = 0u64;
        let (mut nearest, mut within) = (f32::MAX, 0u32);
        // The trigger held, by the slot selected, and the cycles each slot
        // opened: the Flashman's rate of fire, every mount.
        let mut selected = std::collections::BTreeMap::new();
        let mut opened_by_slot = std::collections::BTreeMap::new();
        let mut died = None;
        for tick in 0..ticks {
            // Unless `MERCS_FLAMER_FREE`: the player stood 30 m from wherever the
            // Flashman has gone, facing it, whole, and the Flashman kept cool
            // so its heat never refuses a weapon: its rate of fire is then its
            // selection's alone, at the flamer's range.
            if pinned {
                let q = runtime.ai[flashman].mech.position;
                let (x, z) = (q.x, q.z - 3_000.0);
                let y = runtime.support.height_below(x, z, q.y + 1.0e5);
                let heat = runtime.pilots[0].mech.heat;
                stand(&mut runtime.pilots[0].mech, Vector3 { x, y, z }, 0.0);
                runtime.pilots[0].mech.heat = heat;
                runtime.ai[flashman].mech.heat.current = 0.0;
            }
            let _ = post;
            let before: Vec<_> = runtime.ai[flashman].mech.slots.clone();
            ai_shots += runtime.step(&MechInput::default()).ai_fired;
            let (p, q) = (
                runtime.pilots[0].mech.position,
                runtime.ai[flashman].mech.position,
            );
            let apart = ((p.x - q.x).powi(2) + (p.z - q.z).powi(2)).sqrt();
            nearest = nearest.min(apart);
            within += u32::from(apart <= 9_000.0);
            if let Some(s) = runtime.ai[flashman].input.selected_weapon
                && runtime.ai[flashman].input.fire
            {
                *selected.entry(s).or_insert(0u32) += 1;
            }
            for (s, was) in before.iter().enumerate() {
                let (emitted, opened) = emission(was, &runtime.ai[flashman].mech.slots[s]);
                if opened {
                    *opened_by_slot.entry(s).or_insert(0u32) += 1;
                }
                if !flamers.contains(&s) {
                    continue;
                }
                ledger.emitted += emitted;
                if opened {
                    ledger.cycles.push(tick);
                }
            }
            let mut took = false;
            for hit in &runtime.pilots[0].hits {
                if hit.heat <= 0.0 {
                    continue;
                }
                took = true;
                if (hit.heat - 3.0).abs() < 1.0e-6 {
                    ledger.impacts += 1;
                    ledger.impact_heat += hit.heat;
                } else if (hit.heat - 1.0 / 64.0).abs() < 1.0e-7 {
                    ledger.splash_heat += hit.heat;
                } else {
                    other_heat += hit.heat;
                }
            }
            if runtime.pilots[0]
                .hits
                .iter()
                .any(|h| (h.heat - 1.0 / 64.0).abs() < 1.0e-7)
            {
                ledger.splash_ticks += 1;
            }
            if took {
                ledger.first.get_or_insert(tick);
                ledger.last = Some(tick);
            }
            ledger.most_fires = ledger.most_fires.max(fires_on(runtime, handle));
            let heat = runtime.pilots[0].mech.heat.current;
            ledger.heat_peak = ledger.heat_peak.max(heat);
            if heat > 100.0 && ledger.over_100.is_none() {
                ledger.over_100 = Some(tick);
            }
            if runtime.pilots[0].mech.destroyed && died.is_none() {
                died = Some(tick);
            }
        }
        ledger.heat_end = runtime.pilots[0].mech.heat.current;
        let gaps: Vec<u32> = ledger.cycles.windows(2).map(|w| w[1] - w[0]).collect();
        ledger.print(&format!("{rule:?}, AI {flashman}'s flamer at the player"));
        println!(
            "  cycle gaps {:?}, other heat {other_heat:.2}, the player died at {died:?}, the Flashman's state at the end {}, shots it emitted (every mount) {}",
            &gaps[..gaps.len().min(20)],
            runtime.ai[flashman].rules.state,
            ai_shots
        );
        println!(
            "  ticks the trigger was held, by slot selected {selected:?}; cycles opened by slot {opened_by_slot:?}; pilot mode {}; nearest {nearest:.0} units, ticks within the flamer's band {within}",
            mercs_sim::pilot::record(runtime.ai[flashman].config.pilot_index).mode
        );
        for s in &flamers {
            let slot = &runtime.ai[flashman].mech.slots[*s];
            println!(
                "  flamer slot {s}: phase {:?}, destroyed {}, remaining {}, heat per shot {}, the Flashman's heat {:.1} against its tolerance {}",
                slot.phase,
                slot.destroyed,
                slot.projectiles_remaining,
                slot.class().heat_per_shot,
                runtime.ai[flashman].mech.heat.current,
                mercs_sim::pilot::record(runtime.ai[flashman].config.pilot_index).heat_tolerance()
            );
        }
    }
}

/// One flight's heat from the fire, as the census counts it.
#[derive(Debug, Default, Clone, Copy)]
struct Burn {
    /// Fires (effect 10) the flight set, on a Mech and elsewhere.
    fires_on_mechs: u32,
    fires_loose: u32,
    /// Ticks a fire rode on the player, and on any AI Mech: under the old
    /// rule each is 1/64 heat on that Mech.
    player_fire_ticks: u64,
    ai_fire_ticks: u64,
    /// The player's heat by what carried it: a flamer's payload (3), a
    /// splash (1/64 a tick), anything else (a PPC's 3.5).
    player_payload: f32,
    player_splash: f32,
    player_other: f32,
    /// Impacts that carried a payload, every Mech (a scene-wide total).
    heating_impacts: u64,
    /// The player's highest heat, and the ticks it spent above 100.
    player_peak: f32,
    player_over_100: u32,
    /// AI Mechs whose heat ever passed 100, and the highest any reached.
    ai_over_100: u32,
    ai_peak: f32,
    /// Shutdowns entered, the player's and the AI's.
    player_shutdowns: u32,
    ai_shutdowns: u32,
}

impl Burn {
    fn add(&mut self, one: &Self) {
        self.fires_on_mechs += one.fires_on_mechs;
        self.fires_loose += one.fires_loose;
        self.player_fire_ticks += one.player_fire_ticks;
        self.ai_fire_ticks += one.ai_fire_ticks;
        self.player_payload += one.player_payload;
        self.player_splash += one.player_splash;
        self.player_other += one.player_other;
        self.heating_impacts += one.heating_impacts;
        self.player_peak = self.player_peak.max(one.player_peak);
        self.player_over_100 += one.player_over_100;
        self.ai_over_100 += one.ai_over_100;
        self.ai_peak = self.ai_peak.max(one.ai_peak);
        self.player_shutdowns += one.player_shutdowns;
        self.ai_shutdowns += one.ai_shutdowns;
    }

    fn print(&self, label: &str) {
        println!(
            "{label}: fires {} on Mechs, {} loose; riding the player {} ticks ({:.1} heat at 1/64), AI {} ticks ({:.1}); the player's heat: payload {:.1}, splash {:.1}, other {:.1}, peak {:.1}, {} ticks over 100, {} shutdowns; AI past 100 {}, AI peak {:.1}, AI shutdowns {}; payload impacts (all) {}",
            self.fires_on_mechs,
            self.fires_loose,
            self.player_fire_ticks,
            self.player_fire_ticks as f32 / 64.0,
            self.ai_fire_ticks,
            self.ai_fire_ticks as f32 / 64.0,
            self.player_payload,
            self.player_splash,
            self.player_other,
            self.player_peak,
            self.player_over_100,
            self.player_shutdowns,
            self.ai_over_100,
            self.ai_peak,
            self.ai_shutdowns,
            self.heating_impacts,
        );
    }
}

fn burn(runtime: &mut MissionRuntime, ticks: u32, input: &MechInput) -> Burn {
    let mut out = Burn::default();
    let mut seen = std::collections::BTreeSet::new();
    let mut over: Vec<bool> = vec![false; runtime.ai.len()];
    let mut was_down: Vec<bool> = vec![false; runtime.ai.len()];
    let mut player_down = false;
    for _ in 0..ticks {
        let report = runtime.step(input);
        out.heating_impacts += report.heating_impacts;
        let player = handle_of(runtime, None);
        let ais: Vec<Option<u32>> = (0..runtime.ai.len())
            .map(|slot| handle_of(runtime, Some(slot)))
            .collect();
        for effect in runtime.effects.live().filter(|e| e.index == FIRE) {
            if seen.insert(effect.generation) {
                if effect.anchor.is_some() {
                    out.fires_on_mechs += 1;
                } else {
                    out.fires_loose += 1;
                }
            }
            if effect.anchor.is_some() && effect.anchor == player {
                out.player_fire_ticks += 1;
            } else if effect.anchor.is_some() && ais.contains(&effect.anchor) {
                out.ai_fire_ticks += 1;
            }
        }
        for hit in &runtime.pilots[0].hits {
            if (hit.heat - 3.0).abs() < 1.0e-6 {
                out.player_payload += hit.heat;
            } else if hit.heat > 0.0 && hit.heat < 0.1 {
                out.player_splash += hit.heat;
            } else {
                out.player_other += hit.heat;
            }
        }
        let heat = runtime.pilots[0].mech.heat.current;
        out.player_peak = out.player_peak.max(heat);
        if heat > 100.0 {
            out.player_over_100 += 1;
        }
        if runtime.pilots[0].mech.heat.shut_down && !player_down {
            out.player_shutdowns += 1;
        }
        player_down = runtime.pilots[0].mech.heat.shut_down;
        for (slot, actor) in runtime.ai.iter().enumerate() {
            let heat = actor.mech.heat.current;
            out.ai_peak = out.ai_peak.max(heat);
            if heat > 100.0 && !over[slot] {
                over[slot] = true;
                out.ai_over_100 += 1;
            }
            if actor.mech.heat.shut_down && !was_down[slot] {
                out.ai_shutdowns += 1;
            }
            was_down[slot] = actor.mech.heat.shut_down;
        }
    }
    out
}

/// **The census of the heat the fire gives, over the corpus, before and
/// after**: every mission scene, `MERCS_FLAMER_CENSUS_TICKS` (20,000) ticks,
/// the player walking at 0.6 throttle and firing his first weapon (the
/// pilot `mission_fight` and D8's census fly), MEDIUM, the effect radii
/// bound, once under each splash-heat rule. The two flights part at the
/// first fire that heats a Mech, so each is its own fight: the census
/// reports, per scene where a fire was set, how many fires each set and how
/// many ticks they rode on a Mech (the heat the old rule gave, at 1/64 a
/// tick), the player's heat by what carried it, and the Mechs pushed past
/// 100 and into shutdown.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_fire_s_heat_over_the_corpus() {
    use mercs_sim::splash_heat::SplashHeat;
    let bytes = archive();
    let ticks: u32 = std::env::var("MERCS_FLAMER_CENSUS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000);
    let only = std::env::var("MERCS_FLAMER_SCENE").ok();
    let input = MechInput {
        // `MERCS_FLAMER_CENSUS_THROTTLE` walks the player faster (1.0).
        throttle: std::env::var("MERCS_FLAMER_CENSUS_THROTTLE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.6),
        selected_weapon: Some(0),
        fire: true,
        ..MechInput::default()
    };
    let shipped = mercs_sim::mission_runtime::StandIns {
        difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
        ..stand_ins()
    };
    let mut totals = [Burn::default(), Burn::default()];
    let mut scenes_with = 0;
    for scene in scenes(&bytes) {
        if only.as_ref().is_some_and(|only| *only != scene) {
            continue;
        }
        let mut pair = Vec::new();
        for rule in [SplashHeat::Delivered, SplashHeat::Unread] {
            let Some(mut flight) = flight(&bytes, &scene, shipped) else {
                continue;
            };
            give_radii(&effect_models(&bytes, &scene), &mut flight.runtime.effects);
            flight.runtime.splash_heat = rule;
            pair.push(burn(&mut flight.runtime, ticks, &input));
        }
        let [before, after] = pair[..] else {
            continue;
        };
        if before.fires_on_mechs + before.fires_loose + after.fires_on_mechs + after.fires_loose
            == 0
        {
            continue;
        }
        scenes_with += 1;
        totals[0].add(&before);
        totals[1].add(&after);
        before.print(&format!("{scene} before"));
        after.print(&format!("{scene} after"));
    }
    println!("{scenes_with} scenes set a fire in {ticks} ticks");
    totals[0].print("total before");
    totals[1].print("total after");
    assert_eq!(totals[1].player_splash, 0.0, "the fire heats nobody after");
}

// ------------------------------------------------------------ D10's cap

/// **The rules a D10 trial flies** (`mercs_sim::flamer_heat_cap`): the rule
/// before (both builds', uncapped) and the owner's 90, which is both
/// presets' (`Rules::CLASSIC` and `Rules::ENHANCED` hold the same cap, and
/// nothing on the flamer's path reads a rule the two presets set
/// differently: both columns' durability is 1.0 and the difficulty MEDIUM).
/// `MERCS_FLAMER_CAP_RULE=before|cap` flies one.
fn caps_from_env() -> Vec<(&'static str, mercs_sim::flamer_heat_cap::FlamerHeatCap)> {
    use mercs_sim::flamer_heat_cap::FlamerHeatCap;
    let both = [
        ("before (uncapped)", FlamerHeatCap::Uncapped),
        ("both presets (90)", FlamerHeatCap::default()),
    ];
    match std::env::var("MERCS_FLAMER_CAP_RULE").as_deref() {
        Ok("before") => vec![both[0]],
        Ok("cap") => vec![both[1]],
        _ => both.to_vec(),
    }
}

/// The heats the owner's table starts a struck Mech at.
const STARTS: [f32; 5] = [0.0, 60.0, 85.0, 90.0, 120.0];

/// **Hold a Mech at `start` until the flamer's first hit**: its heat set
/// before each step to `start` and the one tick of cooling its own update
/// takes in the step, so a hit lands on it at `start` exactly (the impacts
/// come after every Mech's own update). Returns `start`, the heat the hit
/// meets.
fn pin(mech: &mut mercs_sim::mech::MechState, start: f32) -> f32 {
    let multiplier = if mech.heat.shut_down || mech.powered_down {
        2.0
    } else {
        1.0
    };
    mech.heat.current = start + multiplier * mech.heat.dissipation_per_tick;
    start
}

/// One D10 trial on its target: the flamer's tally on the target's side, and
/// the target's heat.
#[derive(Debug, Default, Clone, Copy)]
struct Capped {
    /// Flamer cycles opened, and the flamer's hits on the target's side.
    cycles: u32,
    hits: mercs_sim::flamer_heat_cap::FlamerHits,
    /// The target's heat when the first flamer hit landed, its highest from
    /// then on, and at the end.
    at_first_hit: Option<f32>,
    peak_after_first_hit: f32,
    end: f32,
}

impl Capped {
    fn print(&self, label: &str) {
        let h = self.hits;
        println!(
            "{label}: cycles {}, flamer hits {} carrying {:.2} heat, admitted {:.2}; hits the cap cut {} (refused whole {}); the target's heat at the first hit {}, its peak from then {:.2}, at the end {:.2}",
            self.cycles,
            h.hits,
            h.carried,
            h.admitted,
            h.bound,
            h.refused,
            self.at_first_hit
                .map_or_else(|| "-".to_string(), |v| format!("{v:.2}")),
            self.peak_after_first_hit,
            self.end,
        );
    }

    /// Watch one step: `hits` the side's tally after it, `heat` the
    /// target's heat after it (`before` before it).
    fn watch(&mut self, hits: mercs_sim::flamer_heat_cap::FlamerHits, before: f32, heat: f32) {
        if hits.hits > self.hits.hits && self.at_first_hit.is_none() {
            self.at_first_hit = Some(before);
        }
        self.hits = hits;
        if self.at_first_hit.is_some() {
            self.peak_after_first_hit = self.peak_after_first_hit.max(heat);
        }
        self.end = heat;
    }
}

/// **D10's per-pull table, the player's flamer**: D9's trial (one trigger
/// pull of the player's `FLAMER` at a weaponless AI Mech 30 m ahead, alone
/// on the map) with the target's heat held at 0, 60, 85, 90 and 120 until
/// the first hit ([`pin`]), under one pull (watched 400 ticks) and under sustained fire (the
/// trigger held 1,810 ticks, ten seconds, and watched 200 more), under the
/// rule before and the owner's 90. Under the cap the flamer never takes the
/// target past 90; a target at or above it takes nothing.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_player_s_flamer_at_each_heat() {
    let bytes = archive();
    let (scene, target) = flashman_scene(&bytes);
    let flamer = mercs_sim::weapon_catalog::index_of("FLAMER").expect("FLAMER");
    let class = mercs_sim::weapon_catalog::class(flamer).expect("its class");
    println!("scene {scene}, the target AI {target}");
    for (rule_name, cap) in caps_from_env() {
        for (mode, held, watched) in [("one pull", 1u32, 400u32), ("sustained", 1_810, 2_010)] {
            for start in STARTS {
                let shipped = mercs_sim::mission_runtime::StandIns {
                    difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
                    ..stand_ins()
                };
                let mut flight = flight(&bytes, &scene, shipped).expect("the scene assembles");
                let runtime = &mut flight.runtime;
                give_radii(&effect_models(&bytes, &scene), &mut runtime.effects);
                runtime.flamer_heat.cap = cap;
                settle(runtime, target);
                let at = runtime.pilots[0].mech.position;
                stand(&mut runtime.pilots[0].mech, at, 0.0);
                let (x, z) = (at.x, at.z + 3_000.0);
                let y = runtime.support.height_below(x, z, at.y + 1.0e5);
                stand(&mut runtime.ai[target].mech, Vector3 { x, y, z }, 180.0);
                clear_the_field(runtime, Some(target));
                for slot in &mut runtime.ai[target].mech.slots {
                    slot.destroyed = true;
                }
                runtime.pilots[0].mech.slots[0].mount = WeaponMount {
                    catalog_index: Some(flamer),
                    ..WeaponMount::ungrouped(class)
                };
                runtime.pilots[0].mech.spec.weapons[0] = runtime.pilots[0].mech.slots[0].mount;
                runtime.ai[target].mech.heat.current = start;
                runtime.flamer_heat.tally = Default::default();
                let mut trial = Capped::default();
                for tick in 0..watched {
                    let input = MechInput {
                        selected_weapon: Some(0),
                        fire: tick < held,
                        ..MechInput::default()
                    };
                    let before_slot = runtime.pilots[0].mech.slots[0];
                    let before = if trial.hits.hits == 0 {
                        pin(&mut runtime.ai[target].mech, start)
                    } else {
                        runtime.ai[target].mech.heat.current
                    };
                    runtime.step(&input);
                    let (_, opened) = emission(&before_slot, &runtime.pilots[0].mech.slots[0]);
                    trial.cycles += u32::from(opened);
                    trial.watch(
                        runtime.flamer_heat.tally.ai,
                        before,
                        runtime.ai[target].mech.heat.current,
                    );
                }
                trial.print(&format!(
                    "{rule_name}, the player's flamer, {mode}, the target at {start}"
                ));
                if matches!(cap, mercs_sim::flamer_heat_cap::FlamerHeatCap::At(_))
                    && let Some(first) = trial.at_first_hit
                {
                    // The flamer alone heats it: past 90 only from where it
                    // stood, never by the flamer.
                    assert!(
                        trial.peak_after_first_hit <= first.max(90.0) + 1.0,
                        "the cap holds"
                    );
                }
            }
        }
    }
}

/// **D10b's per-pull table, the player's PPC, alone and with a flamer**:
/// the flamer trial's set-up (dou1scn1, a weaponless AI Mech 30 m ahead,
/// alone; the struck Mech held at 0, 60, 85, 90 and 120 until the first
/// capped hit, [`pin`]) with the player's first mount a `PPC` (one bolt a
/// pull, 3.5 for what it strikes), and then with his first a `PPC` and his
/// second a `FLAMER`, the trigger alternating between them every tick it
/// is held. One pull: the trigger for one step on each, watched 400
/// ticks; sustained: held 1,810 ticks, watched 2,010; under the rule
/// before and the owner's 90. Under the cap neither takes the target past
/// 90; at or above it, neither adds anything.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_player_s_ppc_at_each_heat() {
    let bytes = archive();
    let (scene, target) = flashman_scene(&bytes);
    let mount_of = |name: &str| {
        let index = mercs_sim::weapon_catalog::index_of(name).expect(name);
        let class = mercs_sim::weapon_catalog::class(index).expect("its class");
        WeaponMount {
            catalog_index: Some(index),
            ..WeaponMount::ungrouped(class)
        }
    };
    println!("scene {scene}, the target AI {target}");
    for (rule_name, cap) in caps_from_env() {
        for loadout in [&["PPC"][..], &["PPC", "FLAMER"][..]] {
            for (mode, held, watched) in [("one pull", 2u32, 400u32), ("sustained", 1_810, 2_010)] {
                for start in STARTS {
                    let shipped = mercs_sim::mission_runtime::StandIns {
                        difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
                        ..stand_ins()
                    };
                    let mut flight = flight(&bytes, &scene, shipped).expect("the scene assembles");
                    let runtime = &mut flight.runtime;
                    give_radii(&effect_models(&bytes, &scene), &mut runtime.effects);
                    runtime.flamer_heat.cap = cap;
                    settle(runtime, target);
                    let at = runtime.pilots[0].mech.position;
                    stand(&mut runtime.pilots[0].mech, at, 0.0);
                    let (x, z) = (at.x, at.z + 3_000.0);
                    let y = runtime.support.height_below(x, z, at.y + 1.0e5);
                    let post = Vector3 { x, y, z };
                    stand(&mut runtime.ai[target].mech, post, 180.0);
                    clear_the_field(runtime, Some(target));
                    for slot in &mut runtime.ai[target].mech.slots {
                        slot.destroyed = true;
                    }
                    for (slot, name) in loadout.iter().enumerate() {
                        runtime.pilots[0].mech.slots[slot].mount = mount_of(name);
                        runtime.pilots[0].mech.slots[slot].destroyed = false;
                        runtime.pilots[0].mech.spec.weapons[slot] =
                            runtime.pilots[0].mech.slots[slot].mount;
                    }
                    runtime.flamer_heat.tally = Default::default();
                    let mut trial = Capped::default();
                    let sum = |t: mercs_sim::flamer_heat_cap::FlamerHeatTally| {
                        let (a, b) = (t.ai, t.ppc_ai);
                        mercs_sim::flamer_heat_cap::FlamerHits {
                            hits: a.hits + b.hits,
                            carried: a.carried + b.carried,
                            admitted: a.admitted + b.admitted,
                            bound: a.bound + b.bound,
                            refused: a.refused + b.refused,
                        }
                    };
                    for tick in 0..watched {
                        let input = MechInput {
                            selected_weapon: Some(tick as usize % loadout.len()),
                            // A PPC does not repeat on a held trigger: it
                            // is pressed every other tick (alone), or the
                            // selection alternates (with a flamer).
                            fire: tick < held && (loadout.len() > 1 || tick % 2 == 0),
                            ..MechInput::default()
                        };
                        // The target stood where it was put every tick, its
                        // heat kept, so a later bolt does not miss a Mech
                        // the first one moved.
                        let heat = runtime.ai[target].mech.heat;
                        stand(&mut runtime.ai[target].mech, post, 180.0);
                        runtime.ai[target].mech.heat = heat;
                        let before = if trial.hits.hits == 0 {
                            pin(&mut runtime.ai[target].mech, start)
                        } else {
                            runtime.ai[target].mech.heat.current
                        };
                        let slots: Vec<_> = runtime.pilots[0].mech.slots[..loadout.len()].to_vec();
                        runtime.step(&input);
                        for (s, was) in slots.iter().enumerate() {
                            let (_, opened) = emission(was, &runtime.pilots[0].mech.slots[s]);
                            trial.cycles += u32::from(opened);
                        }
                        trial.watch(
                            sum(runtime.flamer_heat.tally),
                            before,
                            runtime.ai[target].mech.heat.current,
                        );
                    }
                    let t = runtime.flamer_heat.tally;
                    trial.print(&format!(
                        "{rule_name}, the player's {}, {mode}, the target at {start}",
                        loadout.join(" and ")
                    ));
                    println!(
                        "  of which PPC: {} hits, {:.2} carried, {:.2} admitted, {} cut, {} refused; flamer: {} hits, {:.2}, {:.2}, {} cut, {} refused",
                        t.ppc_ai.hits,
                        t.ppc_ai.carried,
                        t.ppc_ai.admitted,
                        t.ppc_ai.bound,
                        t.ppc_ai.refused,
                        t.ai.hits,
                        t.ai.carried,
                        t.ai.admitted,
                        t.ai.bound,
                        t.ai.refused,
                    );
                    if matches!(cap, mercs_sim::flamer_heat_cap::FlamerHeatCap::At(_))
                        && let Some(first) = trial.at_first_hit
                    {
                        assert!(
                            trial.peak_after_first_hit <= first.max(90.0) + 1.0,
                            "the cap holds"
                        );
                    }
                }
            }
        }
    }
}

/// **D10's per-pull table, an AI Flashman's flamer on the player**: D9's
/// trial (spa3scn1's attacking Flashman, or the scene's first, the player
/// stood 30 m from it each tick, the Flashman kept cool) with the player's
/// heat held at 0, 60, 85, 90 and 120 until the first flamer hit ([`pin`]),
/// under one pull (until 120 ticks after the first flamer hit: the first
/// cycle that strikes) and under sustained fire (3,620 ticks, twenty
/// seconds, its every flamer cycle), under the rule before and the owner's
/// 90.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn an_ai_flashman_s_flamer_at_each_heat() {
    let bytes = archive();
    let (scene, flashman) = flashman_scene(&bytes);
    println!("scene {scene}, the Flashman AI {flashman}");
    for (rule_name, cap) in caps_from_env() {
        for (mode, ticks) in [("one pull", None), ("sustained", Some(3_620u32))] {
            for start in STARTS {
                let shipped = mercs_sim::mission_runtime::StandIns {
                    difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
                    ..stand_ins()
                };
                let mut flight = flight(&bytes, &scene, shipped).expect("the scene assembles");
                let runtime = &mut flight.runtime;
                give_radii(&effect_models(&bytes, &scene), &mut runtime.effects);
                runtime.flamer_heat.cap = cap;
                settle(runtime, flashman);
                let at = runtime.pilots[0].mech.position;
                stand(&mut runtime.pilots[0].mech, at, 0.0);
                let (x, z) = (at.x, at.z + 3_000.0);
                let y = runtime.support.height_below(x, z, at.y + 1.0e5);
                stand(&mut runtime.ai[flashman].mech, Vector3 { x, y, z }, 180.0);
                clear_the_field(runtime, Some(flashman));
                let flamers: Vec<usize> = (0..runtime.ai[flashman].mech.slots.len())
                    .filter(|s| burns(&runtime.ai[flashman].mech.slots[*s].mount))
                    .collect();
                runtime.pilots[0].mech.heat.current = start;
                runtime.flamer_heat.tally = Default::default();
                let mut trial = Capped::default();
                let mut first_hit = None;
                let mut other_heat = 0.0f32;
                for tick in 0..3_620u32 {
                    if ticks.is_none() && first_hit.is_some_and(|t| tick > t + 120) {
                        break;
                    }
                    let q = runtime.ai[flashman].mech.position;
                    let (x, z) = (q.x, q.z - 3_000.0);
                    let y = runtime.support.height_below(x, z, q.y + 1.0e5);
                    let heat = runtime.pilots[0].mech.heat;
                    stand(&mut runtime.pilots[0].mech, Vector3 { x, y, z }, 0.0);
                    runtime.pilots[0].mech.heat = heat;
                    runtime.ai[flashman].mech.heat.current = 0.0;
                    let before_slots: Vec<_> = runtime.ai[flashman].mech.slots.clone();
                    let before = if trial.hits.hits == 0 {
                        pin(&mut runtime.pilots[0].mech, start)
                    } else {
                        runtime.pilots[0].mech.heat.current
                    };
                    runtime.step(&MechInput::default());
                    for s in &flamers {
                        let (_, opened) =
                            emission(&before_slots[*s], &runtime.ai[flashman].mech.slots[*s]);
                        trial.cycles += u32::from(opened);
                    }
                    for hit in &runtime.pilots[0].hits {
                        if hit.heat > 3.0 + 1.0e-6 {
                            other_heat += hit.heat;
                        }
                    }
                    trial.watch(
                        runtime.flamer_heat.tally.player,
                        before,
                        runtime.pilots[0].mech.heat.current,
                    );
                    if trial.hits.hits > 0 {
                        first_hit.get_or_insert(tick);
                    }
                }
                trial.print(&format!(
                    "{rule_name}, AI {flashman}'s flamer on the player, {mode}, the player at {start}"
                ));
                if other_heat > 0.0 {
                    println!("  other payload heat on the player {other_heat:.2}");
                }
                if matches!(cap, mercs_sim::flamer_heat_cap::FlamerHeatCap::At(_))
                    && other_heat == 0.0
                    && let Some(first) = trial.at_first_hit
                {
                    assert!(
                        trial.peak_after_first_hit <= first.max(90.0) + 1.0,
                        "the cap holds"
                    );
                }
            }
        }
    }
}

/// One flight's flamer heat, as the cap's census counts it.
#[derive(Debug, Default, Clone, Copy)]
struct Flamed {
    tally: mercs_sim::flamer_heat_cap::FlamerHeatTally,
    /// The player's highest heat and its ticks above 90 and 100.
    player_peak: f32,
    player_over_90: u32,
    player_over_100: u32,
    /// AI Mechs whose heat ever passed 90 and 100, and the highest any
    /// reached; shutdowns entered, the player's and the AI's.
    ai_over_90: u32,
    ai_over_100: u32,
    ai_peak: f32,
    player_shutdowns: u32,
    ai_shutdowns: u32,
}

impl Flamed {
    fn add(&mut self, one: &Self) {
        for (sum, side) in [
            (&mut self.tally.player, one.tally.player),
            (&mut self.tally.ai, one.tally.ai),
            (&mut self.tally.ppc_player, one.tally.ppc_player),
            (&mut self.tally.ppc_ai, one.tally.ppc_ai),
        ] {
            sum.hits += side.hits;
            sum.carried += side.carried;
            sum.admitted += side.admitted;
            sum.bound += side.bound;
            sum.refused += side.refused;
        }
        self.player_peak = self.player_peak.max(one.player_peak);
        self.player_over_90 += one.player_over_90;
        self.player_over_100 += one.player_over_100;
        self.ai_over_90 += one.ai_over_90;
        self.ai_over_100 += one.ai_over_100;
        self.ai_peak = self.ai_peak.max(one.ai_peak);
        self.player_shutdowns += one.player_shutdowns;
        self.ai_shutdowns += one.ai_shutdowns;
    }

    fn print(&self, label: &str) {
        let (p, a) = (self.tally.player, self.tally.ai);
        println!(
            "{label}: flamer hits on the player {} ({:.1} carried, {:.1} admitted, {} cut, {} refused), on AI {} ({:.1}, {:.1}, {} cut, {} refused); the player's peak {:.1}, ticks over 90 {}, over 100 {}, shutdowns {}; AI past 90 {}, past 100 {}, AI peak {:.1}, AI shutdowns {}",
            p.hits,
            p.carried,
            p.admitted,
            p.bound,
            p.refused,
            a.hits,
            a.carried,
            a.admitted,
            a.bound,
            a.refused,
            self.player_peak,
            self.player_over_90,
            self.player_over_100,
            self.player_shutdowns,
            self.ai_over_90,
            self.ai_over_100,
            self.ai_peak,
            self.ai_shutdowns,
        );
        let (p, a) = (self.tally.ppc_player, self.tally.ppc_ai);
        println!(
            "{label}: PPC hits on the player {} ({:.1} carried, {:.1} admitted, {} cut, {} refused), on AI {} ({:.1}, {:.1}, {} cut, {} refused)",
            p.hits,
            p.carried,
            p.admitted,
            p.bound,
            p.refused,
            a.hits,
            a.carried,
            a.admitted,
            a.bound,
            a.refused,
        );
    }
}

fn flame(runtime: &mut MissionRuntime, ticks: u32, input: &MechInput) -> Flamed {
    let mut out = Flamed::default();
    let mut over_90 = vec![false; runtime.ai.len()];
    let mut over_100 = vec![false; runtime.ai.len()];
    let mut was_down = vec![false; runtime.ai.len()];
    let mut player_down = false;
    for _ in 0..ticks {
        runtime.step(input);
        let heat = runtime.pilots[0].mech.heat.current;
        out.player_peak = out.player_peak.max(heat);
        out.player_over_90 += u32::from(heat > 90.0);
        out.player_over_100 += u32::from(heat > 100.0);
        if runtime.pilots[0].mech.heat.shut_down && !player_down {
            out.player_shutdowns += 1;
        }
        player_down = runtime.pilots[0].mech.heat.shut_down;
        for (slot, actor) in runtime.ai.iter().enumerate() {
            let heat = actor.mech.heat.current;
            out.ai_peak = out.ai_peak.max(heat);
            if heat > 90.0 && !over_90[slot] {
                over_90[slot] = true;
                out.ai_over_90 += 1;
            }
            if heat > 100.0 && !over_100[slot] {
                over_100[slot] = true;
                out.ai_over_100 += 1;
            }
            if actor.mech.heat.shut_down && !was_down[slot] {
                out.ai_shutdowns += 1;
            }
            was_down[slot] = actor.mech.heat.shut_down;
        }
    }
    out.tally = runtime.flamer_heat.tally;
    out
}

/// **The census of the heat flamers and PPCs add over the corpus, before
/// and after the cap, and how often it binds**: every mission scene whose
/// player or AI carries a flamer or a PPC (weapon types 8 and 6, D10b; the
/// rest are counted and skipped: nothing there can strike with one), `MERCS_FLAMER_CENSUS_TICKS` (60,000)
/// ticks, the player walking at `MERCS_FLAMER_CENSUS_THROTTLE` (1.0) and
/// firing his first weapon (`mission_fight`'s pilot), MEDIUM, the effect
/// radii bound, once under the rule before and once under the owner's 90.
/// The two flights part at the first hit the cap cuts, so each is its own
/// fight. The rule before's tally counts the hits the 90 would have cut.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_flamer_cap_over_the_corpus() {
    use mercs_sim::flamer_heat_cap::{Capped, FlamerHeatCap};
    let bytes = archive();
    let ticks: u32 = std::env::var("MERCS_FLAMER_CENSUS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60_000);
    let only = std::env::var("MERCS_FLAMER_SCENE").ok();
    let input = MechInput {
        throttle: std::env::var("MERCS_FLAMER_CENSUS_THROTTLE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0),
        selected_weapon: Some(0),
        fire: true,
        ..MechInput::default()
    };
    let shipped = mercs_sim::mission_runtime::StandIns {
        difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
        ..stand_ins()
    };
    let flamer = |mount: &WeaponMount| Capped::of(mount.class.weapon_type).is_some();
    let mut totals = [Flamed::default(), Flamed::default()];
    let (mut scenes_with, mut scenes_without) = (0, 0);
    for scene in scenes(&bytes) {
        if only.as_ref().is_some_and(|only| *only != scene) {
            continue;
        }
        let Some(probe) = flight(&bytes, &scene, shipped) else {
            continue;
        };
        let carries = probe.runtime.pilots[0].mech.spec.weapons.iter().any(flamer)
            || probe
                .runtime
                .ai
                .iter()
                .any(|actor| actor.mech.spec.weapons.iter().any(flamer));
        if !carries {
            scenes_without += 1;
            continue;
        }
        scenes_with += 1;
        let mut pair = Vec::new();
        for cap in [FlamerHeatCap::Uncapped, FlamerHeatCap::default()] {
            let Some(mut flight) = flight(&bytes, &scene, shipped) else {
                continue;
            };
            give_radii(&effect_models(&bytes, &scene), &mut flight.runtime.effects);
            flight.runtime.flamer_heat.cap = cap;
            pair.push(flame(&mut flight.runtime, ticks, &input));
        }
        let [before, after] = pair[..] else {
            continue;
        };
        totals[0].add(&before);
        totals[1].add(&after);
        before.print(&format!("{scene} before"));
        after.print(&format!("{scene} after"));
    }
    println!(
        "{scenes_with} scenes carry a flamer or a PPC, {scenes_without} carry neither; {ticks} ticks at throttle {}",
        input.throttle
    );
    totals[0].print("total before");
    totals[1].print("total after");
    let t = totals[1].tally;
    for side in [t.player, t.ai, t.ppc_player, t.ppc_ai] {
        assert!(side.admitted <= side.carried + 1.0e-3);
        if side.bound == 0 {
            assert!((side.carried - side.admitted).abs() < 1.0e-3, "uncut whole");
        }
    }
    let t = totals[0].tally;
    for side in [t.player, t.ai, t.ppc_player, t.ppc_ai] {
        assert!(
            (side.admitted - side.carried).abs() < 1.0e-3,
            "nothing cut before"
        );
    }
}

// ------------------------------------------------------------ D10c

/// One step of [`cap_damage_run`]: the struck Mech's sections after it,
/// the heat its hits added (its input after the step: the impacts land
/// after every Mech's own update, which spends and zeroes the input), and
/// the capped hits it took that step, the PPC's and the flamer's.
#[derive(Debug, Clone, PartialEq)]
struct CapStep {
    sections: [mercs_sim::damage::SectionDurability; 8],
    heat_added: f32,
    ppc_hits: u32,
    flamer_hits: u32,
}

/// **A PPC and a flamer fired at a Mech held at `held` heat** under `cap`:
/// D10b's trial (dou1scn1, a weaponless AI Mech 30 m ahead, alone, the
/// player's first mount a `PPC` and his second a `FLAMER`, the trigger
/// alternating between them every tick for 500 ticks, watched 700), with the
/// target's heat set before every step to `held` plus the one tick of cooling
/// its own update takes, so every hit meets it at `held`, and it is put back
/// in place each tick without being mended. Returns its sections before the
/// first step, and every step.
fn cap_damage_run(
    bytes: &[u8],
    scene: &str,
    target: usize,
    cap: mercs_sim::flamer_heat_cap::FlamerHeatCap,
    held: f32,
) -> ([mercs_sim::damage::SectionDurability; 8], Vec<CapStep>) {
    let mount_of = |name: &str| {
        let index = mercs_sim::weapon_catalog::index_of(name).expect(name);
        let class = mercs_sim::weapon_catalog::class(index).expect("its class");
        WeaponMount {
            catalog_index: Some(index),
            ..WeaponMount::ungrouped(class)
        }
    };
    let shipped = mercs_sim::mission_runtime::StandIns {
        difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
        ..stand_ins()
    };
    let mut flight = flight(bytes, scene, shipped).expect("the scene assembles");
    let runtime = &mut flight.runtime;
    give_radii(&effect_models(bytes, scene), &mut runtime.effects);
    runtime.flamer_heat.cap = cap;
    settle(runtime, target);
    let at = runtime.pilots[0].mech.position;
    stand(&mut runtime.pilots[0].mech, at, 0.0);
    let (x, z) = (at.x, at.z + 3_000.0);
    let y = runtime.support.height_below(x, z, at.y + 1.0e5);
    let post = Vector3 { x, y, z };
    stand(&mut runtime.ai[target].mech, post, 180.0);
    clear_the_field(runtime, Some(target));
    for slot in &mut runtime.ai[target].mech.slots {
        slot.destroyed = true;
    }
    for (slot, name) in ["PPC", "FLAMER"].iter().enumerate() {
        runtime.pilots[0].mech.slots[slot].mount = mount_of(name);
        runtime.pilots[0].mech.slots[slot].destroyed = false;
        runtime.pilots[0].mech.spec.weapons[slot] = runtime.pilots[0].mech.slots[slot].mount;
    }
    runtime.flamer_heat.tally = Default::default();
    let initial = runtime.ai[target].mech.sections;
    let mut steps = Vec::new();
    for tick in 0..700u32 {
        let input = MechInput {
            selected_weapon: Some(tick as usize % 2),
            fire: tick < 500,
            ..MechInput::default()
        };
        // Back in place, facing the player, at rest; its sections as they
        // are.
        let mech = &mut runtime.ai[target].mech;
        mech.position = post;
        mech.integrated_position = post;
        mech.heading_degrees = 180.0;
        mech.motion_x.velocity = 0.0;
        mech.motion_y.velocity = 0.0;
        mech.motion_z.velocity = 0.0;
        pin(mech, held);
        let before = runtime.flamer_heat.tally;
        runtime.step(&input);
        let after = runtime.flamer_heat.tally;
        steps.push(CapStep {
            sections: runtime.ai[target].mech.sections,
            heat_added: runtime.ai[target].mech.heat.input,
            ppc_hits: after.ppc_ai.hits - before.ppc_ai.hits,
            flamer_hits: after.ai.hits - before.ai.hits,
        });
    }
    (initial, steps)
}

/// **The cap cuts a hit's heat and nothing else** (D10c; the owner: does
/// the cap only cut the heat a flamer or PPC adds, damage applied as
/// normal?). A PPC and a flamer fired at a Mech held at 95, once under
/// the owner's 90 and once uncapped: after every step the struck Mech's
/// eight sections (front armour, rear armour, structure) are identical under
/// both rules, while the heat the hits added is none under the cap and 3.5
/// a bolt and 3 a flamer projectile uncapped (the must-differ control). Held
/// at 60, below the cap, both rules give the same heat and the same damage.
/// The PPC's bolts do damage (the sections move from where they stood before
/// the first shot), so the sections' equality is not two undamaged Mechs
/// compared.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_cap_cuts_a_hit_s_heat_and_not_its_damage() {
    use mercs_sim::flamer_heat_cap::FlamerHeatCap;
    let bytes = archive();
    let (scene, target) = flashman_scene(&bytes);
    for held in [95.0f32, 60.0] {
        let (whole, capped) =
            cap_damage_run(&bytes, &scene, target, FlamerHeatCap::default(), held);
        let (whole_u, uncapped) =
            cap_damage_run(&bytes, &scene, target, FlamerHeatCap::Uncapped, held);
        assert_eq!(whole, whole_u, "the same Mech before the first shot");
        let count = |run: &[CapStep]| {
            run.iter().fold((0u32, 0u32, 0.0f32), |(p, f, h), s| {
                (p + s.ppc_hits, f + s.flamer_hits, h + s.heat_added)
            })
        };
        let (ppc, flamer, heat_capped) = count(&capped);
        let (ppc_u, flamer_u, heat_uncapped) = count(&uncapped);
        let last = &capped.last().expect("steps").sections;
        let damaged: Vec<usize> = (0..8).filter(|s| last[*s] != whole[*s]).collect();
        println!(
            "{scene}, held at {held}: PPC hits {ppc} / {ppc_u}, flamer hits {flamer} / {flamer_u} (capped / uncapped); heat added {heat_capped:.2} / {heat_uncapped:.2}; sections damaged {damaged:?}"
        );
        for s in &damaged {
            println!("  section {s}: whole {:?}, after {:?}", whole[*s], last[*s]);
        }
        assert!(
            ppc >= 2 && flamer >= 10,
            "both weapons strike: {ppc}, {flamer}"
        );
        assert_eq!((ppc, flamer), (ppc_u, flamer_u), "the same hits");
        assert!(!damaged.is_empty(), "the PPC's bolts do damage");
        for (tick, (a, b)) in capped.iter().zip(&uncapped).enumerate() {
            assert_eq!(
                a.sections, b.sections,
                "held at {held}, tick {tick}: the same sections, the same values"
            );
            assert_eq!((a.ppc_hits, a.flamer_hits), (b.ppc_hits, b.flamer_hits));
            if held >= 90.0 {
                assert_eq!(a.heat_added, 0.0, "tick {tick}: none added at {held}");
                let expected = 3.5 * b.ppc_hits as f32 + 3.0 * b.flamer_hits as f32;
                assert!(
                    (b.heat_added - expected).abs() < 1.0e-4,
                    "tick {tick}: uncapped, every hit's heat ({} against {expected})",
                    b.heat_added
                );
            } else {
                assert_eq!(
                    a.heat_added, b.heat_added,
                    "tick {tick}: the same heat below"
                );
            }
        }
        if held >= 90.0 {
            assert_eq!(heat_capped, 0.0);
            assert!(heat_uncapped > 0.0, "the control: uncapped, the heat rises");
        } else {
            assert!(heat_capped > 0.0 && heat_capped == heat_uncapped);
        }
    }
}
