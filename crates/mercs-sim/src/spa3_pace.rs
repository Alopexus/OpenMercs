//! **spa3's pace: every actor in its cave at the ground maps' speed** (wave
//! 5, R17; the owner's Q2 of stage 11: "We may want to do something about
//! the absurd speed that everything moves at on spa3 in particular, it also
//! affects spa1 and spa2, however it's more agreeable for those missions
//! than it is within the tiny cave of spa3, so we may want to make a rule
//! change exception for both enhanced and classic modes on that particular
//! map").
//!
//! **What both builds do, and this project with them.** The three space
//! stations' planets (`spa1plt1` to `spa3plt1`) author `PLNT +0x08` 19,660,
//! 0.3 g. Both builds take one gravity for the whole mission from it (16-bit
//! `0x10070F49`-`0x10070F58`: `stored * 2^-16 * 0.0296` into `[0x10090148]`;
//! 8-bit `0x1006404D`-`0x10064061`: `stored * 0x794` in 16.16 into
//! `[0x1006EE30]`), and its multiplier, the gravity over 0.0296 (16-bit
//! `0x1001F56E`-`0x1001F57A` into `[0x1009014C]`; 8-bit
//! `0x10015F5F`-`0x10015F73` into `[0x1006EE34]`). The spawn path every
//! actor takes divides its movement capacity by the multiplier once
//! (16-bit `fdiv [0x1009014C]` at `0x10038545`; 8-bit `idiv [0x1006EE34]` at
//! `0x10028EEB`), so on a 0.3 g map every walk, run, jet in plan and flying
//! craft is 3.33 times its ground speed, its acceleration with it (the
//! drive's 90.5-tick ramp is per chassis, not per map), and it falls, and
//! its jets fight, a 0.3 g. Neither build changes its tick pace by map (the
//! clock update's eight-times and quarter modifiers are a console command
//! and a flag with no writer: 16-bit `0x10015F3D`, `[0x100A6650]` written
//! only at `0x10027572`, `[0x100A6654]` never; 8-bit `0x1000FB55`,
//! `[0x100836C0]` written only at `0x1001BBF4`, `[0x100836C4]` never). This
//! project does the same ([`crate::movement::classic_movement_capacity`],
//! [`crate::actor_gravity`]): its pace on the space maps is the original's.
//!
//! **The departure** (both presets; `RULE` version 69, a placeholder): on
//! spa3scn1 alone ([`SCENES`]), every actor's capacity is divided by another
//! gravity ([`Spa3Pace::pace_gravity`]): under [`Spa3Pace::Ground`] the
//! 1.0 g of a ground map, so every walk, run, jet in plan and craft there
//! moves at 0.3 of the original's speed, the ground maps' pace; under
//! [`Spa3Pace::Percent`] a stated share of the original's. What falls,
//! climbs on its jets or drops a shot keeps the station's 0.3 g
//! ([`crate::mech::MechState::gravity`]). spa1scn1, spa2scn1 and every other
//! map are unchanged, as is a random contract on a station's planet (its
//! own world, not spa3's cave). [`Spa3Pace::Original`] is both builds'.

use crate::mech::MechState;
use crate::mission_runtime::AiActor;
use crate::movement::ClassicGravity;

/// The missions the exception covers: spa3's cave.
pub const SCENES: [&str; 1] = ["spa3scn1"];

/// **How fast spa3's actors move**, against both builds' pace there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spa3Pace {
    /// Both builds': every actor's capacity divided by the map's 0.3 g, 3.33
    /// times its ground speed. Every recording made before `RULE` version
    /// 69.
    Original,
    /// The owner's exception, both presets: divided by 1.0 g, as on a ground
    /// map, so 0.3 of the original's speed on spa3 (`0.299988`, the
    /// station's authored multiplier).
    #[default]
    Ground,
    /// A share of the original's speed on spa3, in hundredths (2 to 99): a
    /// lever's trial. 30 is within 0.004% of [`Self::Ground`].
    Percent(u8),
}

impl Spa3Pace {
    /// **The gravity every actor's capacity is divided by on `scene`**, for
    /// a mission whose own is `map`: `None` (the map's, both builds') off
    /// spa3 and under [`Self::Original`].
    #[must_use]
    pub fn pace_gravity(self, scene: &str, map: ClassicGravity) -> Option<ClassicGravity> {
        if !SCENES.iter().any(|s| s.eq_ignore_ascii_case(scene)) {
            return None;
        }
        match self {
            Self::Original => None,
            Self::Ground => Some(ClassicGravity::MULTIPLIER_ONE),
            // capacity / (multiplier * 100 / p) = capacity / multiplier * p / 100.
            Self::Percent(p) => Some(ClassicGravity::from_magnitude(
                map.magnitude() * 100.0 / f32::from(p.max(1)),
            )),
        }
    }

    /// Whether spa3's actors move at anything but both builds' pace.
    #[must_use]
    pub fn changes(self) -> bool {
        self != Self::Original
    }
}

/// **Hand every pilot and every AI actor `pace`** (the runtime's
/// `pace_gravity`), every step before anything integrates, so an actor
/// added since the last (a lance mate the career seats) never takes a step
/// at another pace. `None` restores both builds'.
pub fn apply<'a>(
    pace: Option<ClassicGravity>,
    pilots: impl IntoIterator<Item = &'a mut MechState>,
    ai: &mut [AiActor],
) {
    for mech in pilots {
        mech.pace = pace;
    }
    for actor in ai {
        actor.mech.pace = pace;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage::SectionDurability;
    use crate::mech::{ChassisSpec, MechInput, SECTION_COUNT};
    use crate::movement::{CLASSIC_THROTTLE_FULL_SCALE, classic_movement_capacity};

    /// spa3's planet, `PLNT +0x08` 19,660.
    fn spa3() -> ClassicGravity {
        ClassicGravity::from_authored(19_660)
    }

    fn chassis(movement: i32, jump: i32) -> ChassisSpec {
        ChassisSpec {
            tonnage: 65,
            movement,
            jump,
            base_cooling: 10,
            actor_class: 1,
            torso_pan_limit_degrees: 90.0,
            collision_radius: 750.0,
            vertical_extent: 1_000.0,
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

    /// Its top speed in plan at full throttle on flat ground, units a tick.
    fn top_speed(mut mech: MechState) -> f32 {
        let full = MechInput {
            throttle: 1.0,
            ..MechInput::default()
        };
        for _ in 0..3_000 {
            mech.step(&full, 1);
        }
        mech.motion_x.velocity.hypot(mech.motion_z.velocity)
    }

    /// **Only spa3, and only off the original's**: spa1, spa2 and a ground
    /// map take none; the percent is the share of the map's.
    #[test]
    fn the_exception_is_spa3_s_alone() {
        for scene in ["spa1scn1", "spa2scn1", "sig2scn1", "ranDscn1"] {
            for pace in [Spa3Pace::Ground, Spa3Pace::Percent(50)] {
                assert_eq!(pace.pace_gravity(scene, spa3()), None, "{scene}");
            }
        }
        assert_eq!(Spa3Pace::Original.pace_gravity("spa3scn1", spa3()), None);
        assert_eq!(
            Spa3Pace::Ground.pace_gravity("SPA3SCN1", spa3()),
            Some(ClassicGravity::MULTIPLIER_ONE)
        );
        let half = Spa3Pace::Percent(50)
            .pace_gravity("spa3scn1", spa3())
            .expect("a pace");
        let ratio = classic_movement_capacity(4, half) / classic_movement_capacity(4, spa3());
        assert!((ratio - 0.5).abs() < 1e-6, "{ratio}");
        assert!(!Spa3Pace::Original.changes());
        assert!(Spa3Pace::Ground.changes());
    }

    /// **The ground maps' speed, the station's fall**: a movement-4 chassis
    /// on spa3 at full throttle runs 21.98 units a tick under both builds'
    /// pace and 6.59 under the exception, as on a 1 g map; it falls at
    /// 0.3 g under both.
    #[test]
    fn spa3_s_actors_walk_at_the_ground_s_pace_and_fall_at_the_station_s() {
        let mut original = MechState::new(chassis(4, 4), spa3());
        let mut paced = original.clone();
        let mut ground = MechState::new(chassis(4, 4), ClassicGravity::MULTIPLIER_ONE);
        apply(None, [&mut original], &mut []);
        apply(
            Spa3Pace::Ground.pace_gravity("spa3scn1", spa3()),
            [&mut paced],
            &mut [],
        );
        assert_eq!(paced.pace_gravity(), ClassicGravity::MULTIPLIER_ONE);
        assert_eq!(paced.gravity, spa3());
        let expected = classic_movement_capacity(4, spa3()) * CLASSIC_THROTTLE_FULL_SCALE;
        assert!((expected - 21.98).abs() < 0.01, "{expected}");
        assert!((top_speed(original.clone()) - expected).abs() < 0.01);
        let at_ground = top_speed(ground.clone());
        assert!((at_ground - 6.59).abs() < 0.01, "{at_ground}");
        assert!((top_speed(paced.clone()) - at_ground).abs() < 1e-4);
        // A fall from 30 m: the station's 0.3 g, paced or not.
        let fall = |mech: &mut MechState| {
            mech.position.y = 3_000.0;
            let mut ticks = 0;
            while mech.position.y > 0.0 && ticks < 10_000 {
                mech.step(&MechInput::default(), 1);
                ticks += 1;
            }
            ticks
        };
        let (o, p, g) = (fall(&mut original), fall(&mut paced), fall(&mut ground));
        assert_eq!(o, p, "the fall is the station's under the exception");
        assert!(o > g, "0.3 g falls slower than 1 g ({o} against {g})");
    }
}
