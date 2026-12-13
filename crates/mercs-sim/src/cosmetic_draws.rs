//! **Whose random stream the cosmetic draws take** (`RULE` version 84, ADR
//! 0111; the multiplayer plan's phase 1): the trail clouds, a missile's and
//! a debris card's, and the tracer puffs they share a cap with.
//!
//! **What both builds do.** The projectile update's tail sheds a missile's
//! trail cloud (`0x1001193E` → `0x1004DCC4`) and the mover's tick a card's
//! (`0x1004E460`) only **within the viewer's range**: a cloud farther from
//! the camera than its `+0x40` is not placed. A placed cloud costs the
//! simulation's uniform stream sixty jitter draws, and every live cloud a
//! rise draw once per [`crate::effects::TRAIL_UPDATE_TICKS`]; the stream is
//! the one every AI decision and every bounce's coin toss takes. So where
//! the camera stands moves the simulation: a single player's flight
//! replays only with its camera, which its recording carries
//! (`SimInput::Viewer`). Faithful for one player; a server has no camera,
//! and eight players have eight.
//!
//! **A net game's departure** ([`CosmeticDraws::Presentation`]): the clouds
//! draw from a stream of the presentation's own, which the effect pool
//! keeps beside the simulation's, so no camera moves the simulation; and a
//! pool with no viewer, a server's, places no cloud at all, a missile's, a
//! card's or a tracer's, and so draws nothing for them. Set only by a net
//! game's settings; no preset and no lever sets it.
//!
//! **[`CosmeticDraws::Simulation`]** is both builds' rule and both presets':
//! single-player Classic and Enhanced keep the original's draws, a pool
//! with no viewer places every cloud (the soak's), and every recording made
//! before version 84 replays so.

/// Whose random stream the cosmetic draws take. See the module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CosmeticDraws {
    /// Both builds': the clouds draw from the simulation's stream, within
    /// the viewer's range, and everywhere with no viewer.
    #[default]
    Simulation,
    /// A net game's: the clouds draw from the presentation's own stream,
    /// within the viewer's range, and nowhere with no viewer.
    Presentation,
}

impl CosmeticDraws {
    /// Whether a cloud at `distance` from the viewer is placed, given the
    /// viewer's range (`None` with no viewer).
    #[must_use]
    pub fn in_range(self, distance: Option<(f32, f32)>) -> bool {
        match (self, distance) {
            (_, Some((distance, range))) => distance <= range,
            (Self::Simulation, None) => true,
            (Self::Presentation, None) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32) -> crate::movement::Vector3 {
        crate::movement::Vector3 { x, y: 0.0, z: 0.0 }
    }

    /// **Under a net game's rule the simulation's stream pays nothing for a
    /// cloud**: a pool with no viewer places none, and one with a viewer
    /// places it from its own stream; under both builds' the cloud costs
    /// the simulation's stream its jitter draws, viewer or not.
    #[test]
    fn a_net_games_clouds_leave_the_simulations_stream_alone() {
        use crate::effects::EffectPool;
        use crate::random::ClassicRandom;
        let shed = |rule: CosmeticDraws, viewer: Option<f32>| {
            let mut pool = EffectPool::new();
            pool.set_cosmetic_draws(rule);
            if let Some(range) = viewer {
                pool.set_viewer(at(0.0), range);
            }
            let mut random = ClassicRandom::default();
            let placed = pool.shed_missile_trail(at(500.0), at(10.0), &mut random);
            (
                placed,
                random.cursors() != ClassicRandom::default().cursors(),
            )
        };
        assert_eq!(shed(CosmeticDraws::Simulation, None), (true, true));
        assert_eq!(shed(CosmeticDraws::Simulation, Some(1_000.0)), (true, true));
        assert_eq!(shed(CosmeticDraws::Simulation, Some(10.0)), (false, false));
        assert_eq!(shed(CosmeticDraws::Presentation, None), (false, false));
        assert_eq!(
            shed(CosmeticDraws::Presentation, Some(1_000.0)),
            (true, false)
        );
        assert_eq!(
            shed(CosmeticDraws::Presentation, Some(10.0)),
            (false, false)
        );
    }

    #[test]
    fn with_no_viewer_only_the_simulation_rule_places_a_cloud() {
        assert!(CosmeticDraws::Simulation.in_range(None));
        assert!(!CosmeticDraws::Presentation.in_range(None));
        for rule in [CosmeticDraws::Simulation, CosmeticDraws::Presentation] {
            assert!(rule.in_range(Some((10.0, 20.0))));
            assert!(rule.in_range(Some((20.0, 20.0))));
            assert!(!rule.in_range(Some((21.0, 20.0))));
        }
    }
}
