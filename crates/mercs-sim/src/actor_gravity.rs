//! **Every AI actor runs on its map's gravity** (wave 5's G9; the owner's
//! Q20 of stage 7: "The last two aerotech fighters also take a very long
//! time to get to the fight currently, that might need to be improved as
//! well").
//!
//! Both builds read one gravity for the whole mission. The physical update
//! takes the per-map global for every actor's fall (16-bit `[0x10090148]`,
//! read at `0x10038940` and its siblings; 8-bit `[0x1006EE30]`, read at
//! `0x10029128` and its siblings), and the spawn path divides **every**
//! actor's movement capacity by the map's multiplier once, right after it
//! copies the actor's AI configuration (16-bit `fdiv [0x1009014C]` at
//! `0x10038545`, after `0x10007F35`; 8-bit `idiv [0x1006EE34]` at
//! `0x10028EEB`, after `0x100050B0`). The jump's terminal climb is a per-map
//! global too (`PLNT +0x28`). See `docs/behavior/mech-movement.md`, *Gravity
//! scales movement, and a light world is fast*.
//!
//! This project keeps both on each Mech (`MechState::gravity`,
//! `MechState::climb_divisor`), and the mission assembly set them on the
//! AI actors **before it installed them** (`runtime.ai = ai` comes after the
//! loop, since `cd75eab4` of 2026-08-22): so every AI actor ran on the
//! compiled 1.0 and 100,000 while the player ran on the map's. On spa2scn1
//! (0.3) that left its two Merc fighters (`ARO02STD`, movement 4) at 6.59
//! units a tick, 12 m/s, where both builds fly them at 21.98, and its Merc
//! Mechs falling at 1 g. 47 of the 68 maps author a multiplier other than
//! 1.0 (0.3 to 1.2).
//!
//! **A recovery, both presets** (`RULE` version 43, a placeholder):
//! [`ActorGravity::Map`] hands every AI actor the mission's gravity and
//! climb divisor at every step, whoever spawned it (the archive's groups
//! and the career's lance alike); [`ActorGravity::Standard`] leaves each
//! actor what it was built with, which is what a recording made before
//! version 43 was flown with.

use crate::mission_runtime::AiActor;
use crate::movement::ClassicGravity;

/// **Which gravity the AI actors run on.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActorGravity {
    /// As this project ran before `RULE` version 43: each AI actor keeps
    /// the gravity and climb divisor it was built with, the compiled 1.0 and
    /// 100,000 for every one the mission or the career spawns.
    Standard,
    /// Both builds': the map's, for every actor.
    #[default]
    Map,
}

impl ActorGravity {
    /// Whether the actors take the map's.
    #[must_use]
    pub fn from_map(self) -> bool {
        self == Self::Map
    }
}

/// **Hand every AI actor the map's `gravity` and `climb_divisor`** under
/// [`ActorGravity::Map`]; nothing under [`ActorGravity::Standard`].
///
/// Run every step before anything integrates, so an actor added since the
/// last (a lance mate the career seats) never takes one step on another
/// world's gravity. The movement capacity is derived from the gravity on
/// each control update (`movement::classic_movement_capacity`), so this is
/// the original's one division at spawn.
pub fn apply(rule: ActorGravity, gravity: ClassicGravity, climb_divisor: f32, ai: &mut [AiActor]) {
    if !rule.from_map() {
        return;
    }
    for actor in ai {
        actor.mech.gravity = gravity;
        actor.mech.climb_divisor = climb_divisor;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage::SectionDurability;
    use crate::mech::{ChassisSpec, MechState, SECTION_COUNT};
    use crate::movement::{CLIMB_CORRECTION_DIVISOR, classic_movement_capacity};

    /// spa2's Merc fighter as far as this needs: class 2, `ARO02STD`'s
    /// movement 4.
    fn fighter() -> AiActor {
        let spec = ChassisSpec {
            tonnage: 50,
            movement: 4,
            jump: 0,
            base_cooling: 10,
            actor_class: 2,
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
        AiActor::new(MechState::new(spec, ClassicGravity::default()), 4, 3)
    }

    /// **spa2's fighters fly at the map's speed**: movement 4 at 0.3 is
    /// 21.98 units a tick at full throttle, not the 6.59 of the compiled
    /// 1.0; under the rule before, the actor keeps what it was built with.
    #[test]
    fn the_map_s_gravity_reaches_every_ai_actor() {
        let spa2 = ClassicGravity::from_authored(19_660);
        let mut ai = vec![fighter(), fighter()];
        apply(ActorGravity::Standard, spa2, 50_000.0, &mut ai);
        for actor in &ai {
            assert_eq!(actor.mech.gravity, ClassicGravity::default());
            assert_eq!(actor.mech.climb_divisor, CLIMB_CORRECTION_DIVISOR);
        }
        apply(ActorGravity::Map, spa2, 50_000.0, &mut ai);
        for actor in &ai {
            assert_eq!(actor.mech.gravity, spa2);
            assert_eq!(actor.mech.climb_divisor, 50_000.0);
            let full = classic_movement_capacity(actor.mech.spec.movement, actor.mech.gravity)
                * crate::movement::CLASSIC_THROTTLE_FULL_SCALE;
            assert!((full - 21.98).abs() < 0.01, "{full}");
        }
        let standard = classic_movement_capacity(4, ClassicGravity::default())
            * crate::movement::CLASSIC_THROTTLE_FULL_SCALE;
        assert!((standard - 6.59).abs() < 0.01, "{standard}");
    }
}
