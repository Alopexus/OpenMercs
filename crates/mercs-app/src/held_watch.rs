//! **A built mission flown by a script, its held and defending groups
//! watched** (wave 5, stage 12's R16: lut4scn1's ravine group, which both
//! builds leave asleep for 100 seconds; wol1scn1's defenders and the rescue
//! helicopter).
//!
//! [`watch`] flies a runtime with the player kept whole under a [`Pilot`],
//! and reports, for the AI groups asked for, each actor's state, working
//! target, reactor and contact flags on every change, the tick its dormant
//! bit clears, its reactor first runs and it first fires, each with the
//! player's distance then, and the first static the caller names (wol1's
//! helicopter) with its hit points and flags. It reads the simulation and
//! moves the player; it changes no rule. R16r adds a lancemate holding a
//! point ([`Pilot::StandsWithLancemate`]), a player who answers a defender
//! on the helicopter ([`Pilot::Answers`]), and what each defender did about
//! the helicopter while it engaged something else.

use mercs_maths::Maths;
use mercs_sim::ai::TargetHandle;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::sensors::ContactFlags;

/// How the player moves in a watched flight.
#[derive(Debug, Clone, PartialEq)]
pub enum Pilot {
    /// He stands at his start.
    Stands,
    /// He walks from his start toward `to` at `pace` units a tick, from
    /// tick `from`, and stops `short` units from it.
    Walks {
        to: Vector3,
        pace: f32,
        from: i32,
        short: f32,
    },
    /// **He defends**: from tick `from` he walks at `pace` to each stand of
    /// `hills` in order, to `short` from it, and destroys each AI actor the
    /// hill names once it has been inside `reach` of him for `after` ticks
    /// (the fight, crudely); he moves on once the hill's actors are dead.
    Defends {
        hills: Vec<(Vector3, Vec<usize>)>,
        pace: f32,
        from: i32,
        short: f32,
        reach: f32,
        after: i32,
    },
    /// **He stands, and a lancemate holds a point** (R16r): AI actor
    /// `lancemate`, seated in his lance by [`seat_lancemate`], is put back
    /// at `at` and kept whole every tick, a hostile the watched groups sight
    /// without him.
    StandsWithLancemate { lancemate: usize, at: Vector3 },
    /// **He answers the craft** (R16r): he stands until a watched actor is
    /// in `target` or `attack` on the watched static, then walks at `pace`
    /// straight at that actor, wherever it goes, to `short` from it.
    Answers { pace: f32, short: f32 },
}

/// **Seat AI actor `index` in the player's lance at `at`** (R16r), as
/// `MERCS_LANCE` seats one: the player's group, player-aligned in the world
/// (which is what the acquisition reads), holding fire.
pub fn seat_lancemate(runtime: &mut MissionRuntime, index: usize, at: Vector3) {
    let group = runtime.pilots[0].group;
    runtime.ai[index].group = group;
    runtime.ai[index].formation_slot = 1;
    runtime.ai[index].engage_at_will = false;
    hold_at(runtime, index, at);
    if let Some(handle) = runtime
        .actor_handles
        .get(runtime.ai[index].actor_index)
        .copied()
        .flatten()
        && let Some(actor) = runtime.world.actors.get_mut(i32::from(handle.slot()))
    {
        actor.group = u32::from(group);
        actor.allegiance = Some(mercs_sim::ai::ActorAllegiance::PlayerAligned);
    }
}

/// **A lancemate for wol1's Nav Alpha** (R16r): the heaviest actor of no
/// group in `keep` (the defenders and the charges' groups), and a point
/// 250 m from the middle of `group`'s actors toward the player's start, so
/// inside both of Alpha's pair's 400 m and outside the player's reach of
/// them.
#[must_use]
pub fn lancemate_for(runtime: &MissionRuntime, group: u8, keep: &[u8]) -> Option<(usize, Vector3)> {
    let members: Vec<Vector3> = runtime
        .ai
        .iter()
        .filter(|a| a.group == group)
        .map(|a| a.mech.position)
        .collect();
    if members.is_empty() {
        return None;
    }
    let n = members.len() as f32;
    let middle = Vector3 {
        x: members.iter().map(|p| p.x).sum::<f32>() / n,
        y: 0.0,
        z: members.iter().map(|p| p.z).sum::<f32>() / n,
    };
    let start = runtime.pilots[0].mech.position;
    let length = horizontal(middle, start);
    let at = Vector3 {
        x: middle.x + (start.x - middle.x) / length * 25_000.0,
        y: 0.0,
        z: middle.z + (start.z - middle.z) / length * 25_000.0,
    };
    let index = (0..runtime.ai.len())
        .filter(|&i| {
            let group = runtime.ai[i].group;
            group != runtime.pilots[0].group
                && !keep.contains(&group)
                && !runtime.ai[i].mech.destroyed
        })
        .max_by_key(|&i| (runtime.ai[i].mech.spec.tonnage, std::cmp::Reverse(i)))?;
    Some((index, at))
}

/// Put AI actor `index` at `at`, on the support under it, standing still.
fn hold_at(runtime: &mut MissionRuntime, index: usize, at: Vector3) {
    let y = runtime.support.height_below(at.x, at.z, at.y + 100_000.0);
    let mech = &mut runtime.ai[index].mech;
    mech.position = Vector3 {
        x: at.x,
        y,
        z: at.z,
    };
    mech.integrated_position = mech.position;
    mech.motion_x.velocity = 0.0;
    mech.motion_z.velocity = 0.0;
}

/// Whether an AI state engages its working target (`target` or `attack`).
fn engaging(state: i16) -> bool {
    state == mercs_sim::ai::AiState::Target as i16 || state == mercs_sim::ai::AiState::Attack as i16
}

/// What one watched actor did, each tick with the player's distance then.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Watched {
    pub index: usize,
    pub group: u8,
    pub woke: Option<(i32, f32)>,
    pub running: Option<(i32, f32)>,
    pub fired: Option<(i32, f32)>,
    /// The first tick its working target was the watched static.
    pub on_static: Option<i32>,
    pub destroyed: Option<i32>,
    /// The ticks it went from `target` or `attack` on something else
    /// straight to the watched static (R16r: never, the static being the
    /// lowest priority).
    pub switched_to_static: Vec<i32>,
    /// The nearest the static came to it (horizontally) while it was in
    /// `target` or `attack` on something else.
    pub nearest_static_engaged: Option<f32>,
    /// The first tick, after it was on the static, that it was in `target`
    /// or `attack` on something else: the tick, the player's distance then
    /// and its working target.
    pub left_static: Option<(i32, f32, u16)>,
}

/// What the watched static did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StaticSeen {
    /// Its hit points at the start and the end.
    pub hit_points: (i32, i32),
    /// The tick it first lost a hit point, and the tick it was destroyed.
    pub first_hit: Option<i32>,
    pub destroyed: Option<i32>,
}

/// The whole report.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seen {
    pub actors: Vec<Watched>,
    pub craft: Option<StaticSeen>,
    /// The tick the mission ended, if it did.
    pub ended: Option<i32>,
    /// Under [`Pilot::Answers`]: the actor he walked at, the tick he set out,
    /// and the first tick he was inside its `-2` sighting range (the range
    /// a `target` state's sighting carries).
    pub answered: Option<(usize, i32, Option<i32>)>,
    /// Every line printed, for a caller that keeps a log.
    pub lines: Vec<String>,
}

/// The horizontal distance.
#[must_use]
pub fn horizontal(a: Vector3, b: Vector3) -> f32 {
    ((a.x - b.x).squared() + (a.z - b.z).squared()).sqrt()
}

/// Put the player at `at`, on the support under it.
pub fn set_player_at(runtime: &mut MissionRuntime, at: Vector3) {
    let y = runtime.support.height_below(at.x, at.z, at.y + 100_000.0);
    runtime.pilots[0].mech.position = Vector3 {
        x: at.x,
        y,
        z: at.z,
    };
    runtime.pilots[0].mech.integrated_position = runtime.pilots[0].mech.position;
    runtime.pilots[0].mech.motion_x.velocity = 0.0;
    runtime.pilots[0].mech.motion_z.velocity = 0.0;
}

fn flags_of(runtime: &MissionRuntime, i: usize) -> ContactFlags {
    runtime
        .actor_handles
        .get(runtime.ai[i].actor_index)
        .copied()
        .flatten()
        .and_then(|h| runtime.world.flags(h))
        .unwrap_or(ContactFlags::NONE)
}

fn points_of(runtime: &MissionRuntime, handle: TargetHandle) -> Option<i32> {
    runtime
        .world
        .statics
        .get(i32::from(handle.slot()))
        .map(|o| o.hit_points)
}

/// **Fly `runtime` for `ticks` under `pilot`**, watching `groups` and the
/// static `craft`; `period` is how often an unchanged actor is reported.
pub fn watch(
    runtime: &mut MissionRuntime,
    label: &str,
    groups: &[u8],
    craft: Option<TargetHandle>,
    pilot: &Pilot,
    ticks: i32,
    period: i32,
) -> Seen {
    let mut seen = Seen::default();
    let say = |seen: &mut Seen, line: String| {
        println!("{line}");
        seen.lines.push(line);
    };
    let whole = runtime.pilots[0].mech.sections;
    let input = MechInput::default();
    let indices: Vec<usize> = (0..runtime.ai.len())
        .filter(|i| groups.contains(&runtime.ai[*i].group))
        .collect();
    seen.actors = indices
        .iter()
        .map(|&index| Watched {
            index,
            group: runtime.ai[index].group,
            ..Watched::default()
        })
        .collect();
    if let Some(handle) = craft {
        let points = points_of(runtime, handle).unwrap_or(0);
        seen.craft = Some(StaticSeen {
            hit_points: (points, points),
            ..StaticSeen::default()
        });
    }
    let mut last: Vec<Option<(i16, u16, i32, u16)>> = vec![None; indices.len()];
    let mut craft_last: Option<(Option<i32>, Option<ContactFlags>)> = None;
    let mut near: Vec<i32> = vec![0; runtime.ai.len()];
    let start = runtime.tick;
    let mut walked = runtime.pilots[0].mech.position;
    let lancemate_whole = match pilot {
        Pilot::StandsWithLancemate { lancemate, .. } => {
            Some((*lancemate, runtime.ai[*lancemate].mech.sections))
        }
        _ => None,
    };
    while runtime.tick - start < ticks {
        let tick = runtime.tick - start;
        let toward = match pilot {
            Pilot::Stands => None,
            Pilot::Walks {
                to,
                pace,
                from,
                short,
            } => (tick >= *from).then_some((*to, *pace, *short)),
            Pilot::Defends {
                hills,
                pace,
                from,
                short,
                reach,
                after,
            } => {
                let hill = hills
                    .iter()
                    .find(|(_, ais)| ais.iter().any(|&i| !runtime.ai[i].mech.destroyed));
                if let Some((_, ais)) = hill {
                    for &i in ais {
                        if runtime.ai[i].mech.destroyed {
                            continue;
                        }
                        if horizontal(runtime.ai[i].mech.position, runtime.pilots[0].mech.position)
                            < *reach
                        {
                            near[i] += 1;
                        }
                        if near[i] >= *after {
                            let centre =
                                mercs_sim::damage::BodyLocation::CenterTorso.section_index();
                            runtime.ai[i].mech.sections[centre].internal = 0.0;
                            say(
                                &mut seen,
                                format!(
                                    "{label}: tick {tick:>6} the player destroys AI {i} (group {})",
                                    runtime.ai[i].group
                                ),
                            );
                            near[i] = i32::MIN / 2;
                        }
                    }
                }
                (tick >= *from)
                    .then_some(())
                    .and(hill.map(|(at, _)| (*at, *pace, *short)))
            }
            Pilot::StandsWithLancemate { lancemate, at } => {
                hold_at(runtime, *lancemate, *at);
                None
            }
            Pilot::Answers { pace, short } => {
                if seen.answered.is_none()
                    && let Some(&i) = indices.iter().find(|&&i| {
                        let actor = &runtime.ai[i];
                        engaging(actor.rules.state)
                            && craft.is_some_and(|h| h.0 == actor.rules.targets.working)
                    })
                {
                    seen.answered = Some((i, tick, None));
                    say(
                        &mut seen,
                        format!(
                            "{label}: tick {tick:>6} the player sets out for AI {i} (group {}), on the craft",
                            runtime.ai[i].group
                        ),
                    );
                }
                seen.answered
                    .map(|(i, _, _)| (runtime.ai[i].mech.position, *pace, *short))
            }
        };
        if let Some((to, pace, short)) = toward {
            let left = horizontal(walked, to);
            if left > short {
                let step = pace.min(left - short);
                walked = Vector3 {
                    x: walked.x + (to.x - walked.x) / left * step,
                    y: walked.y,
                    z: walked.z + (to.z - walked.z) / left * step,
                };
                set_player_at(runtime, walked);
            }
        }
        runtime.step(&input);
        runtime.pilots[0].mech.sections = whole;
        if let Some((i, sections)) = lancemate_whole {
            runtime.ai[i].mech.sections = sections;
        }
        let tick = runtime.tick - start;
        let player = runtime.pilots[0].mech.position;
        let craft_at = craft.and_then(|h| runtime.world.position(h));
        for (n, &i) in indices.iter().enumerate() {
            let actor = &runtime.ai[i];
            let flags = flags_of(runtime, i);
            let now = (
                actor.rules.state,
                actor.rules.targets.working,
                actor.mech.power.state,
                flags.0,
            );
            let distance = horizontal(actor.mech.position, player);
            if let Some((a, _, inside)) = seen.answered.as_mut()
                && *a == i
                && inside.is_none()
                && distance < actor.config.ranges().configured_a as f32
            {
                *inside = Some(tick);
            }
            let w = &mut seen.actors[n];
            if w.woke.is_none()
                && last[n].is_some_and(|(_, _, _, f)| f & 0x10 != 0)
                && flags.0 & 0x10 == 0
            {
                w.woke = Some((tick, distance));
            }
            if w.woke.is_some() && w.running.is_none() && actor.mech.power.running() {
                w.running = Some((tick, distance));
            }
            if w.fired.is_none()
                && (actor.input.fire || actor.input.fire_all || actor.input.fire_group.is_some())
            {
                w.fired = Some((tick, distance));
            }
            if w.on_static.is_none() && craft.is_some_and(|h| h.0 == actor.rules.targets.working) {
                w.on_static = Some(tick);
            }
            if let Some(handle) = craft {
                let on = |state: i16, target: u16| engaging(state) && target == handle.0;
                let elsewhere = |state: i16, target: u16| engaging(state) && target != handle.0;
                if last[n].is_some_and(|(s, t, _, _)| elsewhere(s, t)) && on(now.0, now.1) {
                    w.switched_to_static.push(tick);
                }
                if elsewhere(now.0, now.1)
                    && let Some(at) = craft_at
                {
                    let d = horizontal(actor.mech.position, at);
                    w.nearest_static_engaged =
                        Some(w.nearest_static_engaged.map_or(d, |near| near.min(d)));
                }
                if w.on_static.is_some() && w.left_static.is_none() && elsewhere(now.0, now.1) {
                    w.left_static = Some((tick, distance, now.1));
                }
            }
            if w.destroyed.is_none() && actor.mech.destroyed {
                w.destroyed = Some(tick);
            }
            let changed = last[n].is_none_or(|(s, t, p, f)| {
                s != now.0 || t != now.1 || p != now.2 || (f ^ now.3) & 0x2016 != 0
            });
            if changed || tick % period == 0 {
                let to_craft = craft_at.map_or(-1.0, |p| horizontal(actor.mech.position, p));
                let line = format!(
                    "{label}: tick {tick:>6} AI {i} (group {}) state {:>2} target {:#06x} power {} flags {:#06x} at ({:.0}, {:.0}, {:.0}) {:.0} from the player, {:.0} from the craft{}",
                    actor.group,
                    now.0,
                    now.1,
                    now.2,
                    now.3,
                    actor.mech.position.x,
                    actor.mech.position.y,
                    actor.mech.position.z,
                    distance,
                    to_craft,
                    if changed { "" } else { " (period)" }
                );
                say(&mut seen, line);
            }
            last[n] = Some(now);
        }
        if let Some(handle) = craft {
            let points = points_of(runtime, handle);
            let flags = runtime.world.flags(handle);
            if let Some(c) = seen.craft.as_mut() {
                let p = points.unwrap_or(0);
                if c.first_hit.is_none() && p < c.hit_points.0 {
                    c.first_hit = Some(tick);
                }
                if c.destroyed.is_none()
                    && flags.is_some_and(|f| f.contains(ContactFlags::DESTRUCTION_B))
                {
                    c.destroyed = Some(tick);
                }
                c.hit_points.1 = p;
            }
            if craft_last != Some((points, flags)) || tick % period == 0 {
                let line = format!(
                    "{label}: tick {tick:>6} craft {:#06x} hit points {points:?} flags {:?} at {:?}, {:.0} from the player",
                    handle.0,
                    flags.map(|f| f.0),
                    craft_at.map(|p| (p.x as i32, p.y as i32, p.z as i32)),
                    craft_at.map_or(-1.0, |p| horizontal(p, player))
                );
                say(&mut seen, line);
                craft_last = Some((points, flags));
            }
        }
        if seen.ended.is_none() && runtime.mission_over() {
            seen.ended = Some(tick);
            say(
                &mut seen,
                format!("{label}: tick {tick:>6} the mission is over"),
            );
            break;
        }
    }
    for w in seen.actors.clone() {
        say(&mut seen, format!("{label}: {w:?}"));
    }
    if let Some(c) = seen.craft.clone() {
        say(&mut seen, format!("{label}: craft {c:?}"));
    }
    if let Some((i, out, inside)) = seen.answered {
        say(
            &mut seen,
            format!(
                "{label}: the player set out for AI {i} at tick {out}, inside its range at {inside:?}"
            ),
        );
    }
    seen
}

/// **wol1's three hills for a defending pilot**: each defender group's
/// actors, standing where the group's first actor stands.
#[must_use]
pub fn hills_of(runtime: &MissionRuntime, groups: &[u8]) -> Vec<(Vector3, Vec<usize>)> {
    groups
        .iter()
        .filter_map(|&g| {
            let ais: Vec<usize> = (0..runtime.ai.len())
                .filter(|&i| runtime.ai[i].group == g)
                .collect();
            let at = runtime.ai.get(*ais.first()?)?.mech.position;
            Some((at, ais))
        })
        .collect()
}

/// **The lancemate script's verdict** (R16r, a test's assertions): Alpha's pair on the lancemate, the
/// helicopter inside their range then, and neither turning to it.
pub fn lowest_priority_with_a_lancemate(runtime: &MissionRuntime, seen: &Seen, label: &str) {
    for actor in seen.actors.iter().filter(|a| a.group == 1) {
        let range = runtime.ai[actor.index].config.ranges().configured_a as f32;
        println!(
            "{label} lancemate: AI {} on the helicopter {:?}, switched to it {:?}, it came within {:?} of it while it engaged the lancemate (range {range})",
            actor.index, actor.on_static, actor.switched_to_static, actor.nearest_static_engaged
        );
        assert!(
            actor.switched_to_static.is_empty() && actor.on_static.is_none(),
            "{label}: engaging the lancemate, never the helicopter: {actor:?}"
        );
        assert!(
            actor.nearest_static_engaged.is_some_and(|d| d < range),
            "{label}: the helicopter came inside its range while it engaged: {actor:?}"
        );
    }
}

/// **The arrival script's verdict** (R16r, a test's assertions): the defender he walked at turns on him as
/// he comes inside its range, and nobody turns back to the helicopter.
pub fn lowest_priority_on_arrival(runtime: &MissionRuntime, seen: &Seen, label: &str) {
    let (index, out, inside) = seen.answered.expect("a defender went for the helicopter");
    let inside = inside.expect("he came inside its range");
    let actor = seen
        .actors
        .iter()
        .find(|a| a.index == index)
        .expect("the defender he walked at");
    println!(
        "{label} arrives: AI {index} (group {}) on the helicopter at {:?}, he set out at {out}, inside its range at {inside}, it left the helicopter at {:?} (range {})",
        actor.group,
        actor.on_static,
        actor.left_static,
        runtime.ai[index].config.ranges().configured_a
    );
    let (turned, _, target) = actor.left_static.expect("it turns from the helicopter");
    assert!(
        turned - inside <= 2,
        "{label}: it turns as he comes inside its range: {turned} against {inside}"
    );
    assert_eq!(
        mercs_sim::ai::TargetHandle(target).family(),
        Some(mercs_sim::ai::TargetFamily::Actor),
        "{label}: on him"
    );
    for actor in &seen.actors {
        assert!(
            actor.switched_to_static.is_empty(),
            "{label}: none turns back to the helicopter: {actor:?}"
        );
    }
}
