//! **When the player counts as attacking an actor** (wave 5's R19; `RULE`
//! version 71 and ADR 0099, placeholders; the owner, told both builds count
//! the player as attacking a Mech when his shot hits it or he touches it,
//! asked whether to build the original's rule: "Yes.").
//!
//! **A recovery, in both presets.** The reactive acquisition an AI actor runs
//! before its transition pass (16-bit `0x10008A55`, 8-bit `0x100057D0`) turns
//! it to `target` against the first actor in the object table
//! (`0x1025F2E0`, 8-bit `0x10195BA0`) that is in `attack` state (`+0x176`
//! is 3) with this actor as its **persistent** target (`+0x17A` is its index
//! with `0x200`), carries neither lifecycle bit (`+0x14 & 6`) and is on
//! another side (`0x1002A83A`), through `0x1000A058` (8-bit `0x10006BE0`).
//! The peer claim of the reactive search (`0x100098FF`) reads the same two
//! fields. The player's object never runs a transition pass, so nothing
//! puts it in `attack` but one function, both builds' **attacker mark**,
//! 16-bit `0x1000B392(actor, target)` and 8-bit `0x100079F0`: it returns at
//! once unless `actor` is the local player (`[0x100AEA48]`, 8-bit
//! `[0x1008B9D0]`) or the session is networked, logs `"Mech %d has attacked
//! mech %d"` when the mark is new, and writes `+0x17A = target | 0x200` and
//! `+0x176 = 3` (16-bit `0x1000B415`-`0x1000B428`, 8-bit
//! `0x10007A61`-`0x10007A70`). It has exactly two callers in each build:
//!
//! - **the hit**: the projectile update (16-bit `0x10010F40`, the call at
//!   `0x10011638`; 8-bit at `0x1000BFF7`) marks the shot's owner (`+0x50`)
//!   as attacking the actor it struck, on every direct hit on an actor's
//!   node (the hit node's `0x100`), after the damage dispatcher and whether
//!   the dispatcher took the damage or not, whatever the struck actor's
//!   side. A seeker's arrival names the chassis's top node, which carries no
//!   actor flag, so it marks nothing; a splash does not call it;
//! - **the contact**: the AI dispatcher's arm for an object not under AI
//!   control (`[obj+0x10] != 2`, 16-bit `0x10008484`-`0x100084CE`, 8-bit
//!   `0x10005457`-`0x10005492`) marks it as attacking its collision partner
//!   (`+0x7C`, written by the actor sweep at `0x10034569` and cleared at the
//!   top of every physical update, `0x10038FA2`) when its collision counter
//!   (`[+0x20]+0xDD8`) is not zero and the partner's group is opposing
//!   (`0x1002A7C1` gives 1). The dispatcher runs at the head of the control
//!   update, so it reads what the last physical update's sweep left.
//!
//! **How long it lasts.** Until the next mark, or the AI reset of the
//! player's own death or spawn (16-bit `0x10008330`, from `0x10036427` and
//! `0x10007F7B`; 8-bit `0x10005360`), which zeroes both targets and puts a
//! non-AI object in state 0. Nothing else writes the player's `+0x176` or
//! `+0x17A` (every writer in either build: the spawn, that reset, the
//! leader succession `0x10009417` over the dead leader's own group, the
//! state change `0x1000A44F` and its entry `0x1000AF67`, which only an AI
//! object reaches, the manoeuvre start `0x10062DD7` and the static fixup
//! `0x10066A07`). So **a Mech the player hit once stays attacked by him**,
//! its death included, until he hits or touches another.
//!
//! **This project's stand-in**, [`PlayerAttack::Aimed`]: the player is
//! published as attacking what lies under his reticle ray
//! (`MissionRuntime::player_aimed_at`, a hostile actor or static the
//! validators accept) on any tick his weapons emitted a shot, and nothing
//! on any other tick. Its documents still called it the nearest hostile
//! inside a ten-degree window, which it was until 2026-09-12; the window,
//! `AI_AIM_WINDOW_DEGREES`, is the AI's own recovered firing gate and is
//! not used by it. Every recording made before `RULE` version 71 and
//! `MERCS_PLAYER_ATTACK=aimed`.

use crate::ai::TargetHandle;
use mercs_maths::Maths;

/// Which rule says the player is attacking an actor, for the reactive
/// acquisition and the peer claim.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PlayerAttack {
    /// This project's stand-in: the hostile under the reticle on a tick
    /// his weapons fired, for that tick only. Every recording before `RULE`
    /// version 71 (a placeholder), and `MERCS_PLAYER_ATTACK=aimed`.
    Aimed,
    /// **Both builds'**: the actor his shot last struck, or the opposing
    /// actor he last touched, until another or his death. Both columns.
    #[default]
    Struck,
}

/// The order flags `flee`'s entry and the withdrawal write, whole: bit 0,
/// the bit the reactive acquisition, the reactive search and the group's
/// engage-on-sighting refuse an actor on.
pub const FLEE_ORDER_FLAGS: u16 = 1;

impl PlayerAttack {
    /// **Whether entering `flee` writes the actor's order flags to
    /// [`FLEE_ORDER_FLAGS`]**, as both builds do (R19r, under `RULE`
    /// version 71's both-builds value): `flee`'s entry arm (16-bit
    /// `0x1000A763`, 8-bit `0x1000710E`, reached from the entry tables
    /// `0x1000A9FB` and `0x100072B4` at state 4) writes `+0x17E = 1`, and the
    /// out-of-ammunition withdrawal writes it again beside its change (16-bit
    /// `0x10062B17`, 8-bit `0x10049318`). The reactive acquisition returns at
    /// once on bit 0 (16-bit `0x10008A5E`, 8-bit `0x100057D7`), before its
    /// scan, so in both builds **a fleeing actor is never turned back on its
    /// attacker**, the player included; the reactive search (opcode 7,
    /// `0x10009B7C`, 8-bit `0x10006856`) and the group's engage-on-sighting
    /// (`0x1000C353`/`0x1000C423`) refuse it on bits 0-1 too. Only a record
    /// change or the work assignment (`&~3` then the record's bits), an
    /// order (cleared) or the AI reset clears it: leaving `flee` does not
    /// (its exit arm clears `0x10` alone).
    ///
    /// This project never wrote it, so under both builds' mark a Mech the
    /// player had hit was pulled out of `flee` on every tick it fled: the
    /// withdrawal put it in `flee` from `attack`, the next tick's reaction
    /// put it in `target`, its arrival rule in `attack`, and its handler
    /// withdrew it again (mcc1scn1's AI 2 under the census's pilot, 191 times
    /// between ticks 7,475 and 8,319). Under the
    /// stand-in ([`Self::Aimed`]) it is left as it was, so every recording
    /// before version 71 replays.
    #[must_use]
    pub fn latches_flee(self) -> bool {
        matches!(self, Self::Struck)
    }
}

/// **Both builds' attacker mark, per opportunity**, counted under either
/// rule from the same flight: the rule in force decides what the AI sees,
/// and both are counted beside it, so a run measures the two with
/// everything else held still. Every count is a count of events, not of a
/// fight's outcome.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    /// Ticks the player's weapons emitted at least one shot.
    pub fire_ticks: u64,
    /// Of those, the ticks the stand-in named an actor: its marks.
    pub aimed_marks: u64,
    /// Stand-in marks whose actor a shot fired that tick struck: both
    /// rules mark it.
    pub aimed_struck: u64,
    /// Stand-in marks none of whose shots struck any actor: **fired at and
    /// missed**, the stand-in marks an actor both builds would not.
    pub aimed_missed: u64,
    /// Stand-in marks whose shots struck another actor and not it: both
    /// builds mark the other.
    pub aimed_struck_other: u64,
    /// Stand-in marks whose shots never left the pool (it was full).
    pub aimed_unspawned: u64,
    /// Direct hits of the player's shots on an actor: both builds' hit marks.
    pub hits: u64,
    /// Of those, hits on the actor the stand-in named on the tick the shot
    /// was fired.
    pub hits_aimed: u64,
    /// Hits on an actor the stand-in did not name when the shot was fired:
    /// **a shot from outside the reticle**, a mark the stand-in misses.
    pub hits_outside: u64,
    /// Hits on an actor not opposing the player (a lancemate, a neutral):
    /// both builds mark it all the same.
    pub hits_unopposed: u64,
    /// Hits that moved both builds' mark to a new actor.
    pub hit_marks_moved: u64,
    /// Ticks the player's collision partner was an opposing actor: both
    /// builds' contact marks.
    pub contact_ticks: u64,
    /// Of those, the ticks the stand-in named the same actor.
    pub contact_aimed: u64,
    /// Contacts that moved both builds' mark to a new actor: **rammed**.
    pub contact_marks_moved: u64,
    /// Live AI actor-ticks on a side other than the player's (the ones the
    /// reactive acquisition can turn on him).
    pub actor_ticks: u64,
    /// Actor-ticks the stand-in published the player as attacking.
    pub seen_aimed: u64,
    /// Actor-ticks both builds' mark named.
    pub seen_struck: u64,
    /// Actor-ticks both named.
    pub seen_both: u64,
    /// Reactive acquisitions taken against the player under the rule in
    /// force: an actor turned on him because he attacked it.
    pub reactions: u64,
    /// Those reactions by the state they took the actor from (0 to 12): a
    /// count in `target` or `attack` is an actor that was on another, one in
    /// any other an actor whose own rules had taken it off him.
    pub reacted_from: [u64; 13],
}

impl Tally {
    /// One line for a log: every count, by name.
    #[must_use]
    pub fn describe(&self) -> String {
        format!(
            "fire ticks {}, stand-in marks {} (struck {}, missed {}, struck another {}, unspawned {}); \
             hits {} (aimed {}, outside {}, unopposed {}, moved the mark {}); \
             contact ticks {} (aimed {}, moved the mark {}); \
             actor-ticks {} (stand-in {}, both builds {}, both {}); reactions {} (from states {:?})",
            self.fire_ticks,
            self.aimed_marks,
            self.aimed_struck,
            self.aimed_missed,
            self.aimed_struck_other,
            self.aimed_unspawned,
            self.hits,
            self.hits_aimed,
            self.hits_outside,
            self.hits_unopposed,
            self.hit_marks_moved,
            self.contact_ticks,
            self.contact_aimed,
            self.contact_marks_moved,
            self.actor_ticks,
            self.seen_aimed,
            self.seen_struck,
            self.seen_both,
            self.reactions,
            self.reacted_from
                .iter()
                .enumerate()
                .filter(|(_, n)| **n > 0)
                .collect::<Vec<_>>(),
        )
    }

    /// The sum of two tallies, for a census over many flights.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self {
            fire_ticks: self.fire_ticks + other.fire_ticks,
            aimed_marks: self.aimed_marks + other.aimed_marks,
            aimed_struck: self.aimed_struck + other.aimed_struck,
            aimed_missed: self.aimed_missed + other.aimed_missed,
            aimed_struck_other: self.aimed_struck_other + other.aimed_struck_other,
            aimed_unspawned: self.aimed_unspawned + other.aimed_unspawned,
            hits: self.hits + other.hits,
            hits_aimed: self.hits_aimed + other.hits_aimed,
            hits_outside: self.hits_outside + other.hits_outside,
            hits_unopposed: self.hits_unopposed + other.hits_unopposed,
            hit_marks_moved: self.hit_marks_moved + other.hit_marks_moved,
            contact_ticks: self.contact_ticks + other.contact_ticks,
            contact_aimed: self.contact_aimed + other.contact_aimed,
            contact_marks_moved: self.contact_marks_moved + other.contact_marks_moved,
            actor_ticks: self.actor_ticks + other.actor_ticks,
            seen_aimed: self.seen_aimed + other.seen_aimed,
            seen_struck: self.seen_struck + other.seen_struck,
            seen_both: self.seen_both + other.seen_both,
            reactions: self.reactions + other.reactions,
            reacted_from: std::array::from_fn(|state| {
                self.reacted_from[state] + other.reacted_from[state]
            }),
        }
    }
}

/// The shots of one firing tick, followed until the last of them is gone.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Volley {
    /// What the stand-in named that tick.
    aimed: Option<TargetHandle>,
    /// The pool entries still in flight.
    entries: Vec<usize>,
    struck_aimed: bool,
    struck_other: bool,
}

/// **Both builds' mark and the instrument beside it.** The mark is kept
/// whichever rule is in force, so the two can be counted from one flight.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Marks {
    /// Both builds' `+0x17A` for the player, while `+0x176` is 3: the actor
    /// his shot last struck or the opposing actor he last touched.
    pub struck: Option<TargetHandle>,
    pub tally: Tally,
    volleys: Vec<Volley>,
    /// **The reactions to the player, per actor and tick** (R19r), when a
    /// diagnostic asks for them: `None` (the default) records nothing.
    pub trace: Option<ReactionTrace>,
}

/// How many ticks an actor is followed after a reaction to the player.
pub const TRACE_FOLLOW_TICKS: i32 = 12;

/// One AI actor's tick in the [`ReactionTrace`]: what its update did, from
/// the reactive acquisition to its handler's input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceRow {
    pub tick: i32,
    /// The AI index.
    pub actor: usize,
    /// Its state when the tick's update began (its state after the last).
    pub state_in: i16,
    /// The reactive acquisition turned it on the player this tick.
    pub reacted: bool,
    /// The transition pass's decision, as `(state, rule index, applied)`,
    /// and the rule it took (condition, operand, gate, destination).
    pub pass: Option<(i16, usize, bool, String)>,
    /// Whether its state handler ran (the pass decided nothing).
    pub handler_ran: bool,
    /// Its state at the end of the update.
    pub state_out: i16,
    /// The handler's throttle and turn, in thousandths.
    pub throttle: i32,
    pub turn: i32,
    /// Its plan distance to the player, in world units.
    pub distance: i32,
    /// Its heading's error from the bearing to the player, in tenths of a
    /// degree (`0` faces him, `Â±1800` faces away).
    pub bearing_error: i32,
    /// Its order flags (`+0x17E`).
    pub order_flags: u16,
}

/// **Every reaction to the player, followed per actor** for
/// [`TRACE_FOLLOW_TICKS`] ticks after it, so a diagnostic can say whether
/// each turn-back held and what the actor did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ReactionTrace {
    pub rows: Vec<TraceRow>,
    /// Per AI index, the last tick to follow it to and its state after the
    /// last tick recorded.
    follow: Vec<(i32, i16)>,
    /// The actor the reactive acquisition turned on the player this tick,
    /// and the state it took it from.
    reacted: Option<(usize, i16)>,
}

impl ReactionTrace {
    /// **Per actor, what became of each reaction**: how many there were and
    /// from which state, on how many the handler ran that tick, and how
    /// each ended within the followed ticks: back in `flee` (by the pass's
    /// rule or by the handler, which is the out-of-ammunition withdrawal),
    /// or not; and on how many the actor came within 45 degrees of facing
    /// the player or closed on him by its own drive. Then every row.
    #[must_use]
    pub fn report(&self) -> Vec<String> {
        let mut lines = Vec::new();
        let mut actors: Vec<usize> = self.rows.iter().map(|row| row.actor).collect();
        actors.sort_unstable();
        actors.dedup();
        for actor in actors {
            let rows: Vec<&TraceRow> = self.rows.iter().filter(|r| r.actor == actor).collect();
            let mut from = [0u32; 13];
            let (mut reactions, mut ran, mut by_pass, mut by_handler, mut stayed) = (0, 0, 0, 0, 0);
            let (mut faced, mut first, mut last) = (0, i32::MAX, i32::MIN);
            for (at, row) in rows.iter().enumerate().filter(|(_, r)| r.reacted) {
                reactions += 1;
                first = first.min(row.tick);
                last = last.max(row.tick);
                if let Some(count) = usize::try_from(row.state_in)
                    .ok()
                    .and_then(|s| from.get_mut(s))
                {
                    *count += 1;
                }
                ran += u32::from(row.handler_ran);
                // The ticks after it, to the next reaction or the window's end.
                let after: Vec<&&TraceRow> = rows[at + 1..]
                    .iter()
                    .take_while(|r| !r.reacted && r.tick <= row.tick + TRACE_FOLLOW_TICKS)
                    .collect();
                if after
                    .iter()
                    .chain(std::iter::once(&row))
                    .any(|r| r.bearing_error.abs() <= 450)
                {
                    faced += 1;
                }
                match after.iter().find(|r| r.state_out == 4) {
                    Some(r) if r.pass.as_ref().is_some_and(|p| p.0 == 4) => by_pass += 1,
                    Some(_) => by_handler += 1,
                    None => stayed += 1,
                }
            }
            lines.push(format!(
                "reaction trace AI {actor}: {reactions} reactions, ticks {first}..{last}, from states {:?}; the handler ran on the reaction's tick {ran}; back in flee within {TRACE_FOLLOW_TICKS} ticks by the pass {by_pass}, by the handler {by_handler}; not back {stayed}; within 45 degrees of facing him {faced}",
                from.iter()
                    .enumerate()
                    .filter(|(_, n)| **n > 0)
                    .collect::<Vec<_>>()
            ));
        }
        for row in &self.rows {
            lines.push(format!(
                "reaction row tick {} AI {}: in {}{} pass {:?} handler {} out {} thr {} turn {} dist {} off {} flags {:#06x}",
                row.tick,
                row.actor,
                row.state_in,
                if row.reacted { " REACTED" } else { "" },
                row.pass,
                row.handler_ran,
                row.state_out,
                row.throttle,
                row.turn,
                row.distance,
                row.bearing_error,
                row.order_flags
            ));
        }
        lines
    }
}

/// Record AI actor `index`'s update into the reaction trace, when one is
/// kept: called once per actor per tick after its handler, `decided` being
/// its pass's decision.
pub fn trace(
    runtime: &mut crate::mission_runtime::MissionRuntime,
    index: usize,
    decided: Option<crate::ai_rules::Transition>,
) {
    // Pilot 0's marks and Mech, borrowed apart from the rest of the runtime.
    let pilot = &mut runtime.pilots[0];
    let Some(trace) = pilot.attack_marks.trace.as_mut() else {
        return;
    };
    let tick = runtime.tick;
    let actor = &runtime.ai[index];
    let state_out = actor.rules.state;
    if trace.follow.len() <= index {
        trace.follow.resize(index + 1, (i32::MIN, state_out));
    }
    let reacted = trace.reacted.take().filter(|(who, _)| *who == index);
    let (until, last) = trace.follow[index];
    let state_in = reacted.map_or(last, |(_, from)| from);
    trace.follow[index].1 = state_out;
    if reacted.is_some() {
        trace.follow[index].0 = tick + TRACE_FOLLOW_TICKS;
    } else if tick > until {
        return;
    }
    let (at, me) = (actor.mech.position, pilot.mech.position);
    let (dx, dz) = (me.x - at.x, me.z - at.z);
    let bearing = dx.arctangent2(dz).to_degrees();
    let mut error = (bearing - actor.mech.heading_degrees).rem_euclid(360.0);
    if error > 180.0 {
        error -= 360.0;
    }
    let pass = decided.map(|transition| {
        let after = reacted.map_or(state_in, |_| crate::ai::AiState::Target as i16);
        let rule = actor
            .layers
            .merged(after)
            .get(transition.rule)
            .map(|rule| {
                format!(
                    "{:?} {} {:?} -> {}",
                    rule.condition, rule.operand_b, rule.gate, rule.destination_state
                )
            })
            .unwrap_or_default();
        (transition.state, transition.rule, transition.applied, rule)
    });
    trace.rows.push(TraceRow {
        tick,
        actor: index,
        state_in,
        reacted: reacted.is_some(),
        pass,
        handler_ran: decided.is_none(),
        state_out,
        throttle: (actor.input.throttle * 1000.0).round() as i32,
        turn: (actor.input.turn * 1000.0).round() as i32,
        distance: (dx * dx + dz * dz).sqrt().round() as i32,
        bearing_error: (error * 10.0).round() as i32,
        order_flags: actor.order_flags,
    });
}

impl Marks {
    /// The player's weapons emitted shots this tick, `aimed` naming what the
    /// stand-in took, `entries` the pool entries they took.
    pub fn fired(&mut self, aimed: Option<TargetHandle>, entries: Vec<usize>) {
        self.tally.fire_ticks += 1;
        let aimed = aimed.filter(|handle| handle.family() == Some(crate::ai::TargetFamily::Actor));
        if aimed.is_none() {
            // Nothing named: the volley is followed only for its hits.
            if !entries.is_empty() {
                self.volleys.push(Volley {
                    aimed: None,
                    entries,
                    struck_aimed: false,
                    struck_other: false,
                });
            }
            return;
        }
        self.tally.aimed_marks += 1;
        if entries.is_empty() {
            self.tally.aimed_unspawned += 1;
            return;
        }
        self.volleys.push(Volley {
            aimed,
            entries,
            struck_aimed: false,
            struck_other: false,
        });
    }

    /// A shot of the player's from pool entry `entry` struck actor `target`
    /// directly: both builds' hit mark (`0x10011638`, 8-bit `0x1000BFF7`).
    /// `opposing` says whether the actor is on the opposing side.
    pub fn struck(&mut self, entry: usize, target: TargetHandle, opposing: bool) {
        self.tally.hits += 1;
        if !opposing {
            self.tally.hits_unopposed += 1;
        }
        let aimed = self
            .volleys
            .iter_mut()
            .find(|volley| volley.entries.contains(&entry))
            .and_then(|volley| {
                if volley.aimed == Some(target) {
                    volley.struck_aimed = true;
                } else {
                    volley.struck_other = true;
                }
                volley.aimed
            });
        if aimed == Some(target) {
            self.tally.hits_aimed += 1;
        } else {
            self.tally.hits_outside += 1;
        }
        if self.struck != Some(target) {
            self.tally.hit_marks_moved += 1;
        }
        self.struck = Some(target);
    }

    /// The player's collision partner is the opposing actor `target`: both
    /// builds' contact mark (`0x100084CE`, 8-bit `0x10005492`). `aimed` is
    /// what the stand-in names this tick.
    pub fn touched(&mut self, target: TargetHandle, aimed: Option<TargetHandle>) {
        self.tally.contact_ticks += 1;
        if aimed == Some(target) {
            self.tally.contact_aimed += 1;
        }
        if self.struck != Some(target) {
            self.tally.contact_marks_moved += 1;
        }
        self.struck = Some(target);
    }

    /// The player's death, or his spawn: the AI reset zeroes the mark
    /// (`0x10008330`, 8-bit `0x10005360`).
    pub fn reset(&mut self) {
        self.struck = None;
    }

    /// Settle every volley whose shots are all gone, `live` saying whether a
    /// pool entry still holds a shot.
    pub fn settle(&mut self, live: impl Fn(usize) -> bool) {
        let tally = &mut self.tally;
        self.volleys.retain_mut(|volley| {
            volley.entries.retain(|entry| live(*entry));
            if !volley.entries.is_empty() {
                return true;
            }
            if volley.aimed.is_some() {
                if volley.struck_aimed {
                    tally.aimed_struck += 1;
                } else if volley.struck_other {
                    tally.aimed_struck_other += 1;
                } else {
                    tally.aimed_missed += 1;
                }
            }
            false
        });
    }

    /// A reactive acquisition turned AI actor `index` on the player from
    /// `state`: counted, and noted for the trace when one is kept.
    pub fn reacted_actor(&mut self, index: usize, state: i16) {
        if let Some(trace) = self.trace.as_mut() {
            trace.reacted = Some((index, state));
        }
        self.reacted(state);
    }

    /// A reactive acquisition turned an actor on the player from `state`.
    pub fn reacted(&mut self, state: i16) {
        self.tally.reactions += 1;
        if let Some(count) = usize::try_from(state)
            .ok()
            .and_then(|state| self.tally.reacted_from.get_mut(state))
        {
            *count += 1;
        }
    }

    /// One live actor on another side than the player's, this tick: whether
    /// each rule publishes the player as attacking it.
    pub fn observe(&mut self, actor: TargetHandle, aimed: Option<TargetHandle>) {
        self.tally.actor_ticks += 1;
        let by_aim = aimed == Some(actor);
        let by_mark = self.struck == Some(actor);
        self.tally.seen_aimed += u64::from(by_aim);
        self.tally.seen_struck += u64::from(by_mark);
        self.tally.seen_both += u64::from(by_aim && by_mark);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::TargetFamily;

    fn actor(slot: u8) -> TargetHandle {
        TargetHandle::new(TargetFamily::Actor, slot)
    }

    /// **A hit marks, a miss does not, and the mark stays**: the stand-in's
    /// mark that every shot missed is counted as missed, a hit from outside
    /// the reticle as outside, and both builds' mark is the last actor
    /// struck until another is.
    #[test]
    fn a_hit_marks_and_the_mark_stays_until_another() {
        let mut marks = Marks::default();
        // Fired at 3, both shots in flight; one strikes 3.
        marks.fired(Some(actor(3)), vec![0, 1]);
        marks.struck(0, actor(3), true);
        marks.settle(|entry| entry == 1);
        assert_eq!(marks.tally.aimed_struck, 0, "a shot still flies");
        marks.settle(|_| false);
        assert_eq!(marks.tally.aimed_struck, 1);
        assert_eq!(marks.struck, Some(actor(3)));

        // Fired at 4 and missed: the stand-in marked it, both builds did not.
        marks.fired(Some(actor(4)), vec![2]);
        marks.settle(|_| false);
        assert_eq!(marks.tally.aimed_missed, 1);
        assert_eq!(marks.struck, Some(actor(3)), "the mark stays");

        // Fired at nothing; the shot strikes 5: a mark the stand-in missed.
        marks.fired(None, vec![4]);
        marks.struck(4, actor(5), true);
        marks.settle(|_| false);
        assert_eq!(marks.tally.hits_outside, 1);
        assert_eq!(marks.tally.hit_marks_moved, 2);
        assert_eq!(marks.struck, Some(actor(5)));

        // Rammed 6: the contact moves it; the death clears it.
        marks.touched(actor(6), None);
        assert_eq!(marks.tally.contact_marks_moved, 1);
        assert_eq!(marks.struck, Some(actor(6)));
        marks.touched(actor(6), None);
        assert_eq!(marks.tally.contact_ticks, 2);
        assert_eq!(marks.tally.contact_marks_moved, 1, "held, not moved again");
        marks.reset();
        assert_eq!(marks.struck, None);
    }

    /// A stand-in mark whose shots struck another actor counts as such, and
    /// a tick whose shots never spawned as unspawned.
    #[test]
    fn another_actor_struck_and_a_full_pool_are_their_own_counts() {
        let mut marks = Marks::default();
        marks.fired(Some(actor(3)), vec![7]);
        marks.struck(7, actor(8), false);
        marks.settle(|_| false);
        assert_eq!(marks.tally.aimed_struck_other, 1);
        assert_eq!(marks.tally.hits_unopposed, 1);
        marks.fired(Some(actor(3)), Vec::new());
        assert_eq!(marks.tally.aimed_unspawned, 1);
        assert_eq!(marks.tally.aimed_marks, 2);
        marks.observe(actor(8), Some(actor(8)));
        marks.observe(actor(3), None);
        assert_eq!(
            (
                marks.tally.actor_ticks,
                marks.tally.seen_aimed,
                marks.tally.seen_struck,
                marks.tally.seen_both
            ),
            (2, 1, 1, 1)
        );
    }
}
