//! **spa2's drop, finished** (wave 5's G9; the owner's Q20 of stage 7:
//! "Show them once they land. ... the dropship flying off after dropping
//! the last mech currently does so by tilting to a very strange angle and
//! then flying off at an impossible speed. lets fix that too."; and of the
//! radar under Classic, "Yes, classic gets the merc mechs on radar as
//! well").
//!
//! [`Spa2Repairs::Corrected`] is both presets' column, two corrections:
//! - **A Merc Mech its cage let go is shown to the player once it lands**
//!   ([`CageDrops`]). spa2scn1's three spawns author contact flags
//!   `0x0C00`, and no instruction of either build clears bit `0x0800`
//!   (`sensors::ContactFlags::LOCAL_PLAYER_EXCLUDED`), so in both they are
//!   never on the radar nor on the target-cycle keys. Once one stands on
//!   something a support band below the plate it was dropped from, that
//!   one bit is cleared and nothing else: `0x0400`, which every spawn
//!   authors and which lets the player's validators past their visibility
//!   gate, stays. What reads `0x0800` for the player: the radar's actor
//!   pass (`mercs_app::hud`, `0x1004FF76`), the player's validators
//!   (`sensors::player_visibility_gate`: the cycle keys, the nearest-enemy
//!   key and the identification step) and the external camera's
//!   viewpoint walk (`mercs_app::hud::next_viewpoint`). The AI's own
//!   validators never test it.
//! - **The carrier leaves level, at its own cruise speed**: its steep
//!   climb's sine clamped to one, the 8-bit build's own `asin`
//!   ([`crate::path_motion::SteepClimb::Clamped`]), and its segments after
//!   its last hold no faster than its fastest leg before it
//!   ([`crate::path_motion::PathMotion::cruise_departure`]).
//!
//! [`Spa2Repairs::Before`] is the rules before `RULE` version 43, for a
//! recording made before it.

use std::collections::BTreeMap;

use crate::ai::TargetHandle;
use crate::mission_runtime::AiActor;
use crate::path_motion::{MovingPlacement, PathRepairs};
use crate::projectiles::Target;
use crate::sensors::ContactFlags;
use crate::support::SUPPORT_BAND;
use crate::world::World;

/// **Which rules spa2's drop and its carrier's departure run under**
/// (`RULE` version 43, a placeholder).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spa2Repairs {
    /// The rules before `RULE` version 43: the Merc Mechs hidden from the
    /// player for the mission, the carrier's climb pitched by `atan2` at
    /// its authored speed.
    Before,
    /// Both corrections, both presets.
    #[default]
    Corrected,
}

impl Spa2Repairs {
    /// Whether the corrections apply.
    #[must_use]
    pub fn corrected(self) -> bool {
        self == Self::Corrected
    }
}

/// One cage's plate, where it is this tick, and whether it still holds what
/// stands on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plate {
    pub min_x: f32,
    pub max_x: f32,
    pub min_z: f32,
    pub max_z: f32,
    pub top: f32,
    pub holds: bool,
}

impl Plate {
    /// Whether a Mech's feet at `(x, y, z)` stand on it: over its top's
    /// rectangle and within a support band above it (the band the support
    /// query keeps a candidate in, `0x100186B1`).
    #[must_use]
    pub fn carries(&self, x: f32, y: f32, z: f32) -> bool {
        (self.min_x..=self.max_x).contains(&x)
            && (self.min_z..=self.max_z).contains(&z)
            && y >= self.top - 100.0
            && y <= self.top + SUPPORT_BAND
    }
}

/// **The plates of the cages that let go as they rise**
/// ([`MovingPlacement::releases_rising`], spa2's three), where the path
/// tasks have carried them: every supporting collider of each.
#[must_use]
pub fn cage_plates(
    tasks: &[MovingPlacement],
    scenery: &[Target],
    repairs: PathRepairs,
) -> Vec<Plate> {
    let mut plates = Vec::new();
    for task in tasks.iter().filter(|task| task.releases_rising) {
        let holds = task.holds_up(repairs);
        for collider in &task.colliders {
            let Some(target) = scenery.get(collider.scenery) else {
                continue;
            };
            if !target.contributes_support || target.polygons.is_some() {
                continue;
            }
            plates.push(Plate {
                min_x: target.min.x,
                max_x: target.max.x,
                min_z: target.min.z,
                max_z: target.max.z,
                top: target.max.y,
                holds,
            });
        }
    }
    plates
}

/// **Which actors stand in a cage, which have been dropped, and which have
/// landed and been shown.** Keyed by the actor's index among the placed
/// actors (`AiActor::actor_index`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CageDrops {
    /// Standing on a plate that still holds, with that plate's top.
    caged: BTreeMap<usize, f32>,
    /// Off a plate since it let go (or since they left it), not yet landed,
    /// with the top of the plate they stood on.
    dropped: BTreeMap<usize, f32>,
    /// Each actor shown on landing, and the tick, in order.
    pub shown: Vec<(usize, i32)>,
}

impl CageDrops {
    /// Whether the actor at `actor_index` stands in a cage that still holds
    /// it: what a client hides, as the original's black box around it hid
    /// it against the black sky.
    #[must_use]
    pub fn caged(&self, actor_index: usize) -> bool {
        self.caged.contains_key(&actor_index)
    }

    /// One tick, after every actor has moved: who stands on a holding
    /// plate, who has left one, and, under [`Spa2Repairs::Corrected`], the
    /// dropped Mech that now stands a support band or more below its plate
    /// cleared of `0x0800` in `world`. Its handle is
    /// `handles[actor_index]`.
    pub fn step(
        &mut self,
        rule: Spa2Repairs,
        tick: i32,
        plates: &[Plate],
        ai: &[AiActor],
        handles: &[Option<TargetHandle>],
        world: &mut World,
    ) {
        if plates.is_empty() && self.caged.is_empty() && self.dropped.is_empty() {
            return;
        }
        let mut caged = BTreeMap::new();
        for actor in ai.iter().filter(|actor| !actor.mech.destroyed) {
            let p = actor.mech.position;
            if let Some(plate) = plates
                .iter()
                .find(|plate| plate.holds && plate.carries(p.x, p.y, p.z))
            {
                caged.insert(actor.actor_index, plate.top);
            }
        }
        for (index, top) in &self.caged {
            if !caged.contains_key(index) {
                self.dropped.insert(*index, *top);
            }
        }
        self.caged = caged;
        let mut landed = Vec::new();
        for (&index, &top) in &self.dropped {
            let Some(actor) = ai.iter().find(|actor| actor.actor_index == index) else {
                landed.push(index);
                continue;
            };
            if actor.mech.destroyed {
                landed.push(index);
                continue;
            }
            if actor.mech.supported && actor.mech.position.y < top - SUPPORT_BAND {
                landed.push(index);
                if rule.corrected()
                    && let Some(handle) = handles.get(index).copied().flatten()
                    && let Some(flags) = world.flags(handle)
                {
                    world.set_flags(handle, flags.without(ContactFlags::LOCAL_PLAYER_EXCLUDED));
                    self.shown.push((index, tick));
                }
            }
        }
        for index in landed {
            self.dropped.remove(&index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plate(holds: bool) -> Plate {
        Plate {
            min_x: -250.0,
            max_x: 250.0,
            min_z: -250.0,
            max_z: 250.0,
            top: 205_050.0,
            holds,
        }
    }

    /// A Mech's feet on the plate's top are carried; beside it, far above
    /// it or on the ice under it are not.
    #[test]
    fn a_plate_carries_what_stands_on_its_top() {
        let p = plate(true);
        assert!(p.carries(0.0, 205_050.0, 0.0));
        assert!(p.carries(200.0, 205_600.0, -200.0));
        assert!(!p.carries(300.0, 205_050.0, 0.0), "beside it");
        assert!(!p.carries(0.0, 206_100.0, 0.0), "over a band above it");
        assert!(!p.carries(0.0, 199_776.0, 0.0), "on the ice under it");
    }

    fn merc() -> AiActor {
        use crate::damage::SectionDurability;
        use crate::mech::{ChassisSpec, MechState, SECTION_COUNT};
        let spec = ChassisSpec {
            tonnage: 50,
            movement: 5,
            jump: 0,
            base_cooling: 10,
            actor_class: 1,
            torso_pan_limit_degrees: 90.0,
            collision_radius: 750.0,
            vertical_extent: 760.0,
            rest_height: 0.0,
            model_floor: 0.0,
            wreck_floor: 0.0,
            sections: [SectionDurability {
                front_armor: 10.0,
                rear_armor: 10.0,
                internal: 10.0,
            }; SECTION_COUNT],
            ammunition: Vec::new(),
            weapons: Vec::new(),
            critical_slots: Default::default(),
            section_metadata: [0; SECTION_COUNT],
            durability_scale: 1.0,
            armour_multiplier: 1.0,
        };
        AiActor::new(
            MechState::new(spec, crate::movement::ClassicGravity::default()),
            1,
            1,
        )
    }

    /// **A Merc Mech caged, dropped and shown**: standing on a holding
    /// plate it is caged and hidden from the player; once the plate lets go
    /// it is no longer caged and still hidden; standing on the ice a band
    /// below the plate it loses `0x0800` and keeps `0x0400`. Under the rules
    /// before it stays hidden.
    #[test]
    fn a_dropped_mech_is_shown_once_it_lands() {
        use crate::movement::Vector3;
        use crate::world::ActorObject;
        for rule in [Spa2Repairs::Corrected, Spa2Repairs::Before] {
            let mut world = World::new();
            let object = |flags| ActorObject {
                position: Vector3::default(),
                flags,
                group: 1,
                allegiance: None,
                group_leader_is_player: false,
                is_player: false,
                chassis_extent: 0.0,
                ai_state: 0,
                working_target: 0,
                heading_degrees: 0.0,
                present: true,
                discovered_by: 0,
            };
            let player = world
                .push_actor(object(ContactFlags(0x0400)))
                .expect("room");
            let hidden = world
                .push_actor(object(ContactFlags(0x0C00)))
                .expect("room");
            let handles = [Some(player), Some(hidden)];
            let mut ai = vec![merc()];
            let mut drops = CageDrops::default();
            let at = |ai: &mut Vec<AiActor>, y: f32, supported: bool| {
                ai[0].mech.position = Vector3 { x: 0.0, y, z: 0.0 };
                ai[0].mech.supported = supported;
            };
            at(&mut ai, 205_050.0, true);
            drops.step(rule, 1, &[plate(true)], &ai, &handles, &mut world);
            assert!(drops.caged(1), "on the holding plate");
            at(&mut ai, 205_040.0, false);
            drops.step(rule, 2_731, &[plate(false)], &ai, &handles, &mut world);
            assert!(!drops.caged(1), "let go");
            assert_eq!(world.flags(hidden), Some(ContactFlags(0x0C00)));
            at(&mut ai, 204_000.0, false);
            drops.step(rule, 3_000, &[plate(false)], &ai, &handles, &mut world);
            assert_eq!(world.flags(hidden), Some(ContactFlags(0x0C00)), "falling");
            at(&mut ai, 199_776.0, true);
            drops.step(rule, 3_812, &[plate(false)], &ai, &handles, &mut world);
            match rule {
                Spa2Repairs::Corrected => {
                    assert_eq!(world.flags(hidden), Some(ContactFlags(0x0400)), "shown");
                    assert_eq!(drops.shown, [(1, 3_812)]);
                }
                Spa2Repairs::Before => {
                    assert_eq!(world.flags(hidden), Some(ContactFlags(0x0C00)), "hidden");
                    assert!(drops.shown.is_empty());
                }
            }
            assert_eq!(
                world.flags(player),
                Some(ContactFlags(0x0400)),
                "nothing else"
            );
        }
    }
}
