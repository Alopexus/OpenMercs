//! **The state entry's two other writes of the order flags, both rules
//! counted per opportunity over the corpus** (wave 5's R19s; `RULE` version
//! 77 and ADR 0099's section 6, placeholders; `mercs_sim::entry_flags`).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration entry_flags:: -- --ignored --nocapture
//! ```
//!
//! Both builds write an actor's order flags to 1 when it enters state 11
//! (`dead`, the player's Shutdown order) and trim a member of the player's
//! group to its low two bits when it enters any state but `attack`; this
//! project wrote neither. Every mission scene is flown by R19's charger (the
//! nearest enemy, closing to 150 m, firing when his torso is on it), and at
//! `MERCS_SHUTDOWN_AT` (default tick 600; `never` for no order) he orders
//! his whole lance to shut down, as the Command Computer's Shutdown does;
//! once under each rule. The runtime counts both writes per opportunity
//! beside the rule in force ([`mercs_sim::entry_flags::Tally`]): entries into
//! 11, ticks there deaf, attacks on an actor in 11 refused or answered,
//! sightings that send one out, and the mask's entries and the bits it
//! clears. `MERCS_CENSUS_SCENES` narrows the scenes, `MERCS_TICKS` sets the
//! run (default 9,000), `MERCS_ENTRY_FLAGS=before|both` runs one rule, and
//! `MERCS_ENTRY_EXAMPLES=1` prints each scene's traced examples.

use mercs_sim::entry_flags::{EntryFlags, Marks, Tally};
use mercs_sim::mech::MechInput;

use crate::common::{archive, stand_ins};
use crate::helicopters::{flight, scenes};
use crate::player_attack::{Charger, quarry};

/// The Command Computer's Shutdown, the sixth command.
const SHUTDOWN: usize = 6;

/// What one scene's run left.
struct Run {
    marks: Marks,
    lancemates: usize,
    ordered: usize,
    ticks: i32,
}

/// One scene flown under `rule`, the lance ordered to shut down at
/// `shutdown_at`.
fn fly(
    bytes: &[u8],
    scene: &str,
    rule: EntryFlags,
    ticks: u32,
    shutdown_at: Option<u32>,
) -> Option<Run> {
    let mut flight = flight(bytes, scene, stand_ins())?;
    let runtime = &mut flight.runtime;
    quarry(runtime)?;
    runtime.entry_flags = rule;
    let lancemates = runtime
        .ai
        .iter()
        .filter(|actor| actor.group == runtime.pilots[0].group)
        .count();
    let mut pilot = Charger::new();
    let mut ordered = 0;
    for tick in 0..ticks {
        if Some(tick) == shutdown_at {
            ordered = runtime.issue_order(0, mercs_sim::command_computer::ALL_POINTS, SHUTDOWN);
        }
        let input = pilot.input(runtime);
        runtime.step(&input);
        if runtime.pilots[0].mech.destroyed {
            break;
        }
    }
    Some(Run {
        marks: runtime.entry_flag_marks.clone(),
        lancemates,
        ordered,
        ticks: runtime.tick,
    })
}

/// Two tallies summed.
fn plus(a: Tally, b: Tally) -> Tally {
    Tally {
        dead_entries: a.dead_entries + b.dead_entries,
        dead_entries_lance: a.dead_entries_lance + b.dead_entries_lance,
        dead_latched: a.dead_latched + b.dead_latched,
        dead_ticks: a.dead_ticks + b.dead_ticks,
        dead_ticks_deaf: a.dead_ticks_deaf + b.dead_ticks_deaf,
        dead_attacked: a.dead_attacked + b.dead_attacked,
        dead_attacked_by_player: a.dead_attacked_by_player + b.dead_attacked_by_player,
        dead_attacked_lance: a.dead_attacked_lance + b.dead_attacked_lance,
        dead_refused: a.dead_refused + b.dead_refused,
        dead_reacted: a.dead_reacted + b.dead_reacted,
        dead_dispatched: a.dead_dispatched + b.dead_dispatched,
        dead_exits: a.dead_exits + b.dead_exits,
        mask_entries: a.mask_entries + b.mask_entries,
        mask_would_change: a.mask_would_change + b.mask_would_change,
        mask_changed: a.mask_changed + b.mask_changed,
        mask_bits: a.mask_bits | b.mask_bits,
    }
}

/// **Census: both writes per opportunity, every mission scene, under each
/// rule in turn.** Read how often an actor in state 11 is attacked and what
/// it did (refused under both builds' latch where its bit 0 lasts, answered
/// before), and how often the mask clears a bit, which no reader in this
/// project reads.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a census"]
fn both_entry_writes_per_opportunity_over_the_corpus() {
    let bytes = archive();
    let ticks: u32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(9_000);
    let shutdown_at: Option<u32> = match std::env::var("MERCS_SHUTDOWN_AT").as_deref() {
        Ok("never") => None,
        Ok(v) => v.parse().ok(),
        Err(_) => Some(600),
    };
    let wanted: Option<Vec<String>> = std::env::var("MERCS_CENSUS_SCENES")
        .ok()
        .map(|v| v.split(',').map(str::to_string).collect());
    let examples = std::env::var("MERCS_ENTRY_EXAMPLES").is_ok_and(|v| v == "1");
    let rules: Vec<EntryFlags> = match std::env::var("MERCS_ENTRY_FLAGS").as_deref() {
        Ok("before") => vec![EntryFlags::Before],
        Ok("both") => vec![EntryFlags::BothBuilds],
        _ => vec![EntryFlags::Before, EntryFlags::BothBuilds],
    };
    for rule in rules {
        let mut total = Tally::default();
        let (mut flown, mut with_lance, mut ordered) = (0, 0, 0);
        for scene in scenes(&bytes) {
            if wanted.as_ref().is_some_and(|w| !w.contains(&scene)) {
                continue;
            }
            let Some(run) = fly(&bytes, &scene, rule, ticks, shutdown_at) else {
                continue;
            };
            flown += 1;
            with_lance += usize::from(run.lancemates > 0);
            ordered += run.ordered;
            let tally = run.marks.tally;
            println!(
                "{rule:?} {scene}: {} ticks, lancemates {}, ordered to shut down {}; {}",
                run.ticks,
                run.lancemates,
                run.ordered,
                run.marks.summary()
            );
            if examples {
                print!("{}", run.marks.report());
            }
            // Under both builds' rule every entry into 11 latches; before,
            // none does, and the mask changes nothing.
            match rule {
                EntryFlags::BothBuilds => {
                    assert_eq!(tally.dead_latched, tally.dead_entries, "{scene}");
                    assert_eq!(tally.mask_changed, tally.mask_would_change, "{scene}");
                }
                EntryFlags::Before => {
                    assert_eq!(tally.dead_latched, 0, "{scene}");
                    assert_eq!(tally.mask_changed, 0, "{scene}");
                }
            }
            assert!(
                tally.dead_refused + tally.dead_reacted <= tally.dead_attacked,
                "{scene}: a refusal or a reaction in 11 is an attack on it"
            );
            total = plus(total, tally);
        }
        println!(
            "{rule:?} TOTAL over {flown} scenes ({with_lance} with a lance, {ordered} lancemates ordered to shut down), {ticks} ticks each: {}",
            Marks {
                tally: total,
                examples: Vec::new()
            }
            .summary()
        );
    }
}

/// Degrees in `(-180, 180]`.
fn wrap(degrees: f32) -> f32 {
    let wrapped = degrees.rem_euclid(360.0);
    if wrapped > 180.0 {
        wrapped - 360.0
    } else {
        wrapped
    }
}

/// **A pilot who runs from the nearest enemy**, full throttle away from it,
/// the turn's sign learned from how the heading answers (as R19's charger).
struct Runner {
    sign: f32,
    last_turn: f32,
    last_heading: f32,
}

impl Runner {
    fn input(&mut self, runtime: &mercs_sim::mission_runtime::MissionRuntime) -> MechInput {
        let heading = runtime.pilots[0].mech.torso_heading_degrees();
        let moved = wrap(heading - self.last_heading);
        if self.last_turn.abs() > 0.2 && moved.abs() > 0.01 {
            self.sign = if moved * self.last_turn > 0.0 {
                1.0
            } else {
                -1.0
            };
        }
        self.last_heading = heading;
        let Some((index, _)) = quarry(runtime) else {
            self.last_turn = 0.0;
            return MechInput::default();
        };
        let (at, me) = (
            runtime.ai[index].mech.position,
            runtime.pilots[0].mech.position,
        );
        let away = (me.x - at.x).atan2(me.z - at.z).to_degrees();
        let turn = (wrap(away - heading) / 20.0).clamp(-1.0, 1.0) * self.sign;
        self.last_turn = turn;
        MechInput {
            throttle: 1.0,
            turn,
            ..MechInput::default()
        }
    }
}

/// **A lancemate ordered to shut down and left in the enemy's way**
/// (R19s's watch): `MERCS_SCENE` (default `sig2scn1`, the one mission scene
/// that gives the player a lancemate), once under each rule, for
/// `MERCS_TICKS` (default 18,000). `MERCS_WATCH` picks how:
///
/// - `turned` (the default): the charger until `MERCS_SHUTDOWN_AT` (default
///   tick 600), when he orders his lance to shut down and stands; from then,
///   **by hand**, the enemy nearest the lancemate that is in `target` or
///   `attack` is aimed at the lancemate each tick (its working and persistent
///   targets), as if it had chosen it;
/// - `attacked`: the charger throughout, the order given on the first tick an
///   actor is in `attack` against a lancemate (none in sig2scn1);
/// - `run`: the order at `MERCS_SHUTDOWN_AT`, then he runs from the nearest
///   enemy, leaving the lancemate where it stood.
///
/// Prints each lancemate's state changes, the tally and the examples. Under
/// both builds' latch a lancemate attacked in state 11 stays there; before,
/// it answers.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a watch"]
fn a_lancemate_shut_down_in_the_enemy_s_way() {
    let bytes = archive();
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "sig2scn1".to_string());
    let ticks: u32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(18_000);
    let mode = std::env::var("MERCS_WATCH").unwrap_or_else(|_| "turned".to_string());
    let shutdown_at: u32 = std::env::var("MERCS_SHUTDOWN_AT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    for rule in [EntryFlags::Before, EntryFlags::BothBuilds] {
        let mut flight = flight(&bytes, &scene, stand_ins()).expect("assembles");
        let runtime = &mut flight.runtime;
        runtime.entry_flags = rule;
        let lance: Vec<usize> = (0..runtime.ai.len())
            .filter(|&i| runtime.ai[i].group == runtime.pilots[0].group)
            .collect();
        let handles: Vec<u16> = lance
            .iter()
            .filter_map(|&i| runtime.actor_handles[runtime.ai[i].actor_index])
            .map(|handle| handle.0)
            .collect();
        let mut charger = Charger::new();
        let mut runner = Runner {
            sign: 1.0,
            last_turn: 0.0,
            last_heading: 0.0,
        };
        let (mut ordered, mut order_tick, mut turned) = (0, None, None);
        let mut first_attacked: Option<i32> = None;
        let mut states: Vec<(i32, usize, i16)> = Vec::new();
        for tick in 0..ticks {
            let due =
                if mode == "attacked" {
                    order_tick.is_none()
                        && runtime.world.actors.iter().any(|actor| {
                            actor.ai_state == 3 && handles.contains(&actor.working_target)
                        })
                } else {
                    tick == shutdown_at
                };
            if due {
                ordered = runtime.issue_order(0, mercs_sim::command_computer::ALL_POINTS, SHUTDOWN);
                order_tick = Some(runtime.tick);
            }
            let after = order_tick.is_some() && mode != "attacked";
            if after && mode == "turned" {
                if let (Some(&mate), Some(&handle)) = (lance.first(), handles.first()) {
                    let at = runtime.ai[mate].mech.position;
                    let nearest = (0..runtime.ai.len())
                        .filter(|&i| runtime.ai[i].group != runtime.pilots[0].group)
                        .filter(|&i| !runtime.ai[i].mech.destroyed)
                        .filter(|&i| matches!(runtime.ai[i].state(), 2 | 3))
                        .min_by(|&a, &b| {
                            let d = |i: usize| {
                                let p = runtime.ai[i].mech.position;
                                (p.x - at.x).powi(2) + (p.z - at.z).powi(2)
                            };
                            d(a).total_cmp(&d(b))
                        });
                    if let Some(enemy) = nearest {
                        runtime.ai[enemy].rules.targets.working = handle;
                        runtime.ai[enemy].rules.targets.persistent = handle;
                        turned.get_or_insert((runtime.tick, enemy));
                    }
                }
            }
            let input = if !after {
                charger.input(runtime)
            } else if mode == "run" {
                runner.input(runtime)
            } else {
                MechInput::default()
            };
            let before: Vec<i16> = lance.iter().map(|&i| runtime.ai[i].state()).collect();
            runtime.step(&input);
            for (k, &i) in lance.iter().enumerate() {
                let now = runtime.ai[i].state();
                if now != before[k] {
                    states.push((runtime.tick, i, now));
                }
            }
            if first_attacked.is_none() && runtime.entry_flag_marks.tally.dead_attacked > 0 {
                first_attacked = Some(runtime.tick);
            }
            if runtime.pilots[0].mech.destroyed {
                break;
            }
        }
        let marks = &runtime.entry_flag_marks;
        let mate = lance.first().map(|&i| {
            let actor = &runtime.ai[i];
            (actor.state(), actor.order_flags, actor.mech.destroyed)
        });
        println!(
            "{rule:?} {scene} ({mode}): {} ticks, lance {lance:?}, ordered {ordered} at {order_tick:?}, enemy first turned {turned:?}, first attacked in 11 at {first_attacked:?}, lancemate at the end (state, flags, destroyed) {mate:?}; {}",
            runtime.tick,
            marks.summary()
        );
        for (tick, actor, state) in &states {
            println!("  lancemate AI {actor} at tick {tick}: state {state}");
        }
        for line in marks
            .report()
            .lines()
            .filter(|l| !l.contains("EnteredDead(12)") && !l.contains("tick 1 AI"))
        {
            println!("  {line}");
        }
        if rule == EntryFlags::BothBuilds {
            assert_eq!(
                marks.tally.dead_reacted, 0,
                "a latched lancemate never answers"
            );
        }
    }
}
