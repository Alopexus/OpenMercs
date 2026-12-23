//! **The waking of a held company** (`RULE` 158 and 159, ADR 0334): the
//! runtime's half of [`crate::wake_together`] and [`crate::quick_start`].

use mercs_maths::Maths;

use super::{ActorAllegiance, MissionRuntime, Struck};
use crate::ai::AiState;
use crate::ai_rules::{self, OnEntry};
use crate::mission::kind;
use crate::quick_start::QuickStart;
use crate::wake_together::{LET_GO_TICKS, REACH, WakeTogether, Woken};

impl MissionRuntime {
    /// **Whether AI actor `index` is a Mech parked powered down**: alive, in
    /// one of the two parked states.
    pub(super) fn is_parked(&self, index: usize) -> bool {
        let actor = &self.ai[index];
        let state = actor.rules.state;
        (state == AiState::Shutdown as i16 || state == AiState::Dead as i16)
            && !actor.mech.destroyed
            && actor.mech.spec.actor_class == 1
            // Not the unseen anchor of a scripted nuke.
            && self.nuke_markers.get(actor.actor_index) != Some(&true)
    }

    /// **AI actor `index` was woken by an attack**: its start-up, begun at
    /// the next power update, is the quick one (`RULE` 159).
    pub(super) fn start_quickly(&mut self, index: usize) {
        if self.quick_start == QuickStart::Quick
            && self.ai[index].mech.power.state == crate::movement::power::OFF
        {
            self.quick_starts.push(index);
        }
    }

    /// **Whether AI actor `index` is a Mech held powered down**: parked, its
    /// group's live record a hold.
    #[must_use]
    pub fn is_held(&self, index: usize) -> bool {
        let actor = &self.ai[index];
        self.is_parked(index)
            && self
                .star_of_group(actor.group)
                .and_then(|star| {
                    let record = self.mission.current_objective.get(star).copied().flatten();
                    self.live_kind(star, record)
                })
                .is_some_and(|live| live & kind::TIMED_ORDER_MASK != 0)
    }

    /// **The pilot whose side `source`'s shots are on**, if any: his own, or
    /// one of the lance's.
    fn side_of_source(&self, source: u32) -> Option<usize> {
        self.pilot_of_source(source).or_else(|| {
            let lance = self.pilots[0].group;
            let mut ai = (0..self.ai.len()).filter(|&i| self.ai[i].group == lance);
            ai.any(|i| self.ai_shot_source(i) == source).then_some(0)
        })
    }

    /// Whether AI actor `index` is an enemy of pilot `p`'s.
    fn hostile_to(&self, index: usize, p: usize) -> bool {
        self.ai_slot(index)
            .and_then(|slot| self.relation_to(p, slot))
            == Some(ActorAllegiance::Opposing)
    }

    /// **A blow that did damage landed**: kept, where it struck a held Mech.
    pub(super) fn note_held_hit(&mut self, struck: Struck, by: u32) {
        if self.wake_together == WakeTogether::Together
            && let Struck::Ai(index) = struck
            && self.is_held(index)
        {
            self.alarms.hits.push((index, by));
        }
    }

    /// **Every held Mech near one that was hit wakes** and goes for who hit
    /// it, before the AI's own update.
    pub(super) fn step_alarms(&mut self) {
        self.give_waiting_orders();
        for (struck, by) in std::mem::take(&mut self.alarms.hits) {
            let (Some(p), Ok(attacker)) = (self.side_of_source(by), u16::try_from(by)) else {
                continue;
            };
            if !self.hostile_to(struck, p) {
                continue;
            }
            let at = self.ai[struck].mech.position;
            let mut heard = false;
            for index in 0..self.ai.len() {
                let here = self.ai[index].mech.position;
                if (here.x - at.x).hypotenuse(here.z - at.z) > REACH
                    || self.ai[index].order_flags & 1 != 0
                    || !self.is_held(index)
                    || !self.hostile_to(index, p)
                {
                    continue;
                }
                let layers = std::mem::take(&mut self.ai[index].layers);
                ai_rules::enter_state(
                    &mut self.ai[index].rules,
                    &layers,
                    AiState::Target as i16,
                    attacker,
                    OnEntry::Clear,
                );
                self.ai[index].layers = layers;
                self.apply_state_transition(index);
                self.alarms.woken.retain(|woken| woken.index != index);
                self.alarms.woken.push(Woken {
                    index,
                    waiting: false,
                    idle: 0,
                });
                self.start_quickly(index);
                // One start-up is heard for all of them.
                if heard {
                    self.alarms.unheard.push(index);
                }
                heard = true;
            }
        }
    }

    /// Whether AI actor `index` is after somebody.
    fn is_after_somebody(&self, index: usize) -> bool {
        let actor = &self.ai[index];
        let state = actor.rules.state;
        !actor.mech.destroyed
            && (state == AiState::Target as i16 || state == AiState::Attack as i16)
    }

    /// **Whether AI actor `index`'s new orders wait**: this rule woke it and
    /// it is still after somebody, or was a moment ago.
    pub(super) fn orders_wait(&mut self, index: usize) -> bool {
        let mut woken = self.alarms.woken.iter_mut();
        let Some(woken) = woken.find(|woken| woken.index == index) else {
            return false;
        };
        woken.waiting = woken.idle < LET_GO_TICKS;
        woken.waiting
    }

    /// Whether AI actor `index`'s orders wait still: its leader gives it no
    /// work of theirs either.
    pub(super) fn has_orders_waiting(&self, index: usize) -> bool {
        let mut woken = self.alarms.woken.iter();
        woken.any(|woken| woken.index == index && woken.waiting)
    }

    /// **The orders that waited**, for those who have nobody left to go for:
    /// their group's live record's, as its change would have given them.
    fn give_waiting_orders(&mut self) {
        for mut woken in std::mem::take(&mut self.alarms.woken) {
            let index = woken.index;
            woken.idle += 1;
            if self.is_after_somebody(index) {
                woken.idle = 0;
            }
            if self.ai[index].mech.destroyed {
                continue;
            }
            if !woken.waiting || woken.idle < LET_GO_TICKS {
                self.alarms.woken.push(woken);
                continue;
            }
            let Some(star) = self.star_of_group(self.ai[index].group) else {
                continue;
            };
            let record = self.mission.current_objective.get(star).copied().flatten();
            if let Some(kind) = self.live_kind(star, record) {
                self.take_record(index, (star, record, kind), false);
            }
        }
    }
}
