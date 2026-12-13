#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **When the player counts as attacking an actor, both rules counted per
//! opportunity over the corpus** (wave 5's R19; `RULE` version 71 and ADR
//! 0099, placeholders; `mercs_sim::player_attack`).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration player_attack:: -- --ignored --nocapture
//! ```
//!
//! Both builds mark the player as attacking an actor when his shot strikes it
//! or he touches an opposing one, and the mark lasts until another; this
//! project stood in with what lay under his reticle on a tick he fired, for
//! that tick. Every mission scene is flown by a scripted pilot who charges
//! the nearest opposing actor and fires when his torso is on it, once under
//! each rule; the runtime counts both rules beside the one in force
//! ([`mercs_sim::player_attack::Tally`]), so each run measures the two with
//! everything else held still, and the two runs differ only in which the AI
//! saw. `MERCS_CENSUS_SCENES` (comma-separated) narrows the scenes,
//! `MERCS_TICKS` sets the run (default 9,000, about fifty seconds), and
//! `MERCS_PLAYER_ATTACK=aimed|struck` runs one rule.

use mercs_sim::ai::{ActorAllegiance, TargetFamily, TargetHandle};
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::player_attack::{PlayerAttack, Tally};

use crate::common::{archive, stand_ins};
use crate::helicopters::{flight, scenes};

/// Degrees in `(-180, 180]`.
fn wrap(degrees: f32) -> f32 {
    let wrapped = degrees.rem_euclid(360.0);
    if wrapped > 180.0 {
        wrapped - 360.0
    } else {
        wrapped
    }
}

/// The nearest live actor of the opposing side, with its distance.
pub(crate) fn quarry(runtime: &MissionRuntime) -> Option<(usize, f32)> {
    let me = runtime.pilots[0].mech.position;
    runtime
        .ai
        .iter()
        .enumerate()
        .filter(|(_, actor)| !actor.mech.destroyed)
        .filter(|(_, actor)| {
            runtime
                .actor_handles
                .get(actor.actor_index)
                .copied()
                .flatten()
                .and_then(|handle| runtime.world.actors.get(i32::from(handle.slot())))
                .and_then(|object| object.allegiance)
                == Some(ActorAllegiance::Opposing)
        })
        .map(|(index, actor)| {
            let (dx, dz) = (actor.mech.position.x - me.x, actor.mech.position.z - me.z);
            (index, (dx * dx + dz * dz).sqrt())
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// How close the pilot closes before he stops: 150 m, so his shots leave
/// his muzzles short of the quarry. A ram passes 0.
const STAND_OFF: f32 = 15_000.0;

/// **A pilot who closes on the nearest enemy and fires when his torso is on
/// it**: full throttle at it to [`STAND_OFF`] (he touches what comes at him
/// or stands in his way), the turn by the bearing error, the trigger within
/// three degrees and 700 m. The turn's sign is learned from how the heading
/// answers.
pub(crate) struct Charger {
    sign: f32,
    last_turn: f32,
    last_heading: f32,
}

impl Charger {
    pub(crate) fn new() -> Self {
        Self {
            sign: 1.0,
            last_turn: 0.0,
            last_heading: 0.0,
        }
    }

    pub(crate) fn input(&mut self, runtime: &MissionRuntime) -> MechInput {
        let quarry = quarry(runtime);
        self.input_at(runtime, quarry, true, STAND_OFF)
    }

    /// At `quarry` (an AI index and its distance), firing only if `fires`.
    fn input_at(
        &mut self,
        runtime: &MissionRuntime,
        quarry: Option<(usize, f32)>,
        fires: bool,
        stand_off: f32,
    ) -> MechInput {
        let heading = runtime.pilots[0].mech.torso_heading_degrees();
        let moved = wrap(heading - self.last_heading);
        // Whether a positive turn input raises the heading: learned from the
        // last tick's input and what the heading did.
        if self.last_turn.abs() > 0.2 && moved.abs() > 0.01 {
            self.sign = if moved * self.last_turn > 0.0 {
                1.0
            } else {
                -1.0
            };
        }
        self.last_heading = heading;
        let Some((index, distance)) = quarry else {
            self.last_turn = 0.0;
            return MechInput::default();
        };
        let at = runtime.ai[index].mech.position;
        let me = runtime.pilots[0].mech.position;
        let bearing = (at.x - me.x).atan2(at.z - me.z).to_degrees();
        let error = wrap(bearing - heading);
        let turn = (error / 20.0).clamp(-1.0, 1.0) * self.sign;
        self.last_turn = turn;
        if std::env::var("MERCS_PILOT_TRACE").is_ok() && runtime.tick % 500 == 0 {
            println!(
                "  pilot tick {}: at ({:.0}, {:.0}) heading {heading:.1} quarry AI {index} {distance:.0} off, error {error:.1}, turn {turn:.2} (sign {}), power {}",
                runtime.tick, me.x, me.z, self.sign, runtime.pilots[0].mech.power.state
            );
        }
        MechInput {
            throttle: if distance > stand_off { 1.0 } else { 0.0 },
            turn,
            selected_weapon: Some(0),
            fire: fires && error.abs() < 3.0 && distance < 70_000.0,
            ..MechInput::default()
        }
    }
}

/// The distance in plan from the player to AI actor `index`.
fn distance_to(runtime: &MissionRuntime, index: usize) -> f32 {
    let (at, me) = (
        runtime.ai[index].mech.position,
        runtime.pilots[0].mech.position,
    );
    ((at.x - me.x).powi(2) + (at.z - me.z).powi(2)).sqrt()
}

/// One scene flown under `rule`: its tally, and the first tick an actor
/// turned on the player because he attacked it.
fn fly(bytes: &[u8], scene: &str, rule: PlayerAttack, ticks: u32) -> Option<(Tally, Option<u32>)> {
    let mut flight = flight(bytes, scene, stand_ins())?;
    let runtime = &mut flight.runtime;
    quarry(runtime)?;
    runtime.player_attack = rule;
    let mut pilot = Charger::new();
    let mut first = None;
    for tick in 0..ticks {
        let input = pilot.input(runtime);
        runtime.step(&input);
        if first.is_none() && runtime.pilots[0].attack_marks.tally.reactions > 0 {
            first = Some(tick);
        }
        if runtime.pilots[0].mech.destroyed {
            break;
        }
    }
    Some((runtime.pilots[0].attack_marks.tally, first))
}

/// **Census: both rules per opportunity, every mission scene, under each
/// rule in turn.** Read the stand-in's marks against both builds' (fired at
/// and missed; struck from outside the reticle; rammed), the actor-ticks
/// each publishes him as attacking, and the reactions it led to.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a census"]
fn both_attack_rules_per_opportunity_over_the_corpus() {
    let bytes = archive();
    let ticks: u32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(9_000);
    let wanted: Option<Vec<String>> = std::env::var("MERCS_CENSUS_SCENES")
        .ok()
        .map(|v| v.split(',').map(str::to_string).collect());
    let rules: Vec<PlayerAttack> = match std::env::var("MERCS_PLAYER_ATTACK").as_deref() {
        Ok("aimed") => vec![PlayerAttack::Aimed],
        Ok("struck") => vec![PlayerAttack::Struck],
        _ => vec![PlayerAttack::Aimed, PlayerAttack::Struck],
    };
    for rule in rules {
        let mut total = Tally::default();
        let (mut flown, mut reacted) = (0, 0);
        for scene in scenes(&bytes) {
            if wanted.as_ref().is_some_and(|w| !w.contains(&scene)) {
                continue;
            }
            let Some((tally, first)) = fly(&bytes, &scene, rule, ticks) else {
                continue;
            };
            flown += 1;
            reacted += usize::from(first.is_some());
            println!(
                "{rule:?} {scene}: first reaction {first:?}; {}",
                tally.describe()
            );
            total = total.plus(tally);
        }
        println!(
            "{rule:?} TOTAL over {flown} scenes ({reacted} with a reaction), {ticks} ticks each: {}",
            total.describe()
        );
    }
}

/// **Every turn-back of an actor on the player, per actor and tick** (R19r):
/// the scene flown by the charger under `MERCS_PLAYER_ATTACK` (default
/// both builds'), each reaction to him printed with the state it took the
/// actor from, the pass's decision, whether the handler ran, and the
/// actor's next ticks (state, throttle, turn, distance to him, heading off
/// his bearing). `MERCS_SCENE` (default mcc1scn1), `MERCS_TICKS` (9,000);
/// `MERCS_TRACE_ROWS` caps the rows printed.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn each_turn_back_on_the_player_per_actor() {
    let bytes = archive();
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "mcc1scn1".to_string());
    let ticks: u32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(9_000);
    let cap: usize = std::env::var("MERCS_TRACE_ROWS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(400);
    let rule = match std::env::var("MERCS_PLAYER_ATTACK").as_deref() {
        Ok("aimed") => PlayerAttack::Aimed,
        _ => PlayerAttack::Struck,
    };
    let mut flight = flight(&bytes, &scene, stand_ins()).expect("assembles");
    let runtime = &mut flight.runtime;
    runtime.player_attack = rule;
    runtime.pilots[0].attack_marks.trace = Some(Default::default());
    let mut pilot = Charger::new();
    for _ in 0..ticks {
        let input = pilot.input(runtime);
        runtime.step(&input);
        if runtime.pilots[0].mech.destroyed {
            break;
        }
    }
    let trace = runtime.pilots[0]
        .attack_marks
        .trace
        .take()
        .unwrap_or_default();
    let mut actors: Vec<usize> = trace.rows.iter().map(|row| row.actor).collect();
    actors.sort_unstable();
    actors.dedup();
    println!(
        "{rule:?} {scene}: {} ticks flown; {}",
        runtime.tick,
        runtime.pilots[0].attack_marks.tally.describe()
    );
    for &actor in &actors {
        let rows: Vec<_> = trace.rows.iter().filter(|r| r.actor == actor).collect();
        let reactions = rows.iter().filter(|r| r.reacted).count();
        let from_flee = rows.iter().filter(|r| r.reacted && r.state_in == 4).count();
        let ran = rows.iter().filter(|r| r.reacted && r.handler_ran).count();
        let kept = rows
            .iter()
            .filter(|r| r.reacted && r.state_out == 2)
            .count();
        let a = &runtime.ai[actor];
        println!(
            "AI {actor} (group {}, class {}): {reactions} reactions, {from_flee} from flee; the handler ran on {ran}; ended the tick in target on {kept}; now state {}, order flags {:#06x}, destroyed {}",
            a.group,
            a.mech.spec.actor_class,
            a.state(),
            a.order_flags,
            a.mech.destroyed
        );
        for state in [2i16, 3, 4] {
            for (n, r) in a.layers.merged(state).iter().enumerate() {
                println!(
                    "  state {state} rule {n}: {:?} sel {:#06x} op {} gate {:?} -> {} sel {:#06x}",
                    r.condition,
                    r.selector_a,
                    r.operand_b,
                    r.gate,
                    r.destination_state,
                    r.destination_selector
                );
            }
        }
    }
    for line in trace.report().iter().take(cap) {
        println!("{line}");
    }
}

/// **The recovered rule, by script, in one scene**: a miss marks nobody, a
/// hit marks what it struck and the mark stays after the shooting stops,
/// and the stand-in's mark lasts only the tick it fired on.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_hit_marks_and_the_mark_outlives_the_trigger() {
    let bytes = archive();
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "out1scn1".to_string());
    for rule in [PlayerAttack::Aimed, PlayerAttack::Struck] {
        let mut flight = flight(&bytes, &scene, stand_ins()).expect("assembles");
        let runtime = &mut flight.runtime;
        runtime.player_attack = rule;
        let mut pilot = Charger::new();
        let mut struck_at = None;
        for tick in 0..20_000u32 {
            let input = pilot.input(runtime);
            runtime.step(&input);
            if runtime.pilots[0].attack_marks.tally.hits > 0 {
                struck_at = Some(tick);
                break;
            }
        }
        let struck_at = struck_at.unwrap_or_else(|| {
            panic!(
                "{rule:?}: the charger lands no hit within 20,000 ticks; quarry {:?}, destroyed {}, live shots {}; {}",
                quarry(runtime),
                runtime.pilots[0].mech.destroyed,
                runtime.projectiles.live(),
                runtime.pilots[0].attack_marks.tally.describe()
            )
        });
        let mark = runtime.pilots[0].attack_marks.struck.expect("a hit marks");
        assert_eq!(mark.family(), Some(TargetFamily::Actor));
        // Stop shooting and stand: the mark stays under both builds' rule,
        // and the stand-in's goes with the trigger.
        for _ in 0..200 {
            runtime.step(&MechInput::default());
        }
        let published = runtime.pilots[0].attack_target;
        println!(
            "{rule:?} {scene}: first hit at tick {struck_at} on {mark:?}; 200 ticks later published {published:?}; {}",
            runtime.pilots[0].attack_marks.tally.describe()
        );
        // A shot still in flight may strike another and move it; nothing
        // takes it away.
        let now = runtime.pilots[0].attack_marks.struck;
        assert!(now.is_some(), "the mark stays");
        match rule {
            PlayerAttack::Struck => assert_eq!(published, now),
            PlayerAttack::Aimed => assert_eq!(published, None::<TargetHandle>),
        }
    }
}

/// The first AI actor of `group` still held in `state` after the opening,
/// with the scene stepped `ticks` idle.
fn held_member(runtime: &mut MissionRuntime, group: u8, state: i16, ticks: u32) -> usize {
    for _ in 0..ticks {
        runtime.step(&MechInput::default());
    }
    (0..runtime.ai.len())
        .find(|&index| runtime.ai[index].group == group && runtime.ai[index].state() == state)
        .unwrap_or_else(|| panic!("no actor of group {group} held in state {state}"))
}

/// **lut4scn1's ravine group woken by a touch or a hit** (R16's watch,
/// under both rules): group 1 (a Timber Wolf and two Hellbringers) is held
/// in state 11 by an `0x800` record until 100 s, which only its record or
/// the reactive acquisition releases. The player is set down 300 m from one
/// of them, facing it, in the opening's first seconds, and either walks
/// into it with his trigger held off (`ram`) or walks at it firing when his
/// torso is on it (`fire`). Both builds wake it either way; the stand-in
/// only when he fires with it under his reticle.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn lut4s_ravine_group_woken_by_a_touch_or_a_hit() {
    const HELD: i16 = 11;
    let bytes = archive();
    for fires in [false, true] {
        for rule in [PlayerAttack::Aimed, PlayerAttack::Struck] {
            let mut flight = flight(&bytes, "lut4scn1", stand_ins()).expect("assembles");
            let runtime = &mut flight.runtime;
            runtime.player_attack = rule;
            let index = held_member(runtime, 1, HELD, 400);
            let at = runtime.ai[index].mech.position;
            // 300 m due south of it, facing north at it.
            runtime.pilots[0].mech.position = mercs_sim::movement::Vector3 {
                z: at.z - 30_000.0,
                ..at
            };
            runtime.pilots[0].mech.heading_degrees = 0.0;
            let mut pilot = Charger::new();
            let (mut woke, mut touched, mut struck) = (None, None, None);
            let start = runtime.tick;
            for _ in 0..6_000 {
                let quarry = Some((index, distance_to(runtime, index)));
                let input =
                    pilot.input_at(runtime, quarry, fires, if fires { STAND_OFF } else { 0.0 });
                runtime.step(&input);
                let tally = runtime.pilots[0].attack_marks.tally;
                if touched.is_none() && tally.contact_ticks > 0 {
                    touched = Some(runtime.tick - start);
                }
                if struck.is_none() && tally.hits > 0 {
                    struck = Some(runtime.tick - start);
                }
                // Any of the three: the ram meets whichever stands in its way.
                if woke.is_none()
                    && let Some(member) = (0..runtime.ai.len()).find(|&i| {
                        runtime.ai[i].group == 1
                            && !runtime.ai[i].mech.destroyed
                            && runtime.ai[i].state() != HELD
                    })
                {
                    woke = Some((
                        member,
                        runtime.tick - start,
                        runtime.ai[member].state(),
                        runtime.ai[member].rules.targets.working,
                    ));
                }
                if woke.is_some() && (touched.is_some() || struck.is_some()) {
                    break;
                }
            }
            let handle = runtime.actor_handles[runtime.ai[index].actor_index];
            println!(
                "lut4 {} {rule:?}: walked at AI {index} ({handle:?}, order flags {:#06x}); woke {woke:?} (member, tick, state, its target); first contact {touched:?}, first hit {struck:?}; {:.0} units off; mark {:?}; {}",
                if fires { "fire" } else { "ram" },
                runtime.ai[index].order_flags,
                distance_to(runtime, index),
                runtime.pilots[0].attack_marks.struck,
                runtime.pilots[0].attack_marks.tally.describe()
            );
            for (other, actor) in runtime.ai.iter().enumerate() {
                if actor.group == 1 {
                    println!(
                        "  group 1 AI {other}: state {}, order flags {:#06x}, {:.0} units off",
                        actor.state(),
                        actor.order_flags,
                        distance_to(runtime, other)
                    );
                }
            }
            match (rule, fires) {
                (PlayerAttack::Struck, _) => {
                    assert!(woke.is_some(), "both builds wake it on a touch or a hit")
                }
                (PlayerAttack::Aimed, false) => {
                    assert!(touched.is_some(), "the ram reached it");
                    assert!(woke.is_none(), "the stand-in never counts a touch");
                }
                (PlayerAttack::Aimed, true) => {}
            }
        }
    }
}

/// **wol1's defender struck while it is on the helicopter** (R19r, beside
/// R16r's craft defence): the player stands at his start until a defender
/// goes for the rescue helicopter (`CraftDefence::Engaged`), then both
/// builds' mark is set on it, as his first hit on it leaves it, and the
/// scene runs on 20,000 ticks with him standing. Under both builds' rule it
/// turns on him on the next tick and never goes back to the helicopter
/// while the mark stands; under the stand-in (the control) the same mark is
/// not published and it stays on the helicopter. Prints the helicopter's
/// fate either way.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_struck_wol1_defender_leaves_the_helicopter_for_the_player() {
    use mercs_sim::craft_defence::CraftDefence;
    use mercs_sim::held_wake::HeldWake;
    use mercs_sim::sensors::ContactFlags;
    let bytes = archive();
    for rule in [PlayerAttack::Struck, PlayerAttack::Aimed] {
        let mut runtime = crate::held_wake::assembled(
            &bytes,
            "wol1scn1",
            HeldWake::Sighted,
            CraftDefence::Engaged,
        );
        runtime.player_attack = rule;
        let watch = runtime
            .craft_watch
            .clone()
            .expect("the helicopter is watched");
        let craft = watch.craft;
        let player = runtime.pilots[0]
            .actor_index
            .and_then(|i| runtime.actor_handles.get(i).copied().flatten())
            .expect("the player is registered");
        let on = |rt: &MissionRuntime, i: usize, h: TargetHandle| {
            let a = &rt.ai[i];
            (a.state() == 2 || a.state() == 3) && a.rules.targets.working == h.0
        };
        let mut defender = None;
        for _ in 0..30_000 {
            runtime.step(&MechInput::default());
            defender = (0..runtime.ai.len()).find(|&i| {
                watch.defenders.contains(&runtime.ai[i].group)
                    && !runtime.ai[i].mech.destroyed
                    && on(&runtime, i, craft)
            });
            if defender.is_some() {
                break;
            }
        }
        let i = defender.expect("a defender goes for the helicopter");
        let start = runtime.tick;
        let handle = runtime.actor_handles[runtime.ai[i].actor_index].expect("registered");
        runtime.pilots[0].attack_marks.struck = Some(handle);
        let (mut turned, mut back, mut lost) = (None, None, None);
        let (mut unmarked, mut died, mut on_him) = (None, None, 0u32);
        for _ in 0..20_000 {
            runtime.step(&MechInput::default());
            let t = runtime.tick - start;
            if turned.is_none() && on(&runtime, i, player) {
                turned = Some(t);
            }
            on_him += u32::from(on(&runtime, i, player));
            if unmarked.is_none() && runtime.pilots[0].attack_marks.struck != Some(handle) {
                unmarked = Some(t);
            }
            if died.is_none() && runtime.pilots[0].mech.destroyed {
                died = Some(t);
            }
            if turned.is_some() && back.is_none() && on(&runtime, i, craft) {
                back = Some(t);
            }
            if lost.is_none()
                && runtime
                    .world
                    .flags(craft)
                    .is_some_and(|f| f.contains(ContactFlags::DESTRUCTION_B))
            {
                lost = Some(t);
            }
        }
        println!(
            "wol1 {rule:?}: AI {i} (group {}) on the helicopter at tick {start}, marked; turned on the player after {turned:?} ticks, on him {on_him} ticks; the mark gone after {unmarked:?} (the player destroyed after {died:?}); back on the helicopter after {back:?}; now state {}, target {:#06x}, {:.0} units off him, destroyed {}; the helicopter destroyed after {lost:?}; mark {:?}",
            runtime.ai[i].group,
            runtime.ai[i].state(),
            runtime.ai[i].rules.targets.working,
            distance_to(&runtime, i),
            runtime.ai[i].mech.destroyed,
            runtime.pilots[0].attack_marks.struck
        );
        match rule {
            PlayerAttack::Struck => {
                assert!(turned.is_some_and(|t| t <= 2), "it turns on him at once");
                if let Some(b) = back {
                    assert!(
                        unmarked.is_some_and(|u| u <= b),
                        "and never goes back while the mark stands"
                    );
                }
            }
            PlayerAttack::Aimed => assert_eq!(turned, None, "the control: unpublished"),
        }
    }
}
