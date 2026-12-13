#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **lut4's ravine group wakes on sight; wol1's defenders engage the rescue
//! helicopter** (wave 5, stage 12's R16; the owner's notes under stage 11's
//! Q15 and Q13).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration held_wake:: -- --ignored --nocapture
//! ```
//!
//! Each flight is a scene assembled as the archive harnesses assemble it,
//! the player kept whole, flown by a script (`mercs_app::held_watch`): he
//! stands at his start, walks at a Timber Wolf's pace (14 units a tick,
//! 25 m/s) toward a point, or defends wol1's three hills in turn,
//! destroying each defender once it has been within 300 m of him for ten
//! seconds. Every rule both ways: `HeldWake::Authored` / `Sighted` and
//! `CraftDefence::Authored` / `Engaged`.

use mercs_app::held_watch::{self, Pilot, Seen};
use mercs_sim::craft_defence::CraftDefence;
use mercs_sim::held_wake::HeldWake;
use mercs_sim::mech::MechInput;
use mercs_sim::mission::Status;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;

use crate::common::{archive, stand_ins};
use crate::helicopters::flight;

/// A Timber Wolf's pace, units a tick.
const PACE: f32 = 14.0;

/// `scene` assembled as the client assembles it, its corrections applied,
/// under the two rules.
pub(crate) fn assembled(
    bytes: &[u8],
    scene: &str,
    held: HeldWake,
    defence: CraftDefence,
) -> MissionRuntime {
    let shipped = mercs_sim::mission_runtime::StandIns {
        difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
        ..stand_ins()
    };
    let mut f = flight(bytes, scene, shipped).expect("the scene assembles");
    f.runtime.path_fly_on = Some(256_000.0);
    mercs_sim::unbound_targets::rebind(&mut f.runtime, scene, &f.registrations);
    mercs_sim::unbound_targets::correct(
        &mut f.runtime,
        scene,
        &f.registrations,
        mercs_sim::unbound_targets::BindingCorrections::Corrected,
    );
    let _ = mercs_sim::objective_repairs::apply(
        &mut f.runtime.mission,
        scene,
        mercs_sim::objective_repairs::ObjectiveRepairs::Corrected,
    );
    let changed = mercs_sim::held_wake::apply(&mut f.runtime, scene, held);
    if !changed.is_empty() {
        println!("{scene}: held wake {held:?}: {changed:?}");
    }
    if let Some(watch) = f.runtime.install_craft_defence(scene, defence) {
        println!("{scene}: craft defence {defence:?}: {watch:?}");
    }
    f.runtime
}

fn held_rule() -> HeldWake {
    match std::env::var("MERCS_HELD_WAKE").as_deref() {
        Ok("authored") => HeldWake::Authored,
        _ => HeldWake::Sighted,
    }
}

fn defence_rule() -> CraftDefence {
    match std::env::var("MERCS_CRAFT_DEFENCE").as_deref() {
        Ok("authored") => CraftDefence::Authored,
        _ => CraftDefence::Engaged,
    }
}

fn env_i32(name: &str, default: i32) -> i32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// **The diagnostic**: `MERCS_WATCH_SCENE` (lut4scn1), `MERCS_WATCH_GROUPS`
/// (1), `MERCS_TICKS` (20,000), `MERCS_WATCH_PERIOD` (1,810), and, for a
/// walk, `MERCS_WATCH_TO=x,z`, `MERCS_WATCH_PACE` (units a tick),
/// `MERCS_WATCH_SHORT`; `MERCS_WATCH_DEFEND=1` defends the watched groups'
/// hills in order; `MERCS_HELD_WAKE` and `MERCS_CRAFT_DEFENCE` (`authored`)
/// the rules.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_groups_asked_for_watched() {
    let bytes = archive();
    let scene = std::env::var("MERCS_WATCH_SCENE").unwrap_or_else(|_| "lut4scn1".into());
    let groups: Vec<u8> = std::env::var("MERCS_WATCH_GROUPS")
        .unwrap_or_else(|_| "1".into())
        .split(',')
        .filter_map(|g| g.trim().parse().ok())
        .collect();
    let mut runtime = assembled(&bytes, &scene, held_rule(), defence_rule());
    let craft = runtime.craft_watch.as_ref().map(|w| w.craft);
    let pilot = if std::env::var("MERCS_WATCH_DEFEND").is_ok() {
        defending(&runtime, &groups)
    } else {
        match std::env::var("MERCS_WATCH_TO").ok().and_then(|v| {
            let (x, z) = v.split_once(',')?;
            Some((x.trim().parse::<f32>().ok()?, z.trim().parse::<f32>().ok()?))
        }) {
            Some((x, z)) => Pilot::Walks {
                to: Vector3 { x, y: 0.0, z },
                pace: env_i32("MERCS_WATCH_PACE", PACE as i32) as f32,
                from: env_i32("MERCS_WATCH_FROM", 0),
                short: env_i32("MERCS_WATCH_SHORT", 5_000) as f32,
            },
            None => Pilot::Stands,
        }
    };
    println!(
        "{scene}: the player at {:?}, {pilot:?}",
        runtime.pilots[0].mech.position
    );
    held_watch::watch(
        &mut runtime,
        &scene,
        &groups,
        craft,
        &pilot,
        env_i32("MERCS_TICKS", 20_000),
        env_i32("MERCS_WATCH_PERIOD", 1_810),
    );
}

/// A pilot defending `groups`' hills in order, from the start.
fn defending(runtime: &MissionRuntime, groups: &[u8]) -> Pilot {
    Pilot::Defends {
        hills: held_watch::hills_of(runtime, groups),
        pace: PACE,
        from: 0,
        short: 15_000.0,
        reach: 30_000.0,
        after: 1_810,
    }
}

/// **lut4's ravine group** (group 1: a Timber Wolf and two Hellbringers,
/// 600 m west of the player's start) with the player walking straight at
/// the Timber Wolf and stopping 50 m from it, 16,000 ticks (88 s): as
/// authored (both builds) not one of them wakes, beside him for a minute;
/// sighted, each wakes with him inside its 400 m and is running and firing
/// before he reaches it. Standing at his start, both rules wake all three
/// on their record's 100-second deadline (tick 18,282).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn lut4s_ravine_group_wakes_on_sight_and_as_authored_sleeps() {
    let bytes = archive();
    let walk = |held| {
        let mut runtime = assembled(&bytes, "lut4scn1", held, CraftDefence::Engaged);
        let pilot = Pilot::Walks {
            to: Vector3 {
                x: -2_000.0,
                y: 0.0,
                z: -18_600.0,
            },
            pace: PACE,
            from: 0,
            short: 5_000.0,
        };
        held_watch::watch(
            &mut runtime,
            &format!("lut4 walk {held:?}"),
            &[1],
            None,
            &pilot,
            16_000,
            1_810,
        )
    };
    let authored = walk(HeldWake::Authored);
    assert_eq!(authored.actors.len(), 3);
    for actor in &authored.actors {
        assert_eq!(actor.woke, None, "as authored, asleep: {actor:?}");
    }
    let sighted = walk(HeldWake::Sighted);
    assert_eq!(sighted.actors.len(), 3);
    // One sights him inside its 400 m and the leader sends the group, one
    // actor a tick.
    let first = sighted
        .actors
        .iter()
        .filter_map(|a| a.woke)
        .min_by_key(|w| w.0)
        .expect("sighted, awake");
    assert!(
        sighted
            .actors
            .iter()
            .any(|a| a.woke.is_some_and(|(_, d)| d <= 40_100.0)),
        "one wakes with the player inside its 400 m: {:?}",
        sighted.actors
    );
    for actor in &sighted.actors {
        let (woke, _) = actor.woke.expect("sighted, awake");
        assert!(woke - first.0 <= 5, "the group together: {actor:?}");
        let (running, distance) = actor.running.expect("its reactor runs");
        assert!(
            running - woke < 1_600,
            "started inside eight seconds: {actor:?}"
        );
        assert!(
            distance > 15_000.0,
            "running before he reaches it: {actor:?}"
        );
    }
    for held in [HeldWake::Authored, HeldWake::Sighted] {
        let mut runtime = assembled(&bytes, "lut4scn1", held, CraftDefence::Engaged);
        let seen = held_watch::watch(
            &mut runtime,
            &format!("lut4 stand {held:?}"),
            &[1],
            None,
            &Pilot::Stands,
            22_000,
            1_810,
        );
        for actor in &seen.actors {
            assert_eq!(
                actor.woke.map(|w| w.0),
                Some(18_282),
                "{held:?}: its deadline: {actor:?}"
            );
        }
    }
}

/// What a wol1 flight ended with: the helicopter's fate and the two
/// DropShips' records (13 and 14, which its charges complete).
fn wol1_outcome(runtime: &MissionRuntime, seen: &Seen) -> (Option<i32>, [Status; 2]) {
    let star = runtime.mission.player_star().expect("the player's star");
    let records = &runtime.mission.objectives[star];
    (
        seen.craft.as_ref().and_then(|c| c.destroyed),
        [records[13].status, records[14].status],
    )
}

/// **wol1's helicopter, with the player standing and defending**, 60,000
/// ticks (331 s), under both rules. Standing: as authored no defender goes
/// near it and its charges complete both DropShip records (the nukes at
/// Nav Alpha and Beta); engaged, Nav Alpha's group sights it at 400 m and
/// it is destroyed before it lands. Defending (the player at each hill in
/// turn, each defender destroyed ten seconds after it comes within 300 m
/// of him): it survives and completes both records, under either rule.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn wol1s_helicopter_dies_undefended_and_lives_defended() {
    let bytes = archive();
    let mut outcomes = Vec::new();
    for defence in [CraftDefence::Authored, CraftDefence::Engaged] {
        for defends in [false, true] {
            let mut runtime = assembled(&bytes, "wol1scn1", HeldWake::Sighted, defence);
            let craft = runtime.craft_watch.as_ref().map(|w| w.craft);
            assert!(craft.is_some(), "the helicopter is watched");
            let pilot = if defends {
                defending(&runtime, &[1, 2, 3])
            } else {
                Pilot::Stands
            };
            let label = format!(
                "wol1 {defence:?} {}",
                if defends { "defended" } else { "standing" }
            );
            let seen = held_watch::watch(
                &mut runtime,
                &label,
                &[1, 2, 3],
                craft,
                &pilot,
                60_000,
                3_620,
            );
            let outcome = wol1_outcome(&runtime, &seen);
            println!(
                "{label}: the helicopter destroyed at {:?}, DropShip records {:?}",
                outcome.0, outcome.1
            );
            outcomes.push((defence, defends, outcome));
        }
    }
    // **The margin**: engaged, the same defender setting out later, how
    // late he can leave and still keep it.
    for late in [15, 30, 45, 60, 90] {
        let mut runtime = assembled(&bytes, "wol1scn1", HeldWake::Sighted, CraftDefence::Engaged);
        let craft = runtime.craft_watch.as_ref().map(|w| w.craft);
        let pilot = match defending(&runtime, &[1, 2, 3]) {
            Pilot::Defends {
                hills,
                pace,
                short,
                reach,
                after,
                ..
            } => Pilot::Defends {
                hills,
                pace,
                from: late * 181,
                short,
                reach,
                after,
            },
            other => other,
        };
        let label = format!("wol1 Engaged defended from {late} s");
        let seen = held_watch::watch(
            &mut runtime,
            &label,
            &[1, 2, 3],
            craft,
            &pilot,
            60_000,
            9_050,
        );
        let (destroyed, dropships) = wol1_outcome(&runtime, &seen);
        println!(
            "{label}: the helicopter destroyed at {destroyed:?}, its hit points {:?}, DropShip records {dropships:?}",
            seen.craft.as_ref().map(|c| c.hit_points)
        );
    }
    for (defence, defends, (destroyed, dropships)) in outcomes {
        match (defence, defends) {
            (CraftDefence::Engaged, false) => {
                assert!(destroyed.is_some(), "undefended, engaged: it dies");
            }
            _ => {
                assert_eq!(destroyed, None, "{defence:?} defended {defends}: it lives");
                assert_eq!(
                    dropships,
                    [Status::Succeeded; 2],
                    "{defence:?} {defends}: its charges"
                );
            }
        }
    }
}

/// **Every hold `HOLDS` names, walked at and stood beside** (R16r; the
/// owner's "Yes" to lut4's other two dormant groups and lut2's and lut5's
/// timed holds waking on sight too): each scene under both rules,
/// `MERCS_TICKS` (40,000, past the 210-second holds), the player walking at
/// 25 m/s from his start straight at the group's first actor (stopping
/// 50 m from it) or standing at his start. One `hold` row each: the
/// group's deadline, its widest `-1` range, the player's start distance,
/// and its first wake (tick, the player's distance then). Walked, sighted,
/// each group wakes with him inside its range, unless the mission ends
/// first (lut2's and lut5's groups stand at the mission area's edge, and
/// leaving it ends the mission); as authored, none
/// before its deadline (lut4's two, released by his own records, not at
/// all). Stood, both rules wake every actor on the same tick.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_named_hold_wakes_on_sight_walked_and_stood() {
    let bytes = archive();
    let ticks = env_i32("MERCS_TICKS", 40_000);
    let mut stood: Vec<(String, u8, HeldWake, Vec<Option<i32>>)> = Vec::new();
    for hold in mercs_sim::held_wake::HOLDS {
        for held in [HeldWake::Authored, HeldWake::Sighted] {
            for walks in [false, true] {
                let mut runtime = assembled(&bytes, hold.scene, held, CraftDefence::Engaged);
                let star = star_of(&runtime, hold.group).expect("the group's star");
                let deadline = runtime.mission.spec.stars[star].objectives
                    [usize::from(hold.record)]
                .deadline_seconds;
                let members: Vec<usize> = (0..runtime.ai.len())
                    .filter(|&i| runtime.ai[i].group == hold.group)
                    .collect();
                assert!(!members.is_empty(), "{} group {}", hold.scene, hold.group);
                let target = runtime.ai[members[0]].mech.position;
                let range = members
                    .iter()
                    .map(|&i| runtime.ai[i].config.ranges().configured_b as f32)
                    .fold(0.0, f32::max);
                let start = held_watch::horizontal(runtime.pilots[0].mech.position, target);
                let pilot = if walks {
                    Pilot::Walks {
                        to: target,
                        pace: PACE,
                        from: 0,
                        short: 5_000.0,
                    }
                } else {
                    Pilot::Stands
                };
                let how = if walks { "walked" } else { "stood" };
                let label = format!("{} group {} {held:?} {how}", hold.scene, hold.group);
                // Every reaction to the player, to tell a touch's wake (R19).
                runtime.pilots[0].attack_marks.trace = Some(Default::default());
                let begun = runtime.tick;
                let seen = held_watch::watch(
                    &mut runtime,
                    &label,
                    &[hold.group],
                    None,
                    &pilot,
                    ticks,
                    9_050,
                );
                let trace = runtime.pilots[0]
                    .attack_marks
                    .trace
                    .take()
                    .unwrap_or_default();
                let first = seen
                    .actors
                    .iter()
                    .filter_map(|a| a.woke)
                    .min_by_key(|w| w.0);
                // How near the walk came to the group's first actor's
                // start before the flight ended (a mission can end first:
                // lut2's and lut5's groups stand outside the area the
                // player may leave, and leaving it ends the mission).
                let flown = seen.ended.unwrap_or(ticks);
                let closest = if walks {
                    (start - PACE * flown as f32).max(5_000.0)
                } else {
                    start
                };
                let slant = {
                    let (p, a) = (
                        runtime.pilots[0].mech.position,
                        runtime.ai[members[0]].mech.position,
                    );
                    ((p.x - a.x).powi(2) + (p.y - a.y).powi(2) + (p.z - a.z).powi(2)).sqrt()
                };
                println!(
                    "hold\t{}\tgroup {}\t{held:?}\t{how}\tdeadline {deadline} s\trange {:.0} m\tstart {:.0} m\tended {:?}, the walk {:.0} m off at its nearest (at the end {:.0} m across the ground and {:.0} m slant from its first actor, {:.0} m above it)\tfirst woke {}\tall {:?}",
                    hold.scene,
                    hold.group,
                    range / 100.0,
                    start / 100.0,
                    seen.ended,
                    closest / 100.0,
                    held_watch::horizontal(
                        runtime.pilots[0].mech.position,
                        runtime.ai[members[0]].mech.position
                    ) / 100.0,
                    slant / 100.0,
                    (runtime.pilots[0].mech.position.y - runtime.ai[members[0]].mech.position.y)
                        / 100.0,
                    first.map_or("never".to_owned(), |(t, d)| format!(
                        "tick {t} ({:.1} s), the player {:.0} m off",
                        f64::from(t) / 181.0,
                        d / 100.0
                    )),
                    seen.actors
                        .iter()
                        .map(|a| a.woke.map(|w| w.0))
                        .collect::<Vec<_>>()
                );
                // The deadline, in ticks, as the census sees the record
                // release (tick 18,282 for lut4's 100 s).
                let released = (deadline > 0).then(|| deadline * 181);
                match (held, walks) {
                    (HeldWake::Sighted, true) if first.is_none() => {
                        // Only a flight the mission ended leaves it asleep:
                        // lut2's and lut5's groups stand at the mission
                        // area's edge, and walking at them leaves it at 21
                        // to 25 s (lut5's three reached to 401-470 m first,
                        // unsighted in the seconds left: an open question).
                        assert!(
                            seen.ended.is_some(),
                            "{label}: sighted, walked at, asleep: {:?}",
                            seen.actors
                        );
                    }
                    (HeldWake::Sighted, true) => {
                        // The one that sights him wakes inside its range;
                        // the leader sends the rest one a tick, each then
                        // a little farther from him.
                        let (_, d) = first.expect("sighted, walked at: awake");
                        assert!(
                            seen.actors
                                .iter()
                                .any(|a| a.woke.is_some_and(|(_, d)| d <= range + 2.0 * PACE)),
                            "{label}: one wakes with him inside its range: {:?}",
                            seen.actors
                        );
                        assert!(
                            d >= 0.75 * range,
                            "{label}: before he reaches it: {d} against {range}"
                        );
                        for actor in &seen.actors {
                            assert!(actor.woke.is_some(), "{label}: the group wakes: {actor:?}");
                        }
                    }
                    (HeldWake::Authored, true) => {
                        for actor in &seen.actors {
                            // **Woken by his touch**, both builds' attack
                            // mark (R19, `RULE` 71): the walk ends 50 m
                            // short, but he can drift into it (the pilot
                            // never fires), and in both builds a touch turns
                            // a held Mech on him: its wake is the reactive
                            // acquisition's reaction to him, on that tick.
                            let reacted = actor.woke.is_some_and(|(t, _)| {
                                trace.rows.iter().any(|row| {
                                    row.reacted
                                        && row.actor == actor.index
                                        && (t - 1..=t).contains(&(row.tick - begun))
                                })
                            });
                            if reacted {
                                println!(
                                    "{label}: woken by his touch ({} contact ticks): {actor:?}",
                                    runtime.pilots[0].attack_marks.tally.contact_ticks
                                );
                                continue;
                            }
                            match (actor.woke, released) {
                                (None, _) => {}
                                (Some((t, _)), Some(r)) => {
                                    assert!(
                                        t >= r - 181,
                                        "{label}: not before its deadline: {actor:?}"
                                    )
                                }
                                (Some(_), None) => {
                                    panic!("{label}: woke with no deadline: {actor:?}")
                                }
                            }
                        }
                    }
                    (_, false) => stood.push((
                        hold.scene.to_owned(),
                        hold.group,
                        held,
                        seen.actors.iter().map(|a| a.woke.map(|w| w.0)).collect(),
                    )),
                }
            }
        }
    }
    for pair in stood.chunks(2) {
        assert_eq!(pair[0].3, pair[1].3, "stood, both rules alike: {pair:?}");
    }
}

/// **wol1's helicopter is the lowest priority** (R16r; the owner: "as long
/// as the hostile mech's don't decide to switch target back to the
/// helicopter while they're already engaging the player one one of their
/// lance members. the helicopter should be a low priority target to the
/// enemy mechs compared to the player and their lance."), under
/// `MERCS_CRAFT_DEFENCE`'s rule (engaged unless `authored`):
///
/// - **a lancemate engages Alpha's pair**: the heaviest actor of no
///   defending group, seated in the player's lance and held whole 250 m
///   from the pair toward his start (inside both of their 400 m), the
///   player standing; 30,000 ticks (166 s), the helicopter passing them on
///   its way to Nav Alpha. Neither of the pair ever turns from the lancemate
///   to the helicopter, though it comes well inside their range;
/// - **the player arrives while a defender is on the helicopter**: he
///   stands until one is, then walks at 25 m/s straight at it; it turns on
///   him within two ticks of his coming inside its `-2` range, and no
///   defender turns back to the helicopter.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn wol1s_helicopter_is_the_lowest_priority() {
    let bytes = archive();
    let defence = defence_rule();
    // A lancemate engaging Alpha's pair.
    let mut runtime = assembled(&bytes, "wol1scn1", HeldWake::Sighted, defence);
    let craft = runtime.craft_watch.as_ref().map(|w| w.craft);
    let (lancemate, at) =
        held_watch::lancemate_for(&runtime, 1, &[1, 2, 3, 5, 6]).expect("a lancemate");
    println!(
        "wol1 lancemate: AI {lancemate} (group {}, {} t) at {at:?}",
        runtime.ai[lancemate].group, runtime.ai[lancemate].mech.spec.tonnage
    );
    held_watch::seat_lancemate(&mut runtime, lancemate, at);
    let seen = held_watch::watch(
        &mut runtime,
        &format!("wol1 {defence:?} lancemate"),
        &[1, 2, 3],
        craft,
        &Pilot::StandsWithLancemate { lancemate, at },
        30_000,
        3_620,
    );
    held_watch::lowest_priority_with_a_lancemate(&runtime, &seen, &format!("{defence:?}"));
    // The player arriving while a defender is on the helicopter.
    let mut runtime = assembled(&bytes, "wol1scn1", HeldWake::Sighted, defence);
    let craft = runtime.craft_watch.as_ref().map(|w| w.craft);
    let seen = held_watch::watch(
        &mut runtime,
        &format!("wol1 {defence:?} arrives"),
        &[1, 2, 3],
        craft,
        &Pilot::Answers {
            pace: PACE,
            short: 5_000.0,
        },
        20_000,
        3_620,
    );
    held_watch::lowest_priority_on_arrival(&runtime, &seen, &format!("{defence:?}"));
}

/// A group's live record changing: the tick, from and to.
type RecordChange = (i32, Option<usize>, Option<usize>);

/// The star of AI group `group`, by the table's group index.
fn star_of(runtime: &MissionRuntime, group: u8) -> Option<usize> {
    runtime
        .mission
        .spec
        .stars
        .iter()
        .position(|s| s.group_index == i32::from(group))
}

/// **The census**: every scene whose table holds an AI group powered down
/// (a live record of kind `0x400`, state 10, or `0x800`, state 11), flown
/// with the player standing at his start for `MERCS_TICKS` (20,000), and
/// each held actor's wake: the tick, the cause (its group's live record
/// changed within two ticks, or it entered `target` with its record
/// unchanged: a sighting or an attack), the target and its distance, and
/// the player's distance. `MERCS_CENSUS_SCENES` narrows it; the rules are
/// `MERCS_HELD_WAKE`'s and `MERCS_CRAFT_DEFENCE`'s.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a census"]
fn every_powered_down_hold_and_when_it_wakes() {
    let bytes = archive();
    let only: Option<Vec<String>> = std::env::var("MERCS_CENSUS_SCENES").ok().map(|v| {
        v.split(',')
            .map(|s| s.trim().to_ascii_lowercase())
            .collect()
    });
    let ticks = env_i32("MERCS_TICKS", 20_000);
    let mut total = (0, 0, 0);
    for scene in crate::helicopters::scenes(&bytes) {
        let scene = scene.to_ascii_lowercase();
        if only.as_ref().is_some_and(|o| !o.contains(&scene)) {
            continue;
        }
        let mut runtime = assembled(&bytes, &scene, held_rule(), defence_rule());
        let player_group = runtime.pilots[0].group;
        let holds = runtime.mission.spec.stars.iter().any(|s| {
            s.group_index != i32::from(player_group)
                && s.objectives
                    .iter()
                    .any(|o| o.kind_mask == 0x400 || o.kind_mask == 0x800)
        });
        if !holds {
            continue;
        }
        let input = MechInput::default();
        let whole = runtime.pilots[0].mech.sections;
        for _ in 0..2 {
            runtime.step(&input);
        }
        let held: Vec<usize> = (0..runtime.ai.len())
            .filter(|&i| {
                let state = runtime.ai[i].rules.state;
                let star = star_of(&runtime, runtime.ai[i].group);
                let record = star.and_then(|s| runtime.mission.current_objective[s]);
                let kind = star
                    .zip(record)
                    .map(|(s, r)| runtime.mission.spec.stars[s].objectives[r].kind_mask);
                (state == 10 || state == 11) && matches!(kind, Some(0x400) | Some(0x800))
            })
            .collect();
        let mut woke: Vec<Option<String>> = vec![None; held.len()];
        let mut live: Vec<Option<usize>> = held
            .iter()
            .map(|&i| {
                star_of(&runtime, runtime.ai[i].group)
                    .and_then(|s| runtime.mission.current_objective[s])
            })
            .collect();
        let kinds: Vec<String> = held
            .iter()
            .map(|&i| {
                let star = star_of(&runtime, runtime.ai[i].group).unwrap();
                let r = runtime.mission.current_objective[star].unwrap();
                format!(
                    "{:#x} record {r} range {:.0} m",
                    runtime.mission.spec.stars[star].objectives[r].kind_mask,
                    runtime.ai[i].config.ranges().configured_b as f32 / 100.0
                )
            })
            .collect();
        let start = runtime.tick;
        let mut changed: Vec<Option<RecordChange>> = vec![None; held.len()];
        while runtime.tick - start < ticks && !held.is_empty() {
            let states: Vec<i16> = held.iter().map(|&i| runtime.ai[i].rules.state).collect();
            runtime.step(&input);
            runtime.pilots[0].mech.sections = whole;
            let tick = runtime.tick;
            for (n, &i) in held.iter().enumerate() {
                let star = star_of(&runtime, runtime.ai[i].group);
                let now = star.and_then(|s| runtime.mission.current_objective[s]);
                // The runtime moves a group on its new record the step after
                // the mission's update names it: a change within two ticks
                // is the record's.
                if now != live[n] {
                    changed[n] = Some((tick, live[n], now));
                }
                if woke[n].is_none() && states[n] != runtime.ai[i].rules.state {
                    let actor = &runtime.ai[i];
                    let player = held_watch::horizontal(
                        actor.mech.position,
                        runtime.pilots[0].mech.position,
                    );
                    let target = mercs_sim::ai::TargetHandle(actor.rules.targets.working);
                    let to = runtime
                        .world
                        .position(target)
                        .map_or(-1.0, |p| held_watch::horizontal(p, actor.mech.position));
                    let cause = if let Some((at, from, to)) = changed[n]
                        && tick - at <= 2
                    {
                        format!("record {from:?} -> {to:?}")
                    } else if actor.mech.destroyed {
                        "destroyed".to_string()
                    } else {
                        "sighting or attack".to_string()
                    };
                    woke[n] = Some(format!(
                        "tick {tick} ({:.1} s) state {} -> {}, {cause}, target {:#06x} {:.0} m off, the player {:.0} m off",
                        f64::from(tick) / 181.0,
                        states[n],
                        actor.rules.state,
                        target.0,
                        to / 100.0,
                        player / 100.0
                    ));
                }
                live[n] = now;
            }
            if woke.iter().all(Option::is_some) {
                break;
            }
        }
        for (n, &i) in held.iter().enumerate() {
            let actor = &runtime.ai[i];
            let player =
                held_watch::horizontal(actor.mech.position, runtime.pilots[0].mech.position);
            match &woke[n] {
                Some(line) => {
                    total.1 += 1;
                    println!(
                        "census {scene} AI {i} group {} {}: woke {line}",
                        actor.group, kinds[n]
                    );
                }
                None => {
                    total.2 += 1;
                    println!(
                        "census {scene} AI {i} group {} {}: still held at {} ticks, the player {:.0} m off",
                        actor.group,
                        kinds[n],
                        ticks,
                        player / 100.0
                    );
                }
            }
        }
        total.0 += held.len();
    }
    println!(
        "census: {} held actors, {} woke, {} still held",
        total.0, total.1, total.2
    );
}
