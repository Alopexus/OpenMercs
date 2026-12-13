//! **Each actor rests on its own ground** (Enhanced, `RULE` version 110,
//! ADR 0221; the owner's checklist 35). Two corrections in one rule, both
//! of an actor whose height is not a fall's:
//!
//! **A height-pinned actor stands on the plane.** On `mcc5scn1` "an hostile
//! aircraft seems to destroy itself not long after mission start". Raw
//! classes 2 and 8 set their own height (`MGEO` field 0, the class 8
//! controller: [`crate::movement::classic_vertical_rule`]), and both builds
//! always ask their ground at that height, find nothing within the support's
//! band and stand them on the floor plane
//! (`docs/behavior/non-mech-movement-classes.md`). Under
//! [`crate::actor_ground::ActorGround::Relief`] (`RULE` 105) the ground
//! over a relief basin is the basin's floor, so such an actor is no longer
//! supported there: its height stays pinned, but its fall's velocity grows
//! under gravity, its drive stops (it coasts on, away from its quarry), and
//! when the relief rises back to the band the whole fall is charged as one
//! landing. mcc5's STUKA took 360 damage that way 29 s in, credited to
//! nobody, and the player's "Enemy aircraft destroyed" succeeded. Under
//! [`ActorRest::Settled`] an actor whose class sets its height (not a
//! flyer's wreck let go to fall) asks the plane, as both builds give it;
//! every other actor keeps the flight's ground.
//!
//! **An emplacement is set on its surface at the start.** On `mcc3scn1`
//! "The Rebel Artilery units on top of the butte are each placed slightly
//! above the ground ... we should probably settle them properly on the
//! surface". An emplacement (raw class 3) never translates and the start's
//! settle ([`crate::spawn_drop`]) leaves it at its marker's height, as both
//! builds do: mcc3's three stand 0.79 m over the butte's top, lut3's three
//! 6.08 m over theirs, one of lut6's 0.77 m under (the census,
//! `spawn_ground::emplacement_census`). Under [`ActorRest::Settled`] each
//! one within [`EMPLACEMENT_DOWN`] over its surface or [`EMPLACEMENT_UP`]
//! under it is set down on it before its first update, beside the other
//! spawns; tra2scn1's turret parked 4 km up stays where its author put it.
//!
//! [`ActorRest::Before`] is both builds' and every recording made before
//! `RULE` version 110; Classic keeps it.

use crate::mech::MechState;
use crate::mission_runtime::{AiActor, Who};
use crate::movement::{ClassicVerticalRule, classic_vertical_rule};
use crate::spawn_drop::SetDown;
use crate::support::SupportSurface;

/// **Where a height-pinned actor and an emplacement rest.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActorRest {
    /// Both builds': a pinned actor asks the flight's ground, an
    /// emplacement stays at its marker's height. Every recording made
    /// before `RULE` version 110.
    #[default]
    Before,
    /// The owner's corrections: a pinned actor stands on the plane, an
    /// emplacement is set on its surface at the start.
    Settled,
}

/// The farthest over its surface an emplacement is set down, world units
/// (10 m): lut3's 6.08 m and less; not tra2's turret parked 4 km up.
pub const EMPLACEMENT_DOWN: f32 = 1_000.0;

/// The farthest under its surface an emplacement is raised, world units:
/// the ground-follow band (1 m).
pub const EMPLACEMENT_UP: f32 = crate::movement::GROUND_FOLLOW_BAND;

/// Nearer its surface than this, world units, an emplacement is left as
/// it stands.
pub const EMPLACEMENT_SLACK: f32 = 1.0;

/// **Whether `mech`'s class sets its height** and it is not a flyer's
/// wreck let go to fall: raw classes 2 and 8.
#[must_use]
pub fn height_pinned(mech: &MechState) -> bool {
    classic_vertical_rule(mech.spec.actor_class) != ClassicVerticalRule::Integrated
        && !mech.wreck_falls
}

/// **The ground `mech` asks under `rule`**: the plane for a height-pinned
/// actor under [`ActorRest::Settled`], the flight's `ground` otherwise.
#[must_use]
pub fn ground_for(
    rule: ActorRest,
    ground: crate::actor_ground::ActorGround,
    mech: &MechState,
) -> crate::actor_ground::ActorGround {
    if rule == ActorRest::Settled && height_pinned(mech) {
        crate::actor_ground::ActorGround::Plane
    } else {
        ground
    }
}

/// **The surface an emplacement is set on**, if it is one the start moves:
/// an emplacement, not destroyed, whose feet stand more than
/// [`EMPLACEMENT_SLACK`] off the surface under it and within
/// [`EMPLACEMENT_DOWN`] over it or [`EMPLACEMENT_UP`] under it.
#[must_use]
pub fn emplacement_surface(mech: &MechState, support: &SupportSurface) -> Option<f32> {
    if !mech.is_emplacement() || mech.destroyed {
        return None;
    }
    let at = mech.support_query();
    let surface = support.settling_height(at.x, at.z, at.y);
    let feet = mech.position.y - mech.resting_height() - surface;
    (feet.abs() > EMPLACEMENT_SLACK && (-EMPLACEMENT_UP..=EMPLACEMENT_DOWN).contains(&feet))
        .then_some(surface)
}

/// **Set the emplacements on their surfaces** under
/// [`ActorRest::Settled`]; nothing under [`ActorRest::Before`]. Run once on
/// the first step, with the other spawns' settle.
pub fn settle(rule: ActorRest, support: &SupportSurface, ai: &mut [AiActor]) -> Vec<SetDown> {
    let mut set = Vec::new();
    if rule != ActorRest::Settled {
        return set;
    }
    for (slot, actor) in ai.iter_mut().enumerate() {
        if let Some(surface) = emplacement_surface(&actor.mech, support) {
            let from = actor.mech.position.y;
            actor.mech.set_down(surface);
            set.push(SetDown {
                slot: Who::Ai(slot),
                from,
                to: actor.mech.position.y,
            });
        }
    }
    set
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor_ground::ActorGround;
    use crate::damage::SectionDurability;
    use crate::mech::{ChassisSpec, SECTION_COUNT};
    use crate::movement::{ClassicGravity, Vector3};

    fn mech(class: i32, y: f32) -> MechState {
        let spec = ChassisSpec {
            tonnage: 50,
            movement: 4,
            jump: 0,
            base_cooling: 10,
            actor_class: class,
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
        let mut mech = MechState::new(spec, ClassicGravity::default());
        mech.position = Vector3 {
            x: 100.0,
            y,
            z: 100.0,
        };
        mech.motion_y.position = y;
        mech
    }

    /// **The pinned classes ask the plane under the rule**, every other
    /// actor and a flyer's wreck let go the flight's ground; before the rule
    /// every actor the flight's.
    #[test]
    fn a_pinned_actor_asks_the_plane() {
        for class in [2, 8] {
            let flyer = mech(class, 4_399.0);
            assert!(height_pinned(&flyer));
            assert_eq!(
                ground_for(ActorRest::Settled, ActorGround::Relief, &flyer),
                ActorGround::Plane
            );
            assert_eq!(
                ground_for(ActorRest::Before, ActorGround::Relief, &flyer),
                ActorGround::Relief
            );
            let mut wreck = mech(class, 4_399.0);
            wreck.wreck_falls = true;
            assert_eq!(
                ground_for(ActorRest::Settled, ActorGround::Relief, &wreck),
                ActorGround::Relief
            );
        }
        for class in [1, 3, 4, 5, 6] {
            let walker = mech(class, 0.0);
            assert!(!height_pinned(&walker), "{class}");
            assert_eq!(
                ground_for(ActorRest::Settled, ActorGround::Relief, &walker),
                ActorGround::Relief
            );
        }
    }

    /// **An emplacement is set on its surface within the bounds**: mcc3's
    /// 0.79 m and lut3's 6.08 m down, lut6's 0.77 m up; not a centimetre's
    /// slack, not tra2's 4 km, not 1.5 m under, not another class.
    #[test]
    fn an_emplacement_is_set_on_its_surface_within_the_bounds() {
        let flat = SupportSurface::new(Vec::new(), Vec::new());
        for feet in [79.0, 608.4, -77.3, 2.0, 1_000.0, -100.0] {
            assert_eq!(
                emplacement_surface(&mech(3, feet), &flat),
                Some(0.0),
                "{feet}"
            );
        }
        for feet in [0.0, 0.5, -0.5, 1_000.5, 400_000.0, -150.0] {
            assert_eq!(emplacement_surface(&mech(3, feet), &flat), None, "{feet}");
        }
        assert_eq!(emplacement_surface(&mech(1, 79.0), &flat), None);
        let mut dead = mech(3, 79.0);
        dead.destroyed = true;
        assert_eq!(emplacement_surface(&dead, &flat), None);
    }
}
