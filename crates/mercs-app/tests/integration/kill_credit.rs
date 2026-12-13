#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **Who a wreck's blast and a wall's kill are credited to, over the corpus**
//! (wave 5's D8; the owner's Q4 and Q5 of stage 8; `mercs_sim::kill_credit`).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration kill_credit:: -- --ignored --nocapture
//! ```
//!
//! Every mission scene is flown twice in lockstep, from the same assembly
//! and with the same input: once under the rules before D8
//! (`BlastCredit::Wreck`, `CollisionCredit::Nobody`) and once under D8's
//! (`BlastCredit::Killer`, `CollisionCredit::LastDamager`), both with the
//! effect models' radii bound as the client binds them. **The two must stay
//! the same fight to the tick** (the credit moves nothing a recording
//! replays, so no `RULE` byte): the census asserts it. Every death the two
//! credit differently is printed with both credits, the player's tally and
//! the career handoff's kill counts (the pay) of each, and whether the
//! victim is a salvage candidate under each. A death credited before to a
//! Mech already dead is a wreck's blast or pop; one credited to nobody
//! before and to somebody after is a collision with the world.

use std::collections::BTreeSet;

use mercs_sim::kill_credit::{AmmunitionCredit, BlastCredit, CollisionCredit};
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;

use crate::common::{archive, stand_ins};
use crate::helicopters::{flight, scenes};
use crate::splash_sphere::{effect_models, give_radii};

/// The fight's state as one number: the tick, the random stream, every
/// Mech's place, heading, sections and mark, the live shots and effects.
fn state_hash(runtime: &MissionRuntime) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut fold = |value: u64| {
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    fold(runtime.tick as u64);
    let (uniform, gaussian) = runtime.random.cursors();
    fold(uniform as u64);
    fold(gaussian as u64);
    for mech in std::iter::once(&runtime.pilots[0].mech).chain(runtime.ai.iter().map(|a| &a.mech)) {
        for v in [
            mech.position.x,
            mech.position.y,
            mech.position.z,
            mech.heading_degrees,
        ] {
            fold(u64::from(v.to_bits()));
        }
        for section in &mech.sections {
            for v in [section.front_armor, section.rear_armor, section.internal] {
                fold(u64::from(v.to_bits()));
            }
        }
        fold(u64::from(mech.destroyed));
    }
    fold(runtime.projectiles.live() as u64);
    fold(runtime.effects.live_count() as u64);
    hash
}

/// Who a world handle is, for the report: the player, or AI `n` and its
/// chassis.
fn who(runtime: &MissionRuntime, chassis: &[String], handle: Option<u32>) -> String {
    let Some(handle) = handle else {
        return "nobody".to_owned();
    };
    if handle == runtime.player_shot_source() {
        return "the player".to_owned();
    }
    for (slot, actor) in runtime.ai.iter().enumerate() {
        let own = runtime
            .actor_handles
            .get(actor.actor_index)
            .copied()
            .flatten();
        if own.is_some_and(|h| u32::from(h.0) == handle) {
            let name = chassis.get(actor.actor_index).cloned().unwrap_or_default();
            let dead = if actor.mech.destroyed {
                ", a wreck"
            } else {
                ""
            };
            return format!("AI {slot} ({name}{dead})");
        }
    }
    format!("handle {handle:#x}")
}

/// The AI slot a victim's world handle names, if it is an AI actor's.
fn ai_slot_of(runtime: &MissionRuntime, victim: u16) -> Option<usize> {
    runtime.ai.iter().position(|actor| {
        runtime
            .actor_handles
            .get(actor.actor_index)
            .copied()
            .flatten()
            .is_some_and(|h| h.0 == victim)
    })
}

#[derive(Default)]
struct Tally {
    deaths: usize,
    blast: usize,
    collision: usize,
    ammunition: usize,
    other: usize,
    met: usize,
    /// Ammunition explosions in the flights (the after flight's count).
    explosions: u64,
}

/// Which pair of rules a census flies in lockstep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Census {
    /// D8's: the wreck's blast and the wall's kill, before and after.
    BlastAndCollision,
    /// G12's: an ammunition explosion's blast, the exploding Mech's before
    /// and the critical's attacker's after (D8's rules in both).
    Ammunition,
}

/// **The census**: every mission scene, `MERCS_KILL_CREDIT_TICKS` (20,000)
/// ticks each, the player walking at 0.6 throttle and firing his first
/// weapon (`mission_fight`'s pilot). A diagnostic: it prints every death
/// the two rules credit differently and asserts that the two fights are
/// the same fight.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_kill_credit_census_over_the_corpus() {
    census(Census::BlastAndCollision);
}

/// **The ammunition explosion's census** (G12; the owner's Q7 of stage 9):
/// the same corpus and pilot, the two flights differing only in
/// `AmmunitionCredit` (`Victim` before, `Attacker` after). Every death the
/// two credit differently is a blast of a bin going up (or a death in a
/// chain one started, credited onward by D8's wreck rule).
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_ammunition_credit_census_over_the_corpus() {
    census(Census::Ammunition);
}

fn census(which: Census) {
    let bytes = archive();
    let ticks: u32 = std::env::var("MERCS_KILL_CREDIT_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000);
    let only = std::env::var("MERCS_KILL_CREDIT_SCENE").ok();
    // `MERCS_KILL_CREDIT_THROTTLE` walks the player faster (1.0 runs him
    // into more of the world).
    let throttle: f32 = std::env::var("MERCS_KILL_CREDIT_THROTTLE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.6);
    let input = MechInput {
        throttle,
        selected_weapon: Some(0),
        fire: true,
        ..MechInput::default()
    };
    let shipped = mercs_sim::mission_runtime::StandIns {
        difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
        ..stand_ins()
    };
    let mut tally = Tally::default();
    let mut scenes_run = 0;
    for scene in scenes(&bytes) {
        if only.as_ref().is_some_and(|only| *only != scene) {
            continue;
        }
        let (Some(mut before), Some(mut after)) = (
            flight(&bytes, &scene, shipped),
            flight(&bytes, &scene, shipped),
        ) else {
            continue;
        };
        scenes_run += 1;
        let models = effect_models(&bytes, &scene);
        give_radii(&models, &mut before.runtime.effects);
        give_radii(&models, &mut after.runtime.effects);
        match which {
            Census::BlastAndCollision => {
                before.runtime.blast_credit = BlastCredit::Wreck;
                before.runtime.collision_credit = CollisionCredit::Nobody;
                after.runtime.blast_credit = BlastCredit::Killer;
                after.runtime.collision_credit = CollisionCredit::LastDamager;
            }
            Census::Ammunition => {
                before.runtime.ammunition_credit = AmmunitionCredit::Victim;
                after.runtime.ammunition_credit = AmmunitionCredit::Attacker;
            }
        }
        let mut seen: BTreeSet<u16> = BTreeSet::new();
        for tick in 1..=ticks {
            before.runtime.step(&input);
            tally.explosions += after.runtime.step(&input).ammunition_explosions;
            assert_eq!(
                state_hash(&before.runtime),
                state_hash(&after.runtime),
                "{scene}: the credit moved the fight at tick {tick}"
            );
            for (&victim, &then) in &after.runtime.killed_by {
                if !seen.insert(victim) {
                    continue;
                }
                tally.deaths += 1;
                let was = before.runtime.killed_by.get(&victim).copied().flatten();
                // A death in the step its Mech met something: a collision's
                // own, or one beside it. Printed whether or not the credit
                // moved, so a wall's kill with no damager is seen too.
                let met = ai_slot_of(&after.runtime, victim).map_or_else(
                    || after.runtime.pilots[0].collision.collided(),
                    |slot| after.runtime.ai[slot].collision.collided(),
                );
                if met {
                    tally.met += 1;
                    println!(
                        "{scene} tick {tick}: a death in a step its Mech met something: credited before to {}, after to {}",
                        who(&before.runtime, &before.chassis, was),
                        who(&after.runtime, &after.chassis, then),
                    );
                }
                if was == then {
                    continue;
                }
                let dead_before = was.is_some_and(|h| {
                    u16::try_from(h)
                        .ok()
                        .is_some_and(|h| before.runtime.killed_by.contains_key(&h))
                });
                let cause = if which == Census::Ammunition {
                    tally.ammunition += 1;
                    "an ammunition explosion's blast (or a chain it began)"
                } else if dead_before {
                    tally.blast += 1;
                    "a wreck's blast or pop"
                } else if was.is_none() {
                    tally.collision += 1;
                    "a collision with the world"
                } else {
                    tally.other += 1;
                    "another"
                };
                let player = after.runtime.player_shot_source();
                let victim_is = ai_slot_of(&after.runtime, victim).map_or_else(
                    || "the player".to_owned(),
                    |slot| {
                        let actor = &after.runtime.ai[slot];
                        let name = after
                            .chassis
                            .get(actor.actor_index)
                            .cloned()
                            .unwrap_or_default();
                        format!("AI {slot} ({name}, class {})", actor.mech.spec.actor_class)
                    },
                );
                let hostile_mech = ai_slot_of(&after.runtime, victim).is_some_and(|slot| {
                    let actor = &after.runtime.ai[slot];
                    actor.mech.spec.actor_class == 1 && actor.group != after.runtime.pilots[0].group
                });
                println!(
                    "{scene} tick {tick}: {victim_is} destroyed by {cause}; credited before to {}, after to {}; the player's kills {} -> {}; the handoff's kills {:?} -> {:?}; a salvage candidate {} -> {}",
                    who(&before.runtime, &before.chassis, was),
                    who(&after.runtime, &after.chassis, then),
                    before.runtime.confirmed_kills(),
                    after.runtime.confirmed_kills(),
                    before.runtime.handoff_kills(),
                    after.runtime.handoff_kills(),
                    hostile_mech && was == Some(player),
                    hostile_mech && then == Some(player),
                );
            }
        }
        println!(
            "{scene}: {} of {} AI destroyed, the player destroyed {}, {} deaths recorded, the player's kills {}",
            after.runtime.ai.iter().filter(|a| a.mech.destroyed).count(),
            after.runtime.ai.len(),
            after.runtime.pilots[0].mech.destroyed,
            after.runtime.killed_by.len(),
            after.runtime.confirmed_kills()
        );
        let differ = before.runtime.confirmed_kills() != after.runtime.confirmed_kills();
        if differ {
            println!(
                "{scene} at {ticks}: the player's kills {} before, {} after; the handoff's kills {:?} both",
                before.runtime.confirmed_kills(),
                after.runtime.confirmed_kills(),
                after.runtime.handoff_kills()
            );
        }
        assert_eq!(
            before.runtime.handoff_kills(),
            after.runtime.handoff_kills(),
            "{scene}: the pay counts every enemy death whoever killed it"
        );
    }
    println!(
        "kill credit census ({which:?}): {scenes_run} scenes, {ticks} ticks each, throttle {throttle}; {} deaths, credited differently: {} by a wreck's blast or pop, {} by a collision with the world, {} by an ammunition explosion, {} other; {} deaths in a step the Mech met something; {} ammunition explosions",
        tally.deaths,
        tally.blast,
        tally.collision,
        tally.ammunition,
        tally.other,
        tally.met,
        tally.explosions
    );
    assert!(scenes_run > 0, "no scene ran");
    assert_eq!(tally.other, 0, "only the two rules move a credit");
}

/// One run of the building case: the player idle until an AI actor's fire
/// has reached him, then set 1,500 units short of the nearest named
/// building wider and taller than a Mech, and run at it at twelve units a
/// tick; at `zero_at` (a tick of the run) his centre torso's structure is
/// set to zero before the step.
struct WallRun {
    flight: crate::helicopters::Flight,
    hurt_at: u32,
    hurt_by: Option<u32>,
    building: (usize, mercs_sim::projectiles::Target),
    first_contact: Option<u32>,
    died: Option<(u32, bool)>,
}

fn wall_run(
    bytes: &[u8],
    scene: &str,
    blast: BlastCredit,
    collision: CollisionCredit,
    zero_at: Option<u32>,
) -> WallRun {
    let shipped = mercs_sim::mission_runtime::StandIns {
        difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
        ..stand_ins()
    };
    let mut flight = flight(bytes, scene, shipped).expect("the scene assembles");
    let models = effect_models(bytes, scene);
    give_radii(&models, &mut flight.runtime.effects);
    flight.runtime.blast_credit = blast;
    flight.runtime.collision_credit = collision;
    let runtime = &mut flight.runtime;
    let player = runtime.player_shot_source();
    let mut hurt_at = None;
    for tick in 1..=60_000u32 {
        runtime.step(&MechInput::default());
        if runtime.pilots[0]
            .mech
            .last_damaged_by
            .is_some_and(|by| by != player)
        {
            hurt_at = Some(tick);
            break;
        }
    }
    let hurt_at = hurt_at.expect("an AI actor's fire reached the player");
    let hurt_by = runtime.pilots[0].mech.last_damaged_by;
    let at = runtime.pilots[0].mech.position;
    let building = (0..runtime.scenery.len())
        .filter(|&i| runtime.scenery_statics[i].is_some())
        .map(|i| (i, runtime.scenery[i]))
        .filter(|(_, t)| t.max.x - t.min.x > 2_000.0 && t.max.y - t.min.y > 1_000.0)
        .min_by(|a, b| {
            let d = |t: &mercs_sim::projectiles::Target| {
                (t.sphere_centre.x - at.x).powi(2) + (t.sphere_centre.z - at.z).powi(2)
            };
            d(&a.1).total_cmp(&d(&b.1))
        })
        .expect("the map has a named building");
    let target = building.1;
    let (x, z) = ((target.min.x + target.max.x) / 2.0, target.min.z - 1_500.0);
    let y = runtime.support.height_below(x, z, target.max.y + 2_000.0);
    runtime.pilots[0].mech.position = mercs_sim::movement::Vector3 { x, y, z };
    runtime.pilots[0].mech.integrated_position = runtime.pilots[0].mech.position;
    runtime.pilots[0].mech.heading_degrees = 0.0;
    let centre = mercs_sim::damage::BodyLocation::CenterTorso.section_index();
    let walk = MechInput {
        throttle: 1.0,
        ..MechInput::default()
    };
    let (mut first_contact, mut died) = (None, None);
    for tick in 0..600u32 {
        if zero_at == Some(tick) {
            runtime.pilots[0].mech.sections[centre].internal = 0.0;
        }
        runtime.pilots[0].mech.motion_z.velocity = 12.0;
        runtime.step(&walk);
        let met = runtime.pilots[0].collision.collided();
        if met && first_contact.is_none() {
            first_contact = Some(tick);
        }
        if runtime.pilots[0].mech.destroyed {
            died = Some((tick, met));
            break;
        }
        if zero_at.is_none() && first_contact.is_some() {
            break;
        }
    }
    WallRun {
        flight,
        hurt_at,
        hurt_by,
        building,
        first_contact,
        died,
    }
}

/// **A death against a building on a real map**, the case the corpus's
/// fights never made: `MERCS_KILL_CREDIT_WALL_SCENE` (`sig2scn1`). A probe
/// run finds the tick the player first meets the building ([`wall_run`]);
/// then the same run twice, the rules before and D8's, his centre torso's
/// structure set to zero just before that step, so the blow the building
/// deals settles it and is the death (the same harness the kernel's own
/// collision tests use). Both builds credit it to nobody (`-2`); D8 to the
/// AI actor whose damage reached him last. A diagnostic: it prints both
/// credits and asserts them, and that the two runs are the same fight.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn a_death_against_a_building_on_a_real_map() {
    let bytes = archive();
    let scene =
        std::env::var("MERCS_KILL_CREDIT_WALL_SCENE").unwrap_or_else(|_| "sig2scn1".to_owned());
    let probe = wall_run(
        &bytes,
        &scene,
        BlastCredit::Killer,
        CollisionCredit::LastDamager,
        None,
    );
    let contact = probe.first_contact.expect("the run reached the building");
    let before = wall_run(
        &bytes,
        &scene,
        BlastCredit::Wreck,
        CollisionCredit::Nobody,
        Some(contact),
    );
    let after = wall_run(
        &bytes,
        &scene,
        BlastCredit::Killer,
        CollisionCredit::LastDamager,
        Some(contact),
    );
    assert_eq!(
        state_hash(&before.flight.runtime),
        state_hash(&after.flight.runtime)
    );
    let runtime = &after.flight.runtime;
    let handle = runtime.actor_handles[runtime.pilots[0].actor_index.expect("placed")]
        .expect("the player has a handle");
    let was = before.flight.runtime.killer_of(handle);
    let then = runtime.killer_of(handle);
    let (index, target) = after.building;
    println!(
        "{scene}: the player hurt by {} at tick {}, set beside building {index} (box {:?} to {:?}), met it {contact} ticks into the run; died {:?} (tick, met the world then); credited before to {}, after to {}; the player's kills {} both; the handoff's kills {:?} both",
        who(runtime, &after.flight.chassis, after.hurt_by),
        after.hurt_at,
        target.min,
        target.max,
        after.died,
        who(
            &before.flight.runtime,
            &before.flight.chassis,
            was.flatten()
        ),
        who(runtime, &after.flight.chassis, then.flatten()),
        runtime.confirmed_kills(),
        runtime.handoff_kills(),
    );
    assert_eq!(before.died, after.died);
    assert_eq!(after.died, Some((contact, true)), "he died against it");
    assert_eq!(was, Some(None), "both builds: nobody");
    assert_eq!(then, Some(after.hurt_by), "D8: the last to damage him");
}
