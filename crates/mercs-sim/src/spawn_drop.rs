//! **Spawns set on the ground** (wave 5's G10; the owner's note 1 of stage
//! 7: "On gra1scn1 all enemy mechs and vehicles fall out of the sky at
//! mission start, about 300 m up. Is this a bug? we should fix this either
//! way, and for any other missions that exhibit this behaviour also").
//!
//! **What both builds do.** The group placement writes the marker's height
//! and asks for no ground (16-bit `0x10040733` into `0x1002A44B`, which
//! stores the anchor's `X, Y, Z` and heading at `+0x50..+0x60`, then each
//! member through `0x1002A57C`, `0x1005A79B`, `0x1005AACC`, `0x1005AF3D`;
//! 8-bit `0x1002E5C0` into `0x1001DFE0`, `Y` stored to `+0x54` for every
//! member): no support query in either. The physical update runs from the
//! first frame, and its support test supports an actor only with its feet at
//! or under the surface and takes a candidate only within ten metres of the
//! query (`docs/behavior/mech-movement.md`; [`crate::support`]), so an actor
//! placed higher falls by the map's gravity until it lands. Titanium's
//! archive raised the enemy markers of gra1, gra2, gra4, iva3 and mou1 by
//! 200 to 300 m over the 1997 8-bit archive's, and the 40 `mis` scenes'
//! player start from 0 to 100 m; the research read
//! (`stage8-gra1-spawns-sides.md`) counted 149 actors more than 3 m up in
//! 62 of the 108 scenes. This project reproduced the drop exactly.
//!
//! **A correction in both presets** (the coordinator's call under the
//! owner's "fix this either way"; `RULE` version 46, a placeholder):
//! [`SpawnDrop::OnSupport`] sets every ground actor and the player down on
//! the support under its spawn, before its first update, by the runtime's own
//! support query, so a remade sheet, the ground relief and spa2's cage plates
//! (G8) all count, and spa2's Merc Mechs stay standing in their cages until
//! the cage lets them go (G9's drop is untouched). **Down only**, and only an
//! actor that would fall: one already within the ground-follow band of its
//! surface ([`GROUND_FOLLOW_BAND`]), or under it, is left to the runtime's
//! own rule exactly as before. A flyer or a DropShip (raw classes 2 and 8,
//! whose height is their class's rule, not a fall) and an emplacement (class
//! 3, which never translates) keep their authored height; a path task's
//! craft is not an actor and is not touched.
//!
//! [`SpawnDrop::Fall`] leaves every actor where its marker put it: the
//! original's drop, every recording made before version 46, and
//! `MERCS_SPAWN_DROP=fall`.

use crate::mech::MechState;
use crate::mission_runtime::{AiActor, Who};
use crate::movement::GROUND_FOLLOW_BAND;
use crate::support::SupportSurface;

/// **What a spawn above its ground does at mission start.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpawnDrop {
    /// Both builds': it stays at its marker's height and falls from the
    /// first update. Every recording made before `RULE` version 46.
    Fall,
    /// The correction: set down on its support before its first update.
    #[default]
    OnSupport,
}

impl SpawnDrop {
    /// Whether spawns are set down.
    #[must_use]
    pub fn settles(self) -> bool {
        self == Self::OnSupport
    }
}

/// **One actor set down at the start**: who it is (a pilot or an AI
/// slot), and its position's height as placed and as set down, world
/// units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetDown {
    pub slot: Who,
    pub from: f32,
    pub to: f32,
}

impl SetDown {
    /// How far it would have fallen, world units.
    #[must_use]
    pub fn drop(&self) -> f32 {
        self.from - self.to
    }
}

/// **Whether `mech` is one the start sets down**: one whose height gravity
/// integrates (every raw class but 2 and 8, [`crate::movement::classic_vertical_rule`])
/// and that translates (not class 3), not destroyed.
#[must_use]
pub fn is_ground_actor(mech: &MechState) -> bool {
    !matches!(mech.spec.actor_class, 2 | 8) && !mech.is_emplacement()
}

/// **The surface `mech` would be set down on**, if it would fall: the
/// support under the point the runtime asks at
/// ([`MechState::support_query`]), by [`SupportSurface::settling_height`],
/// when its feet stand more than [`GROUND_FOLLOW_BAND`] over it. `None` for
/// an actor the start leaves alone.
#[must_use]
pub fn surface_under(mech: &MechState, support: &SupportSurface) -> Option<f32> {
    if !is_ground_actor(mech) || mech.destroyed {
        return None;
    }
    let at = mech.support_query();
    let surface = support.settling_height(at.x, at.z, at.y);
    let feet = mech.position.y - mech.resting_height() - surface;
    (feet > GROUND_FOLLOW_BAND).then_some(surface)
}

/// **Set every ground actor and every pilot down** under
/// [`SpawnDrop::OnSupport`]; nothing under [`SpawnDrop::Fall`]. What it set
/// down, in order: the pilots first, in slot order, then the AI slots.
///
/// Run once, on the first step, after the path tasks have put their moving
/// surfaces where the first tick has them (spa2's cage plates) and before
/// anything integrates.
pub fn settle<'a>(
    rule: SpawnDrop,
    support: &SupportSurface,
    pilots: impl IntoIterator<Item = &'a mut MechState>,
    ai: &mut [AiActor],
) -> Vec<SetDown> {
    let mut set = Vec::new();
    if !rule.settles() {
        return set;
    }
    let mut one = |slot: Who, mech: &mut MechState| {
        if let Some(surface) = surface_under(mech, support) {
            let from = mech.position.y;
            mech.set_down(surface);
            set.push(SetDown {
                slot,
                from,
                to: mech.position.y,
            });
        }
    };
    for (p, mech) in pilots.into_iter().enumerate() {
        one(Who::Pilot(p), mech);
    }
    for (slot, actor) in ai.iter_mut().enumerate() {
        one(Who::Ai(slot), &mut actor.mech);
    }
    set
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage::SectionDurability;
    use crate::mech::{ChassisSpec, SECTION_COUNT};
    use crate::movement::ClassicGravity;
    use crate::movement::Vector3;
    use crate::support::SupportBox;

    fn spec(actor_class: i32) -> ChassisSpec {
        ChassisSpec {
            tonnage: 50,
            movement: 4,
            jump: 0,
            base_cooling: 10,
            actor_class,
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
        }
    }

    fn at(actor_class: i32, x: f32, y: f32, z: f32) -> MechState {
        let mut mech = MechState::new(spec(actor_class), ClassicGravity::default());
        mech.position = Vector3 { x, y, z };
        mech.motion_y.position = y;
        mech
    }

    /// gra1's plateau, as far as this needs: a box topped at 3,362 over
    /// `x, z` in `-60,000..60,000`, and a ledge topped at 27,500 over a small
    /// square at `(10,000, 10,000)`.
    fn gra1() -> SupportSurface {
        SupportSurface::new(
            vec![
                SupportBox {
                    min_x: -60_000.0,
                    max_x: 60_000.0,
                    min_z: -60_000.0,
                    max_z: 60_000.0,
                    top: 3_362.0,
                },
                SupportBox {
                    min_x: 9_000.0,
                    max_x: 11_000.0,
                    min_z: 9_000.0,
                    max_z: 11_000.0,
                    top: 27_500.0,
                },
            ],
            Vec::new(),
        )
    }

    /// **gra1's Crab, 246 m up, is set on the plateau; under the drop it is
    /// left at its marker.** One in band over a ledge 5 m below lands on the
    /// ledge, not the plateau, as the fall would.
    #[test]
    fn a_raised_spawn_is_set_on_the_surface_it_would_land_on() {
        let support = gra1();
        let mut player = at(1, 0.0, 3_362.0, 0.0);
        let mut ai = vec![
            AiActor::new(at(1, -1_000.0, 28_000.0, 0.0), 1, 1),
            AiActor::new(at(1, 10_000.0, 28_000.0, 10_000.0), 1, 1),
        ];
        assert!(settle(SpawnDrop::Fall, &support, [&mut player], &mut ai).is_empty());
        assert_eq!(ai[0].mech.position.y, 28_000.0, "the drop leaves it");
        let set = settle(SpawnDrop::OnSupport, &support, [&mut player], &mut ai);
        assert_eq!(
            set,
            vec![
                SetDown {
                    slot: Who::Ai(0),
                    from: 28_000.0,
                    to: 3_362.0
                },
                SetDown {
                    slot: Who::Ai(1),
                    from: 28_000.0,
                    to: 27_500.0
                },
            ],
            "the player stood on the plateau already"
        );
        for actor in &ai {
            assert!(actor.mech.supported);
            assert_eq!(actor.mech.motion_y.velocity, 0.0);
            assert_eq!(actor.mech.motion_y.position, actor.mech.position.y);
        }
    }

    /// **Only an actor that would fall**: one within the ground-follow band
    /// of its surface, or under a surface in band, is the runtime's as
    /// before; a flyer, a DropShip and an emplacement keep their height.
    #[test]
    fn the_band_the_flyers_and_the_emplacements_are_left_alone() {
        let support = gra1();
        let mut player = at(1, 0.0, 3_362.0 + GROUND_FOLLOW_BAND, 0.0);
        let mut ai = vec![
            AiActor::new(at(1, 0.0, 3_362.0 - 400.0, 0.0), 1, 1),
            AiActor::new(at(2, 0.0, 40_000.0, 0.0), 1, 1),
            AiActor::new(at(8, 0.0, 30_000.0, 0.0), 1, 1),
            AiActor::new(at(3, 0.0, 4_000.0, 0.0), 1, 1),
        ];
        let set = settle(SpawnDrop::OnSupport, &support, [&mut player], &mut ai);
        assert!(set.is_empty(), "{set:?}");
        // A vehicle (class 4) is a ground actor; so is a helicopter (class
        // 5), whose frame rests on the ground.
        let mut tank = vec![
            AiActor::new(at(4, 0.0, 9_000.0, 0.0), 1, 1),
            AiActor::new(at(5, 0.0, 9_000.0, 0.0), 1, 1),
        ];
        let set = settle(SpawnDrop::OnSupport, &support, [&mut player], &mut tank);
        assert_eq!(set.len(), 2);
        assert!(tank.iter().all(|a| a.mech.position.y == 3_362.0));
    }

    /// **A spawn over nothing comes down to the floor plane**, as the fall
    /// does: the `mis` scenes' player, authored 100 m up.
    #[test]
    fn a_spawn_over_nothing_comes_down_to_the_floor() {
        let support = SupportSurface::new(Vec::new(), Vec::new());
        let mut player = at(1, 0.0, 10_000.0, 0.0);
        let set = settle(SpawnDrop::OnSupport, &support, [&mut player], &mut []);
        assert_eq!(
            set,
            vec![SetDown {
                slot: Who::Pilot(0),
                from: 10_000.0,
                to: 0.0
            }]
        );
        assert_eq!(set[0].drop(), 10_000.0);
    }
}
