//! **What shoots at the hired fighter** (`RULE` 150, ADR 0322), read from the
//! world for [`crate::hired_evasion`].

use mercs_maths::Maths;

use super::{ActorAllegiance, MissionRuntime, Vector3};
use crate::ai::AiState;
use crate::hired_evasion::{Evasion, NEAR_SHOT, SHOT_AHEAD, Threat};
use crate::hired_fighter::HiredConduct;

impl MissionRuntime {
    /// **Whether the hired fighter flies**: what his evasion's steering and
    /// its climb both ask, here alone. A craft that is shot down, or that
    /// comes down, gets away from nothing.
    fn hired_fighter_flies(&self, index: usize) -> bool {
        self.ai.get(index).is_some_and(|him| {
            !him.mech.destroyed && !crate::engine_loss::is_coming_down(&him.mech)
        })
    }

    /// **One tick of the hired fighter's evasion**, under
    /// [`HiredConduct::Evades`]. Sent by the player he gets away from nothing;
    /// at a craft he answers by himself, from anything but craft.
    pub(super) fn step_hired_evasion(&mut self) {
        let Some(mut fighter) = self.hired_fighter else {
            return;
        };
        if fighter.conduct != HiredConduct::Evades {
            return;
        }
        let index = fighter.slot;
        let answering = fighter.defence.answering.is_some();
        if !self.hired_fighter_flies(index)
            || (self.ai[index].rules.state != AiState::Follow as i16 && !answering)
        {
            fighter.evasion = Evasion::default();
        } else {
            let mut threats = self.shooting_at_him(index, fighter.evasion.struck_by);
            threats.retain(|threat| !(answering && threat.craft));
            if answering && threats.is_empty() {
                fighter.evasion = Evasion::default();
            } else {
                let mech = &self.ai[index].mech;
                let player = self.pilots[0].mech.position;
                let from = (mech.position.x - player.x, mech.position.z - player.z);
                fighter.evasion.step(from, mech.heading_degrees, &threats);
            }
        }
        self.hired_fighter = Some(fighter);
    }

    /// **Everything of another side that shoots at the fighter in AI slot
    /// `index`**: an actor attacking him within its
    /// guns' reach, whoever's shot will pass near him, and whoever struck him
    /// on the last tick.
    fn shooting_at_him(&self, index: usize, struck_by: Option<u32>) -> Vec<Threat> {
        let me = self.ai_shot_source(index);
        let him = &self.ai[index].mech;
        let at = him.position;
        let going = (him.motion_x.velocity, him.motion_z.velocity);
        let near = |shot: &crate::projectiles::Projectile| {
            let off = Vector3 {
                x: shot.position.x - at.x,
                y: shot.position.y - at.y,
                z: shot.position.z - at.z,
            };
            let v = Vector3 {
                x: shot.velocity.x - going.0,
                y: shot.velocity.y,
                z: shot.velocity.z - going.1,
            };
            let square = v.x * v.x + v.y * v.y + v.z * v.z;
            if square <= 0.0 {
                return false;
            }
            let when = (-(off.x * v.x + off.y * v.y + off.z * v.z) / square).clamp(0.0, SHOT_AHEAD);
            let miss = Vector3 {
                x: off.x + v.x * when,
                y: off.y + v.y * when,
                z: off.z + v.z * when,
            };
            miss.x.hypotenuse(miss.z).hypotenuse(miss.y) <= NEAR_SHOT
        };
        let shooters: Vec<u32> = self
            .projectiles
            .iter()
            .filter(|shot| shot.source != me && (shot.target == Some(me) || near(shot)))
            .map(|shot| shot.source)
            .chain(struck_by)
            .collect();
        let mine = self.pilots[0].group;
        self.ai
            .iter()
            .enumerate()
            .filter(|(other, actor)| {
                *other != index && !actor.mech.destroyed && actor.group != mine
            })
            .filter(|(other, _)| {
                self.ai_slot(*other)
                    .and_then(|slot| self.world.actors.get(i32::from(slot)))
                    .is_some_and(|a| a.allegiance != Some(ActorAllegiance::PlayerAligned))
            })
            .filter_map(|(other, actor)| {
                let from = actor.mech.position;
                let out = (at.x - from.x, at.z - from.z);
                let far = out.0.hypotenuse(out.1).hypotenuse(at.y - from.y);
                let attacks =
                    actor.rules.state == AiState::Attack as i16
                        && u32::from(actor.rules.targets.working) == me
                        && actor.mech.slots.iter().any(|slot| {
                            !slot.destroyed && far <= slot.mount.class.maximum_range_units
                        });
                (attacks || shooters.contains(&self.ai_shot_source(other))).then_some(Threat {
                    out,
                    craft: matches!(actor.mech.spec.actor_class, 2 | 8),
                })
            })
            .collect()
    }
}
