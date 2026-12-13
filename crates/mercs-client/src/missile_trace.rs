//! **`MERCS_MISSILE_TRACE=1`: every shot the player fires, from its launch to
//! its end**, a `--replay-check` and self-test instrument (the owner's three
//! LRM reports of checklist 23; the client's step observes it, and the
//! self-test prints it after its audio lines, `RULE` 104's evidence). Read
//! only; the simulation is not touched.
//!
//! Each step it compares the pool's live entries before and after: a shot
//! of the player's that appears is a launch (where it was first seen, the
//! player's place, the target it carries), and one that leaves is an end,
//! told by the step's impacts (`runtime.step_impacts`, by its pool entry):
//! an actor (its index, whether it was a wreck when struck), the ground
//! (on the relief or not), a scenery object (a relief tile or not), a
//! thrown part, or, with no impact, its expiry (the one end that raises no
//! terminal effect). A shot whose lock was dropped in flight (its target
//! dead, or passed under `RULE` 94) says on which tick, and what its
//! target was. `MERCS_MISSILE_TRACE_TYPES=<type>,...` keeps only those
//! weapon types (the launcher's record type, 618 an inner-sphere LRM).
//!
//! At the end a line per salvo (the shots launched within a few ticks of
//! one another) and a tally of how the shots ended.

use std::collections::{BTreeMap, HashMap};

use mercs_sim::mission_runtime::{MissionRuntime, SCENERY_TARGET_BASE, THROWN_PART_TARGET_BASE};
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::GROUND_TARGET;

/// One shot in flight, as last seen.
#[derive(Debug, Clone)]
struct Flying {
    born: i32,
    from: Vector3,
    player_at: Vector3,
    weapon_type: i32,
    target: Option<u32>,
    target_dead_at_launch: bool,
    lock_dropped: Option<(i32, u32, bool)>,
    at: Vector3,
    elapsed: i32,
    remaining: i32,
}

/// How a shot ended.
#[derive(Debug, Clone)]
enum End {
    Actor {
        index: Option<usize>,
        wreck: bool,
        arrival: bool,
    },
    /// The ground: on the relief or not, the height the shot was at
    /// before its last move, what the ground test asks there under the
    /// flight's `RULE` 104 (the support's banded query; under the relief
    /// rule, the relief where nothing is in band) and the highest surface
    /// under it.
    Ground {
        relief: bool,
        shot_y: f32,
        support: f32,
        below: f32,
    },
    Scenery {
        index: usize,
        relief: bool,
    },
    Part,
    /// An anti-missile system shot it down (`RULE` 112).
    ShotDown,
    Expired,
    Vanished,
}

impl End {
    fn kind(&self) -> String {
        match self {
            Self::Actor {
                arrival: true,
                wreck,
                ..
            } => {
                format!("arrival{}", if *wreck { " (wreck)" } else { "" })
            }
            Self::Actor { wreck, .. } => format!("actor{}", if *wreck { " (wreck)" } else { "" }),
            Self::Ground { relief: true, .. } => "ground (relief)".into(),
            Self::Ground { relief: false, .. } => "ground".into(),
            Self::Scenery { relief: true, .. } => "scenery (relief tile)".into(),
            Self::Scenery { .. } => "scenery".into(),
            Self::Part => "thrown part".into(),
            Self::ShotDown => "shot down".into(),
            Self::Expired => "expired".into(),
            Self::Vanished => "vanished".into(),
        }
    }
}

/// One shot's whole life.
#[derive(Debug, Clone)]
struct Life {
    shot: Flying,
    ended: i32,
    end: End,
    end_at: Vector3,
    end_target: u32,
    /// For an impact: its terminal effect's card, drawn or not, with the
    /// live cards of its index within the crowd's 5 m, of its index in
    /// all, and the slots bound to it.
    card: Option<Card>,
}

/// What an impact's terminal effect came to.
#[derive(Debug, Clone, Copy)]
struct Card {
    index: usize,
    drawn: bool,
    crowd: usize,
    live: usize,
    bound: usize,
}

/// The card an impact raised, read after the step: a live effect of its
/// index at the impact's point, a tick old at most.
fn card_of(runtime: &MissionRuntime, impact: &mercs_sim::projectiles::Impact) -> Option<Card> {
    if impact.impact_effect < 0 {
        return None;
    }
    let index = (impact.impact_effect & 0xFF) as usize;
    let effects = &runtime.effects;
    let of_index = || effects.live().filter(move |e| e.index == index);
    let drawn =
        of_index().any(|e| distance(e.position, impact.position) < 1.0 && e.elapsed_ticks() <= 1);
    Some(Card {
        index,
        drawn,
        crowd: of_index()
            .filter(|e| distance(e.position, impact.position) < mercs_sim::effects::CROWD_RADIUS)
            .count(),
        live: of_index().count(),
        bound: effects.bound_slots(index),
    })
}

/// The trace.
#[derive(Debug, Default)]
pub struct Trace {
    types: Option<Vec<i32>>,
    flying: HashMap<usize, Flying>,
    lives: Vec<Life>,
    /// The world ids of the actors dead before this step.
    dead: Vec<u32>,
    /// Each actor's death: the tick, its world id, its actor index.
    deaths: Vec<(i32, u32, usize)>,
}

fn distance(a: Vector3, b: Vector3) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

fn player_source(runtime: &MissionRuntime) -> Option<u32> {
    let index = runtime.pilots.first()?.actor_index?;
    runtime
        .actor_handles
        .get(index)
        .copied()
        .flatten()
        .map(|handle| u32::from(handle.0))
}

/// The actor index behind a world id, and whether it is a wreck.
fn actor_of(runtime: &MissionRuntime, id: u32) -> (Option<usize>, bool) {
    let index = runtime
        .actor_handles
        .iter()
        .position(|h| h.is_some_and(|h| u32::from(h.0) == id));
    let wreck = index.is_some_and(|index| {
        runtime
            .pilots
            .iter()
            .filter(|p| p.actor_index == Some(index))
            .map(|p| p.mech.destroyed)
            .chain(
                runtime
                    .ai
                    .iter()
                    .filter(|a| a.actor_index == index)
                    .map(|a| a.mech.destroyed),
            )
            .any(|d| d)
    });
    (index, wreck)
}

/// What an impact says of a shot's end.
fn end_of(
    runtime: &MissionRuntime,
    impact: &mercs_sim::projectiles::Impact,
    dead: &[u32],
    shot_y: f32,
) -> End {
    if impact.shot_down {
        return End::ShotDown;
    }
    if impact.target == GROUND_TARGET {
        let (x, z) = (impact.position.x, impact.position.z);
        End::Ground {
            relief: runtime.relief_under(impact.position),
            shot_y,
            support: runtime
                .support
                .shot_ground_at(x, z, shot_y, runtime.shot_ground),
            below: runtime.support.height_below(x, z, shot_y),
        }
    } else if impact.target >= THROWN_PART_TARGET_BASE {
        End::Part
    } else if impact.target >= SCENERY_TARGET_BASE {
        let index = (impact.target - SCENERY_TARGET_BASE) as usize;
        End::Scenery {
            index,
            relief: runtime.relief.as_ref().is_some_and(|r| r.is_relief(index)),
        }
    } else {
        let (index, _) = actor_of(runtime, impact.target);
        End::Actor {
            index,
            wreck: dead.contains(&impact.target),
            arrival: impact.arrival,
        }
    }
}

impl Trace {
    /// The trace, if `MERCS_MISSILE_TRACE=1`.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        if !std::env::var("MERCS_MISSILE_TRACE").is_ok_and(|v| v.trim() == "1") {
            return None;
        }
        let types = std::env::var("MERCS_MISSILE_TRACE_TYPES").ok().map(|v| {
            v.split(',')
                .filter_map(|t| t.trim().parse().ok())
                .collect::<Vec<i32>>()
        });
        Some(Self {
            types,
            ..Self::default()
        })
    }

    fn wanted(&self, weapon_type: i32) -> bool {
        self.types.as_ref().is_none_or(|t| t.contains(&weapon_type))
    }

    /// After a step: what launched, what moved, what ended.
    pub fn observe(&mut self, runtime: &MissionRuntime) {
        let Some(player) = player_source(runtime) else {
            return;
        };
        let tick = runtime.tick;
        let player_at = runtime
            .pilots
            .first()
            .map_or(Vector3::default(), |p| p.mech.position);
        let live: HashMap<usize, &mercs_sim::projectiles::Projectile> =
            runtime.projectiles.live_entries().collect();
        // The ends: a tracked entry struck this step, gone, or replaced by a
        // younger shot.
        let tracked: Vec<usize> = self.flying.keys().copied().collect();
        let mut ended_here = Vec::new();
        for entry in tracked {
            let shot = &self.flying[&entry];
            let impact = runtime.step_impacts.iter().find(|i| i.entry == entry);
            let same = live
                .get(&entry)
                .is_some_and(|p| p.elapsed_ticks > shot.elapsed && p.source == player);
            if impact.is_none() && same {
                continue;
            }
            let shot = self.flying.remove(&entry).unwrap_or_else(|| unreachable!());
            let (end, end_at, end_target, card) = match impact {
                Some(impact) => {
                    ended_here.push(entry);
                    (
                        end_of(runtime, impact, &self.dead, shot.at.y),
                        impact.position,
                        impact.target,
                        card_of(runtime, impact),
                    )
                }
                None if shot.remaining <= 1 => (End::Expired, shot.at, 0, None),
                None => (End::Vanished, shot.at, 0, None),
            };
            self.lives.push(Life {
                shot,
                ended: tick,
                end,
                end_at,
                end_target,
                card,
            });
        }
        // The launches, and the flights of those still up.
        for (&entry, p) in &live {
            if p.source != player || !self.wanted(p.weapon_type) {
                continue;
            }
            if let Some(shot) = self.flying.get_mut(&entry) {
                if shot.lock_dropped.is_none() && shot.target.is_some() && p.target.is_none() {
                    let was = shot.target.unwrap_or_default();
                    let (_, dead) = actor_of(runtime, was);
                    shot.lock_dropped = Some((tick, was, dead));
                }
                shot.at = p.position;
                shot.elapsed = p.elapsed_ticks;
                shot.remaining = p.remaining_ticks;
                continue;
            }
            let target_dead_at_launch = p.target.is_some_and(|t| actor_of(runtime, t).1);
            self.flying.insert(
                entry,
                Flying {
                    born: tick,
                    from: p.position,
                    player_at,
                    weapon_type: p.weapon_type,
                    target: p.target,
                    target_dead_at_launch,
                    lock_dropped: None,
                    at: p.position,
                    elapsed: p.elapsed_ticks,
                    remaining: p.remaining_ticks,
                },
            );
        }
        // A shot fired and struck within the one step: an impact of the
        // player's whose entry was not being followed.
        for impact in &runtime.step_impacts {
            if impact.source != player
                || !self.wanted(impact.weapon_type)
                || ended_here.contains(&impact.entry)
            {
                continue;
            }
            let end = end_of(runtime, impact, &self.dead, impact.position.y - 1.0);
            self.lives.push(Life {
                shot: Flying {
                    born: tick,
                    from: impact.position,
                    player_at,
                    weapon_type: impact.weapon_type,
                    target: None,
                    target_dead_at_launch: false,
                    lock_dropped: None,
                    at: impact.position,
                    elapsed: 0,
                    remaining: 0,
                },
                ended: tick,
                end,
                end_at: impact.position,
                end_target: impact.target,
                card: card_of(runtime, impact),
            });
        }
        // The deaths this step, for the next one's ends.
        for (index, handle) in runtime.actor_handles.iter().enumerate() {
            let Some(handle) = handle else { continue };
            let id = u32::from(handle.0);
            if !self.dead.contains(&id) && actor_of(runtime, id).1 {
                self.dead.push(id);
                self.deaths.push((tick, id, index));
            }
        }
    }

    /// The report: a line per shot, a line per salvo, the tally.
    #[must_use]
    pub fn report(&self, runtime: &MissionRuntime, names: &[String]) -> Vec<String> {
        let mut lines = Vec::new();
        let mut lives = self.lives.clone();
        lives.sort_by_key(|l| (l.shot.born, l.ended));
        let v = |p: Vector3| format!("({:.0},{:.0},{:.0})", p.x, p.y, p.z);
        lines.push(format!(
            "missile trace: the ground test under {:?} (RULE 104; MERCS_SHOT_GROUND=plane for both builds' plane)",
            runtime.shot_ground
        ));
        for (tick, id, index) in &self.deaths {
            lines.push(format!(
                "missile trace: death t{tick} id {id} actor {index} {}",
                names.get(*index).map_or("?", String::as_str)
            ));
        }
        for life in &lives {
            let s = &life.shot;
            let detail = match &life.end {
                End::Actor { index, .. } => format!(
                    " actor {index:?} {} id {}",
                    index.and_then(|i| names.get(i)).map_or("?", String::as_str),
                    life.end_target
                ),
                End::Ground {
                    shot_y,
                    support,
                    below,
                    ..
                } => format!(
                    " (the shot at y {shot_y:.0}; the ground test's support {support:.0}, the surface under it {below:.0}, {:.0} below the shot)",
                    shot_y - below
                ),
                End::Scenery { index, .. } => {
                    let t = runtime.scenery.get(*index);
                    format!(
                        " scenery {index} box {}..{}",
                        t.map_or(String::new(), |t| v(t.min)),
                        t.map_or(String::new(), |t| v(t.max))
                    )
                }
                _ => String::new(),
            };
            let lock = match s.lock_dropped {
                Some((at, was, dead)) => format!(
                    " lock dropped t{at} (+{}) on {was}{}",
                    at - s.born,
                    if dead { " (dead)" } else { " (passed)" }
                ),
                None => String::new(),
            };
            let card = match life.card {
                Some(c) => format!(
                    "; card {} {} (crowd {} within 5 m, {} live of {} bound)",
                    c.index,
                    if c.drawn { "drawn" } else { "NOT drawn" },
                    c.crowd,
                    c.live,
                    c.bound
                ),
                None => String::new(),
            };
            lines.push(format!(
                "missile trace: type {} born t{} at {} player {} target {:?}{} | ended t{} (+{}) {} at {} flew {:.0} from launch{}{}{}",
                s.weapon_type,
                s.born,
                v(s.from),
                v(s.player_at),
                s.target,
                if s.target_dead_at_launch { " (dead at launch)" } else { "" },
                life.ended,
                life.ended - s.born,
                life.end.kind(),
                v(life.end_at),
                distance(s.from, life.end_at),
                detail,
                lock,
                card,
            ));
        }
        // Salvos: launches of one type within 30 ticks of the first.
        let mut salvos: Vec<Vec<&Life>> = Vec::new();
        for life in &lives {
            match salvos.last_mut() {
                Some(salvo)
                    if salvo[0].shot.weapon_type == life.shot.weapon_type
                        && life.shot.born - salvo[0].shot.born <= 30 =>
                {
                    salvo.push(life);
                }
                _ => salvos.push(vec![life]),
            }
        }
        let mut tally: BTreeMap<(i32, String), usize> = BTreeMap::new();
        for salvo in &salvos {
            let mut ends: BTreeMap<String, usize> = BTreeMap::new();
            for life in salvo {
                *ends.entry(life.end.kind()).or_default() += 1;
                *tally
                    .entry((life.shot.weapon_type, life.end.kind()))
                    .or_default() += 1;
                if let Some(card) = life.card {
                    let drawn = if card.drawn {
                        "card drawn"
                    } else {
                        "card NOT drawn"
                    };
                    *tally
                        .entry((life.shot.weapon_type, drawn.to_string()))
                        .or_default() += 1;
                }
            }
            let near = salvo
                .iter()
                .filter(|l| distance(l.shot.from, l.end_at) < 2_000.0)
                .count();
            let first = salvo[0];
            let cards = salvo.iter().filter(|l| l.card.is_some()).count();
            let drawn = salvo
                .iter()
                .filter(|l| l.card.is_some_and(|c| c.drawn))
                .count();
            lines.push(format!(
                "missile salvo: type {} t{} {} shots from {} target {:?}: {:?}; {} ended within 20 m of launch; {} of {} impacts drew a card",
                first.shot.weapon_type,
                first.shot.born,
                salvo.len(),
                v(first.shot.player_at),
                first.shot.target,
                ends,
                near,
                drawn,
                cards,
            ));
        }
        for ((weapon_type, kind), count) in tally {
            lines.push(format!("missile tally: type {weapon_type} {kind}: {count}"));
        }
        lines
    }
}
