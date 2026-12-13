//! **An actor in the air over a relief basin comes down on the relief, not
//! on the original's plane** (Enhanced, `RULE` version 105, ADR 0212; the
//! owner's checklist 25 note on `out4scn1`: "skating with the jump jets on
//! some terrain and then going airborne can result in the player's mech
//! entering a strange vertical offset state [...] the mech seems to land
//! 'on the ground' but is vertically offset strangely above or below the
//! actual terrain surface").
//!
//! **What both original builds do.** The physical update asks the support
//! query under the actor at the height it stands at (`0x100186B1`, from
//! `0x10039200`). The query is banded: it takes the highest candidate
//! within [`crate::support::SUPPORT_BAND`] (10 m) of that height and, with
//! none in band, answers the compiled floor plane,
//! [`crate::support::GROUND_PLANE`] (`0.0`). In the original the floor is
//! that plane and nothing lies under it, so an actor coming down with
//! nothing in band lands on the ground.
//!
//! **Why it fails under the relief.** Enhanced's relief (ADR 0048) digs
//! basins below the plane, as deep as 15 m on `out4scn1`. An actor in the
//! air over a basin is asked at its own height; while it is more than the
//! band over the basin's floor, nothing is in band and the query answers
//! the plane. The support test catches a falling actor within
//! [`crate::movement::GROUND_FOLLOW_BAND`] (a metre) of its ground, so
//! over a basin deeper than 9 m it is caught on the plane before the relief
//! comes into band:
//!
//! - over one 9 to 10 m deep it stands on the plane for a tick, the relief
//!   comes into band under it, and it falls again;
//! - over one more than 10 m deep it stays there, standing and walking on
//!   the plane, 10 to 15 m over the drawn ground, until the relief under it
//!   rises to within the band.
//!
//! The planted walk draws its feet on the ground under them
//! (`height_below`, no band), so the drawn body goes down to the relief
//! while the simulation, the chase camera and the cockpit stay on the
//! plane: the owner's Mech "far beneath the bottom of the screen" and his
//! damage doll "vertically offset very low". On `out4scn1` 12.8% of the
//! ground within 600 m of the start lies deep enough to catch a fall and
//! 8.0% deep enough to hold it.
//!
//! **The departure, Enhanced only.** Under [`ActorGround::Relief`], where
//! no candidate lies within the band, an actor's ground is the relief's own
//! height under it in place of the plane
//! ([`crate::support::SupportSurface::actor_ground_at`]); with a candidate
//! in band the answer is the banded query's as ever, and where the relief's
//! cell is flat or no relief is laid it is the plane as ever. So an actor
//! over a basin falls until the relief (or anything else) is under it in
//! band and lands there. Every actor's step takes it (the player's, the
//! AI's, a flyer's wreck let go to fall), and the AI's jump forecast
//! ([`crate::jump_landing`]), which steps the same update. `RULE` 104 is
//! the same cure for a shot's ground test ([`crate::shot_ground`]). Classic
//! has no relief, so its column ([`ActorGround::Plane`], both builds')
//! changes nothing there; every recording made before `RULE` version 105
//! and `MERCS_ACTOR_GROUND=plane` keep the plane.

/// What an actor's ground is where no surface is within the support's band
/// of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActorGround {
    /// **Both original builds'**: the support's banded query, the floor
    /// plane at `y = 0` where nothing lies within the band.
    #[default]
    Plane,
    /// **Enhanced's**: the relief's own height under the actor where
    /// nothing lies within the band.
    Relief,
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::ActorGround;
    use crate::damage::SectionDurability;
    use crate::mech::{ChassisSpec, MechInput, MechState, SECTION_COUNT};
    use crate::movement::{ClassicGravity, Vector3};
    use crate::relief::{ReliefField, ReliefSource, TILE_VERTICES};
    use crate::support::{GROUND_PLANE, SupportBox, SupportSurface};

    /// A relief at one height everywhere, in world units off the floor
    /// plane: below it, a basin; zero, the original's flat floor, which
    /// contributes nothing.
    struct Level(f64);

    impl ReliefSource for Level {
        fn tile_heights(&self, _: i64, _: i64) -> Vec<f64> {
            vec![self.0; TILE_VERTICES * TILE_VERTICES]
        }

        fn bound(&self) -> f64 {
            self.0.abs()
        }
    }

    fn over(level: f64) -> SupportSurface {
        let mut surface = SupportSurface::new(Vec::new(), Vec::new());
        surface.set_relief(Some(ReliefField::new(Arc::new(Level(level)))));
        surface
    }

    /// A 50 ton Mech, as [`crate::spawn_drop`]'s tests build one.
    fn spec() -> ChassisSpec {
        ChassisSpec {
            tonnage: 50,
            movement: 4,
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
        }
    }

    /// A Mech let fall from `y` over `surface` under `rule`, from rest, its
    /// throttle closed: its feet's height each time it goes from the air to
    /// standing, over ten seconds.
    fn fall(surface: &SupportSurface, rule: ActorGround, y: f32) -> Vec<f32> {
        let mut mech = MechState::new(spec(), ClassicGravity::default());
        let rest = mech.resting_height();
        mech.position = Vector3 {
            x: 100.0,
            y: y + rest,
            z: 100.0,
        };
        mech.motion_y.position = mech.position.y;
        mech.motion_y.velocity = 0.0;
        mech.supported = false;
        let input = MechInput::default();
        let (mut landings, mut airborne) = (Vec::new(), true);
        for _ in 0..(10 * 181) {
            mech.step_over_support(&input, 1, |at| {
                surface.actor_ground_at(at.x, at.z, at.y, rule)
            });
            if mech.supported && airborne {
                landings.push(mech.position.y - rest);
            }
            airborne = !mech.supported;
        }
        landings
    }

    /// **The query**: under the plane rule both builds' banded answer;
    /// under the relief rule the relief where nothing is in band, and the
    /// banded answer where something is.
    #[test]
    fn the_relief_answers_only_where_nothing_is_in_band() {
        let basin = over(-1_500.0);
        // 15 m over the basin floor: nothing in band.
        assert_eq!(basin.height_at(0.0, 0.0, 0.0), GROUND_PLANE);
        assert_eq!(
            basin.actor_ground_at(0.0, 0.0, 0.0, ActorGround::Plane),
            GROUND_PLANE
        );
        assert_eq!(
            basin.actor_ground_at(0.0, 0.0, 0.0, ActorGround::Relief),
            -1_500.0
        );
        // 9 m over it: in band, the same answer under both.
        for rule in [ActorGround::Plane, ActorGround::Relief] {
            assert_eq!(basin.actor_ground_at(0.0, 0.0, -600.0, rule), -1_500.0);
        }
        // A box in band wins under both, as in the banded query.
        let mut boxed = SupportSurface::new(
            vec![SupportBox {
                min_x: -50.0,
                max_x: 50.0,
                min_z: -50.0,
                max_z: 50.0,
                top: -300.0,
            }],
            Vec::new(),
        );
        boxed.set_relief(Some(ReliefField::new(Arc::new(Level(-1_500.0)))));
        for rule in [ActorGround::Plane, ActorGround::Relief] {
            assert_eq!(boxed.actor_ground_at(0.0, 0.0, 0.0, rule), -300.0);
        }
        // No relief, or a flat one: the plane under both.
        for surface in [SupportSurface::default(), over(0.0)] {
            for rule in [ActorGround::Plane, ActorGround::Relief] {
                assert_eq!(surface.actor_ground_at(0.0, 0.0, 500.0, rule), GROUND_PLANE);
            }
        }
    }

    /// **The owner's fault and its fix**: a Mech let fall from 20 m over
    /// the plane, over a basin 12 m deep, is caught on the plane under the
    /// plane rule and stays there; under the relief rule it lands once, on
    /// the basin's floor.
    #[test]
    fn a_fall_over_a_deep_basin_lands_on_the_relief_not_the_plane() {
        let basin = over(-1_200.0);
        let plane = fall(&basin, ActorGround::Plane, 2_000.0);
        assert_eq!(plane.len(), 1, "{plane:?}");
        assert!((plane[0] - GROUND_PLANE).abs() < 1e-3, "{plane:?}");

        let relief = fall(&basin, ActorGround::Relief, 2_000.0);
        assert_eq!(relief.len(), 1, "{relief:?}");
        assert!((relief[0] + 1_200.0).abs() < 1e-3, "{relief:?}");
    }

    /// **And over a basin within a metre of the band**: under the plane
    /// rule it is caught on the plane, the relief comes into band and it
    /// falls again (two landings, the first 9.5 m over the ground); under
    /// the relief rule it lands once, on the relief.
    #[test]
    fn a_fall_over_a_basin_at_the_band_s_edge_lands_once() {
        let basin = over(-950.0);
        let plane = fall(&basin, ActorGround::Plane, 2_000.0);
        assert_eq!(plane.len(), 2, "{plane:?}");
        assert!((plane[0] - GROUND_PLANE).abs() < 1e-3, "{plane:?}");
        assert!((plane[1] + 950.0).abs() < 1e-3, "{plane:?}");

        let relief = fall(&basin, ActorGround::Relief, 2_000.0);
        assert_eq!(relief.len(), 1, "{relief:?}");
        assert!((relief[0] + 950.0).abs() < 1e-3, "{relief:?}");
    }

    /// **A basin within the band, a rise, the flat floor and no relief do
    /// not change**: the same landings under both rules, tick for tick.
    #[test]
    fn shallower_ground_is_unchanged() {
        for (surface, from) in [
            (over(-800.0), 2_000.0),
            (over(-1_500.0), -600.0),
            (over(700.0), 2_000.0),
            (over(0.0), 2_000.0),
            (SupportSurface::default(), 2_000.0),
        ] {
            let plane = fall(&surface, ActorGround::Plane, from);
            let relief = fall(&surface, ActorGround::Relief, from);
            assert_eq!(plane, relief, "from {from}");
            assert_eq!(plane.len(), 1, "from {from}: {plane:?}");
        }
    }
}
