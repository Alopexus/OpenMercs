//! **Lag compensation** (ADR 0135; the plan's *What a client predicts and
//! what it is told*): a remote pilot sees every other actor about 100 ms
//! behind the server (his interpolator's delay) while his input leads it by
//! half a round trip, so a shot aimed at a walking Mech as he sees it
//! passes where the Mech stood that long ago. The server keeps a short
//! history of every actor as a shot meets it
//! ([`MissionRuntime::hit_poses`]: the swept box and the pose that places
//! the part boxes), and before each step hands the simulation, for each
//! pilot whose input says how far behind it he saw the others
//! ([`mercs_net::msg::InputPacket::view_lag`]), the actors as they stood
//! then ([`MissionRuntime::shot_views`]), within [`ShotHistory::cap`].
//! His direct-fire shots ([`mercs_sim::projectiles::rewinds`]) meet them
//! there, and are resolved there; missiles and the flamer fly in the
//! server's present.
//!
//! **The tick he saw.** The client stamps an input for tick `t` and, for the
//! step of that input, draws the others at its render tick `r`; the packet
//! says `t - r` in whole ticks. The step that takes tick `t`'s input sweeps
//! his shots against the poses recorded at tick `t - lag`, the history
//! labelled as the snapshots are (the tick the state is at after a step),
//! which is the tick his interpolator was drawing. A shot in flight is
//! swept at each later step against that step's tick less his lag, as his
//! own drawn copy of it flies past the others as he draws them.
//!
//! Both presets: a net game's server, not a ruleset's rule; single player
//! has no server and no history, and the simulation rewinds nothing
//! without [`MissionRuntime::shot_views`].

use std::collections::VecDeque;
use std::time::Duration;

use mercs_net::msg::Tick;
use mercs_sim::mission_runtime::{HitPose, MissionRuntime, ShotView};

/// **The most a shot is rewound by default**: 200 ms (the plan's suggested
/// window), 36 ticks at the original's 182 Hz.
pub const DEFAULT_REWIND_CAP: Duration = Duration::from_millis(200);

/// The actors as shots met them, tick by tick, for as long as the cap.
#[derive(Debug, Clone, Default)]
pub struct ShotHistory {
    /// The most ticks a shot is rewound by; zero rewinds nothing.
    cap: Tick,
    /// Oldest first: the tick each state is at (after the step before it),
    /// and every actor's pose then.
    poses: VecDeque<(Tick, Vec<HitPose>)>,
}

impl ShotHistory {
    /// A history rewinding at most `cap`, whole ticks of `tick`.
    #[must_use]
    pub fn new(cap: Duration, tick: Duration) -> Self {
        Self {
            cap: (cap.as_secs_f64() / tick.as_secs_f64()).round() as Tick,
            poses: VecDeque::new(),
        }
    }

    /// The most ticks a shot is rewound by.
    #[must_use]
    pub fn cap(&self) -> Tick {
        self.cap
    }

    /// **The actors as the step that made `tick` left them** (the tick the
    /// state is at, as a snapshot of it is stamped): kept for the cap and a
    /// tick more.
    pub fn record(&mut self, tick: Tick, runtime: &MissionRuntime) {
        if self.cap == 0 {
            return;
        }
        self.keep(tick, runtime.hit_poses());
    }

    fn keep(&mut self, tick: Tick, poses: Vec<HitPose>) {
        // A server whose clock went back (it never does) starts again.
        if self.poses.back().is_some_and(|(newest, _)| *newest >= tick) {
            self.poses.clear();
        }
        self.poses.push_back((tick, poses));
        while self
            .poses
            .front()
            .is_some_and(|(oldest, _)| oldest + self.cap + 1 < tick)
        {
            self.poses.pop_front();
        }
    }

    /// The poses at `tick`, or the oldest kept after it (a match younger
    /// than the lag); `None` with nothing kept.
    fn at(&self, tick: Tick) -> Option<(Tick, &[HitPose])> {
        self.poses
            .iter()
            .find(|(at, _)| *at >= tick)
            .map(|(at, poses)| (*at, poses.as_slice()))
    }

    /// **The views for the step that takes tick `tick`'s inputs**: for each
    /// shooter (his shots' source) and the view lag his input said, every
    /// actor but himself as it stood `lag` ticks before, within the cap. A
    /// shooter with no lag, or a lag of none, has no view and his shots
    /// meet the present.
    #[must_use]
    pub fn views(&self, tick: Tick, lags: &[(u32, u16)]) -> Vec<ShotView> {
        if self.cap == 0 {
            return Vec::new();
        }
        lags.iter()
            .filter(|(_, lag)| *lag > 0)
            .filter_map(|&(source, lag)| {
                let back = Tick::from(lag).min(self.cap);
                let (_, poses) = self.at(tick.saturating_sub(back))?;
                Some(ShotView {
                    source,
                    poses: poses
                        .iter()
                        .filter(|pose| pose.actor != source)
                        .copied()
                        .collect(),
                })
            })
            .collect()
    }

    /// How many ticks the views for `tick` really rewind by, for a lag:
    /// the cap, and the history's own start.
    #[must_use]
    pub fn rewound_by(&self, tick: Tick, lag: u16) -> Tick {
        let back = Tick::from(lag).min(self.cap);
        self.at(tick.saturating_sub(back))
            .map_or(0, |(at, _)| tick.saturating_sub(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_sim::mission_runtime::TorsoTwist;
    use mercs_sim::movement::Vector3;
    use mercs_sim::projectiles::Target;

    fn pose(actor: u32, x: f32) -> HitPose {
        let at = Vector3 { x, y: 0.0, z: 0.0 };
        HitPose {
            actor,
            target: Target::cube(actor, at, 100.0),
            position: at,
            heading_degrees: 0.0,
            facing_heading_degrees: 0.0,
            pitch_degrees: 0.0,
            twist: TorsoTwist::default(),
        }
    }

    /// Actor 2 walks 10 units a tick; actor 1 shoots with a view lag.
    fn history(cap: Duration) -> ShotHistory {
        let mut h = ShotHistory::new(cap, Duration::from_millis(5));
        for tick in 1..=100 {
            h.keep(tick, vec![pose(1, 0.0), pose(2, 10.0 * tick as f32)]);
        }
        h
    }

    /// **The view is the tick he saw, within the cap**, without himself.
    #[test]
    fn a_view_is_the_actors_as_they_stood_his_lag_before() {
        let h = history(Duration::from_millis(200));
        assert_eq!(h.cap(), 40);
        let views = h.views(100, &[(1, 30)]);
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].source, 1);
        assert_eq!(views[0].poses.len(), 1, "everyone but the shooter");
        assert_eq!(views[0].poses[0].actor, 2);
        assert_eq!(views[0].poses[0].position.x, 700.0, "tick 70");
        assert_eq!(h.rewound_by(100, 30), 30);
        // Past the cap: the cap.
        let views = h.views(100, &[(1, 90)]);
        assert_eq!(views[0].poses[0].position.x, 600.0, "tick 60, 40 back");
        assert_eq!(h.rewound_by(100, 90), 40);
        // No lag, no view.
        assert!(h.views(100, &[(1, 0)]).is_empty());
    }

    /// **Kept for the cap and a tick more**; a match younger than the lag
    /// takes its oldest; a cap of nothing keeps nothing.
    #[test]
    fn the_history_keeps_the_cap() {
        let h = history(Duration::from_millis(200));
        assert_eq!(h.poses.len(), 42);
        assert_eq!(h.poses.front().map(|(t, _)| *t), Some(59));
        let mut young = ShotHistory::new(Duration::from_millis(200), Duration::from_millis(5));
        for tick in 1..=5 {
            young.keep(tick, vec![pose(2, 10.0 * tick as f32)]);
        }
        assert_eq!(young.views(5, &[(1, 30)])[0].poses[0].position.x, 10.0);
        assert_eq!(young.rewound_by(5, 30), 4);
        let off = ShotHistory::new(Duration::ZERO, Duration::from_millis(5));
        assert!(off.views(100, &[(1, 30)]).is_empty());
    }
}
