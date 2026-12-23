//! **A mission goes on when the DropShip it waits for is destroyed**
//! (`RULE` 152, ADR 0324; a player's report: "Clan Dropships are easily
//! visible at the start of SIG1CAM1 and players may choose to hunt and
//! destroy them, which then makes the mission unwinnable").
//!
//! **What the table says.** `sig1scn1` ends when one of its two Clan stars
//! (groups 3 and 4) is destroyed: the player's record 11 marks his group
//! successful once record 3 or 4, "destroy" each of the two, succeeds. The
//! stars are held powered down 314 m over the drop zones, and each is
//! released by a record of a DropShip's group: record 1 of group 3 waits
//! for group 5's record 1, "reach `sig1gou4`", and group 4's for group 6's.
//! Both reaches begin when the airfield is destroyed (the player's record
//! 2). A reach is asked of its group's leader, so a DropShip destroyed
//! before it arrives, or left hanging with its engines shot off, never
//! completes it, its star is never released, and nothing ends the mission.
//! Both original builds read the table so; they draw 800 m of most maps, and
//! the DropShips wait 6.8 km from the player's start, so a player there met
//! them by accident. Whether they circle or hang still while they wait
//! ([`crate::craft_patrol`]) makes no difference to it.
//!
//! **The rule** ([`CraftArrivals::Granted`], Enhanced's column): a reach
//! that another group's order waits for, of a group which was nothing but
//! DropShips and has none left that can fly, succeeds when the flight would
//! have been over: as long after the order, or after the loss if that came
//! later, as the craft would have taken at full throttle from where it was
//! lost. What waits for it then goes on as if it had delivered. The DropShip
//! stays destroyed, and whoever shot it down has his kill.
//!
//! **An order, not a control.** Of the archive's 108 scenes four wait for a
//! DropShip to arrive, and `sig1scn1` alone holds another group's order on
//! it. `sig3scn1` and `sig4scn1` have the player defend theirs: its arrival
//! is his success, its loss his failure, and the table says both. In
//! `wol1scn1` a control marks a hidden optional record when it lands, and
//! the end does not wait for it. The rule leaves the three as authored.
//!
//! [`CraftArrivals::Awaited`] is the table as both builds read it: Classic's
//! column and every recording made before version 152.
//! `MERCS_CRAFT_ARRIVALS=awaited|granted`.

use crate::mission::{Reference, Status, kind, mission_seconds};
use crate::mission_runtime::{AiActor, MissionRuntime};
use crate::movement::{CLASSIC_THROTTLE_FULL_SCALE, Vector3, classic_movement_capacity};
use mercs_maths::Maths;

/// **What an order that waits for a lost DropShip does.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CraftArrivals {
    /// Both builds': it waits for good. Classic's column, and every
    /// recording made before `RULE` version 152.
    #[default]
    Awaited,
    /// It goes on when the DropShip would have arrived: Enhanced's column.
    Granted,
}

impl CraftArrivals {
    /// The words a log line uses.
    #[must_use]
    pub fn describe(self) -> &'static str {
        match self {
            Self::Awaited => "an order that waits for a lost DropShip waits for good",
            Self::Granted => {
                "an order that waits for a lost DropShip goes on when it would have arrived"
            }
        }
    }
}

/// **Seconds the flight from `from` to `to` would have taken** at `speed`
/// units a tick, in plan, rounded up; at once for a craft that has no speed.
#[must_use]
pub fn flight_seconds(from: Vector3, to: Vector3, speed: f32) -> i32 {
    let distance = ((to.x - from.x).squared() + (to.z - from.z).squared()).sqrt();
    if speed <= 0.0 || !distance.is_finite() {
        return 0;
    }
    (distance / speed / crate::mission::MISSION_SECOND_TICKS as f32).ceil() as i32
}

fn is_dropship(actor: &AiActor) -> bool {
    let spec = &actor.mech.spec;
    crate::craft_patrol::is_dropship(spec.actor_class, spec.collision_radius)
}

/// Destroyed, or alive with no drive left: its engines shot off, it hangs
/// where it was.
fn cannot_fly(actor: &AiActor) -> bool {
    actor.mech.destroyed || actor.mech.impairment <= 0.0
}

impl MissionRuntime {
    /// **The rule, before the mission pass** ([`CraftArrivals::Granted`]):
    /// what was granted, for the pass's completion list. Under
    /// [`CraftArrivals::Awaited`] nothing, and nothing is read.
    pub(crate) fn grant_lost_arrivals(&mut self) -> Vec<Reference> {
        if self.craft_arrivals != CraftArrivals::Granted {
            return Vec::new();
        }
        let now = mission_seconds(self.tick);
        self.note_lost_dropships(now);
        let mut granted = Vec::new();
        for star in 0..self.mission.spec.stars.len() {
            let Some(reference) = self.lost_arrival(star, now) else {
                continue;
            };
            let state = &mut self.mission.objectives[star][usize::from(reference.record)];
            state.status = Status::Succeeded;
            state.completed_seconds = Some(now);
            granted.push(reference);
        }
        granted
    }

    /// The mission second each group of DropShips was first seen with none
    /// that can fly.
    fn note_lost_dropships(&mut self, now: i32) {
        for star in &self.mission.spec.stars {
            let Ok(group) = u8::try_from(star.group_index) else {
                continue;
            };
            let mut members = self.ai.iter().filter(|a| a.group == group).peekable();
            if !self.dropships_lost_at.contains_key(&group)
                && members.peek().is_some()
                && members.all(|a| is_dropship(a) && cannot_fly(a))
            {
                self.dropships_lost_at.insert(group, now);
            }
        }
    }

    /// The reach `star`'s group is carrying out, if the rule grants it at
    /// `now`: an order of another group waits for it, the group was DropShips
    /// and none can fly, and the last of them would have arrived.
    fn lost_arrival(&self, star: usize, now: i32) -> Option<Reference> {
        let spec = &self.mission.spec.stars[star];
        if Some(spec.group_index) == self.mission.player_group {
            return None;
        }
        // The record in hand, as the reach's own gate asks
        // ([`crate::mission::MissionState::current_objective`]).
        let record = self
            .mission
            .current_objective
            .get(star)
            .copied()
            .flatten()?;
        let objective = spec.objectives.get(record)?;
        let state = &self.mission.objectives[star][record];
        if objective.kind_mask & kind::REACH_TARGET == 0 || state.status != Status::Active {
            return None;
        }
        let reference = Reference {
            group: u8::try_from(spec.group_index).ok()?,
            record: u8::try_from(record).ok()?,
        };
        let lost = *self.dropships_lost_at.get(&reference.group)?;
        let awaited = self
            .mission
            .spec
            .stars
            .iter()
            .filter(|other| {
                other.group_index != spec.group_index
                    && Some(other.group_index) != self.mission.player_group
            })
            .flat_map(|other| &other.objectives)
            .filter(|other| !other.is_control())
            .any(|order| order.dependencies.iter().any(|d| d.reference == reference));
        if !awaited {
            return None;
        }
        let to = self
            .world
            .position(*self.bound.get(star)?.get(record)?.handles().first()?)?;
        let flight = self
            .ai
            .iter()
            .filter(|a| a.group == reference.group)
            .map(|actor| {
                let mech = &actor.mech;
                let speed = classic_movement_capacity(mech.spec.movement, mech.pace_gravity())
                    * CLASSIC_THROTTLE_FULL_SCALE;
                flight_seconds(mech.position, to, speed.abs())
            })
            .max()?;
        let left = state.activated_seconds?.max(lost);
        (now >= left + flight).then_some(reference)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flight_takes_its_distance_at_its_speed() {
        let at = |x: f32, z: f32| Vector3 { x, y: 5_000.0, z };
        // 4 km at 74 m/s: 40.9 units a tick.
        assert_eq!(flight_seconds(at(0.0, 0.0), at(0.0, 400_000.0), 40.9), 55);
        assert_eq!(flight_seconds(at(3.0, 4.0), at(3.0, 4.0), 40.9), 0);
        assert_eq!(flight_seconds(at(0.0, 0.0), at(0.0, 400_000.0), 0.0), 0);
    }
}
