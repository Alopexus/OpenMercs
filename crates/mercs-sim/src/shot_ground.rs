//! **A shot in a relief basin meets the relief, not the original's plane**
//! (Enhanced, `RULE` version 104, ADR 0210; round twenty-five, the owner's
//! "Enhanced only, RULE 104" to the LRMs that burst at the tubes on
//! `wol1scn1`).
//!
//! **What both original builds do.** The projectile update tests a shot
//! whose new height is under [`crate::projectiles::GROUND_TEST_BELOW`]
//! (`y = 0`) against the support query under it (`0x100186B1`), and one
//! more than [`crate::projectiles::GROUND_PENETRATION_UNITS`] below the
//! answer has struck the ground (`0x100116F5`). The query is banded: it
//! takes the highest candidate within [`crate::support::SUPPORT_BAND`]
//! (10 m) of the shot and, with none in band, answers the compiled floor
//! plane, [`crate::support::GROUND_PLANE`] (`0.0`). In the original the floor
//! is that plane, so a shot under it is under the ground.
//!
//! **Why it fails under the relief.** Enhanced's relief (ADR 0048) digs
//! basins below the plane. A Mech standing in one more than 10 m deep fires
//! from tubes under `y = 0` and more than 10 m over the relief under them;
//! nothing is in band, the query answers the plane, the shot is more than
//! 25 units under it and dies there, at `y = 0`, a tick or a few after
//! launch: the owner's LRMs "detonating at the tubes" (the LRM report's
//! Report 1: 29 of 30 LRMs of one burst of his wol1 flight, his feet at
//! `y` -1052 to -1136, the relief under the shots 1000 to 1235 units below
//! them).
//!
//! **The departure, Enhanced only.** Under [`ShotGround::Relief`], where no
//! candidate lies within the band, the shot's ground test takes the relief's
//! own height under it in place of the plane
//! ([`crate::support::SupportSurface::shot_ground_at`]); with a candidate in
//! band, the answer is the banded query's as ever, and where the relief's
//! cell is flat or no relief is laid it is the plane as ever. So a shot over
//! a deep basin flies on until the relief (or anything else) is under it in
//! band, or its tile's polygons stop it, as over any other ground. Only the
//! shot's ground test: a Mech's support, a thrown part's, a splash's and
//! every other caller of the banded query keep it. Classic has no relief, so
//! its column ([`ShotGround::Plane`], both builds') changes nothing there;
//! every recording made before `RULE` version 104 and `MERCS_SHOT_GROUND=plane`
//! keep the plane.

/// What a shot under the floor plane meets where no surface is within the
/// support's band.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShotGround {
    /// **Both original builds'**: the support's banded query, the floor
    /// plane at `y = 0` where nothing lies within the band.
    #[default]
    Plane,
    /// **Enhanced's**: the relief's own height under the shot where nothing
    /// lies within the band.
    Relief,
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::ShotGround;
    use crate::movement::Vector3;
    use crate::projectiles::{GROUND_TARGET, Impact, ProjectilePool, Spawn};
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

    /// One shot from `y`, along `+z` at 280 units a tick, falling `vy`.
    fn shot(y: f32, vy: f32) -> Spawn {
        Spawn {
            target: None,
            position: Vector3 {
                x: 100.0,
                y,
                z: 100.0,
            },
            velocity: Vector3 {
                x: 0.0,
                y: vy,
                z: 280.0,
            },
            acceleration: Vector3::default(),
            damage: 8.0,
            heat_payload: 0.0,
            source: 7,
            impact_effect: 3,
            lifetime_ticks: 400,
            cadence_remainder: 0,
            weapon_type: 4,
            streak: false,
            carries_light: false,
        }
    }

    /// Every impact of one shot flown under `rule` over `surface`, and the
    /// tick of each.
    fn fly(surface: &SupportSurface, rule: ShotGround, spawn: Spawn) -> Vec<(u32, Impact)> {
        let mut pool = ProjectilePool::new();
        pool.shot_ground = rule;
        pool.spawn(spawn);
        let mut impacts = Vec::new();
        for tick in 1..=60 {
            let update = pool.update_in_world(1, &[], &[], Some(surface));
            impacts.extend(update.impacts.into_iter().map(|i| (tick, i)));
        }
        impacts
    }

    /// **The query**: under the plane rule both builds' banded answer;
    /// under the relief rule the relief where nothing is in band, and the
    /// banded answer where something is.
    #[test]
    fn the_relief_answers_only_where_nothing_is_in_band() {
        let basin = over(-1_500.0);
        // 14 m over the basin floor: nothing in band.
        assert_eq!(basin.height_at(0.0, 0.0, -100.0), GROUND_PLANE);
        assert_eq!(
            basin.shot_ground_at(0.0, 0.0, -100.0, ShotGround::Plane),
            GROUND_PLANE
        );
        assert_eq!(
            basin.shot_ground_at(0.0, 0.0, -100.0, ShotGround::Relief),
            -1_500.0
        );
        // 9 m over it: in band, the same answer under both.
        for rule in [ShotGround::Plane, ShotGround::Relief] {
            assert_eq!(basin.shot_ground_at(0.0, 0.0, -600.0, rule), -1_500.0);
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
        for rule in [ShotGround::Plane, ShotGround::Relief] {
            assert_eq!(boxed.shot_ground_at(0.0, 0.0, -100.0, rule), -300.0);
        }
        // No relief, or a flat one: the plane under both.
        for surface in [SupportSurface::default(), over(0.0)] {
            for rule in [ShotGround::Plane, ShotGround::Relief] {
                assert_eq!(surface.shot_ground_at(0.0, 0.0, -100.0, rule), GROUND_PLANE);
            }
        }
    }

    /// **The owner's fault and its fix** (the LRM report's Report 1): a
    /// shot leaving tubes under the plane, more than 10 m over a basin
    /// floor, dies at `y = 0` on its first update under the plane rule and
    /// flies on under the relief rule until the relief is under it in band,
    /// where it strikes the relief.
    #[test]
    fn a_shot_over_a_deep_basin_meets_the_relief_not_the_plane() {
        let basin = over(-1_500.0);
        let plane = fly(&basin, ShotGround::Plane, shot(-100.0, -60.0));
        assert_eq!(plane.len(), 1, "{plane:?}");
        let (tick, impact) = plane[0];
        assert_eq!((tick, impact.target), (1, GROUND_TARGET));
        assert!(
            (impact.position.y - GROUND_PLANE).abs() < 1e-3,
            "{impact:?}"
        );

        let relief = fly(&basin, ShotGround::Relief, shot(-100.0, -60.0));
        assert_eq!(relief.len(), 1, "{relief:?}");
        let (tick, impact) = relief[0];
        assert_eq!(impact.target, GROUND_TARGET);
        assert!(tick > 20, "it flew on to the floor: tick {tick}");
        assert!((impact.position.y + 1_500.0).abs() < 1e-3, "{impact:?}");
        assert!(impact.position.z > 100.0 + 280.0 * 20.0, "{impact:?}");
    }

    /// **A basin within the band does not change**: a shot whose ground
    /// test finds the relief in band ends the same under both rules, as
    /// does one over the original's flat floor or a flat relief.
    #[test]
    fn a_basin_within_the_band_is_unchanged() {
        for (surface, from) in [
            (over(-800.0), -100.0),
            (over(-1_500.0), -600.0),
            (over(0.0), -10.0),
            (SupportSurface::default(), -10.0),
        ] {
            for fall in [-60.0, -5.0, 0.0] {
                let plane = fly(&surface, ShotGround::Plane, shot(from, fall));
                let relief = fly(&surface, ShotGround::Relief, shot(from, fall));
                assert_eq!(plane, relief, "from {from}, falling {fall}");
            }
        }
    }
}
