//! **The ground relief in the flight log** (ADR 0048, task G3): what the
//! player stood on and landed on, the shots the relief stopped, and how much
//! of it has been built, so a flight over the relief can be answered from
//! the log and the relief's probes (`--probe relief-*`) can judge by it.
//!
//! Nothing is written with the rule off. Deciding the lines
//! ([`ReliefLedger::events`]) is separate from reading the runtime
//! ([`ReliefView::of`]), as in the rest of [`crate::runlog`].

use mercs_sim::mission_runtime::{MissionRuntime, StepReport};
use mercs_sim::movement::Vector3;

/// How far the ground under a standing player must move before the log says
/// so again: two metres.
pub const GROUND_STEP: f32 = 200.0;

/// How many more tiles must have been ensured before the census is written
/// again.
pub const CENSUS_STEP: usize = 100;

/// One step of the relief as the ledger reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReliefView {
    /// The rule is on and a relief is under the mission.
    pub active: bool,
    /// No height is further than this from the floor plane.
    pub bound: f32,
    pub player: Vector3,
    pub supported: bool,
    /// The support under the player's feet.
    pub ground: f32,
    /// The relief's surface under the player, where its cell is raised.
    pub relief: Option<f32>,
    /// Shots that stopped on the relief this step.
    pub relief_impacts: u64,
    /// Tiles the support has built, tiles the scenery has ensured, those
    /// that hold a target, and their triangles.
    pub census: Option<(usize, usize, usize, usize)>,
}

impl ReliefView {
    /// Read one step.
    #[must_use]
    pub fn of(runtime: &MissionRuntime, report: &StepReport) -> Self {
        let active = runtime.relief_active();
        let player = runtime.pilots[0].mech.position;
        let field = runtime.support.relief();
        Self {
            active,
            bound: field.map_or(0.0, mercs_sim::relief::ReliefField::bound),
            player,
            supported: runtime.pilots[0].mech.supported,
            ground: if active {
                // The ground the step asks for, by the flight's rule (`RULE` 105).
                runtime
                    .support
                    .actor_ground_at(player.x, player.z, player.y, runtime.actor_ground)
            } else {
                0.0
            },
            relief: field.and_then(|f| f.height_at(player.x, player.z)),
            relief_impacts: report.relief_impacts,
            census: runtime.relief_census(),
        }
    }

    /// What the player's ground is, in words.
    fn ground_words(&self) -> String {
        match self.relief {
            Some(height) if (height - self.ground).abs() < 1.0 => {
                format!("the relief, {height:.0} off the floor plane")
            }
            _ if self.ground == 0.0 => "the floor plane".to_owned(),
            _ => format!("a placed surface at {:.0}", self.ground),
        }
    }
}

/// What the ledger remembers between steps.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReliefLedger {
    opened: bool,
    airborne: bool,
    last_ground: Option<f32>,
    census_written: usize,
}

impl ReliefLedger {
    /// The lines one step is worth.
    pub fn events(&mut self, tick: i32, view: &ReliefView) -> Vec<String> {
        let mut lines = Vec::new();
        if !view.active {
            return lines;
        }
        if !self.opened {
            self.opened = true;
            lines.push(format!(
                "tick {tick:>7}  relief: on, the ground within {:.0} of the floor plane; \
                 the player stands on {}",
                view.bound,
                view.ground_words()
            ));
            self.last_ground = Some(view.ground);
            self.airborne = !view.supported;
        }
        if !view.supported {
            self.airborne = true;
        } else if self.airborne {
            self.airborne = false;
            self.last_ground = Some(view.ground);
            lines.push(format!(
                "tick {tick:>7}  the player lands at {:.0}, on {}",
                view.player.y,
                view.ground_words()
            ));
        } else if self
            .last_ground
            .is_none_or(|last| (view.ground - last).abs() >= GROUND_STEP)
        {
            self.last_ground = Some(view.ground);
            lines.push(format!(
                "tick {tick:>7}  the player's ground is {:.0}, {}",
                view.ground,
                view.ground_words()
            ));
        }
        if view.relief_impacts > 0 {
            lines.push(format!(
                "tick {tick:>7}  {} shot{} land on the relief",
                view.relief_impacts,
                if view.relief_impacts == 1 { "" } else { "s" }
            ));
        }
        if let Some((built, ensured, targets, triangles)) = view.census
            && ensured >= self.census_written + CENSUS_STEP
        {
            self.census_written = ensured - ensured % CENSUS_STEP;
            lines.push(format!(
                "tick {tick:>7}  relief: {targets} of {ensured} tiles near the action hold ground, \
                 {triangles} triangles; the support has built {built}"
            ));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(y: f32, supported: bool, ground: f32, relief: Option<f32>) -> ReliefView {
        ReliefView {
            active: true,
            bound: 400.0,
            player: Vector3 { x: 0.0, y, z: 0.0 },
            supported,
            ground,
            relief,
            relief_impacts: 0,
            census: Some((9, 9, 4, 1_000)),
        }
    }

    #[test]
    fn nothing_is_written_with_the_rule_off() {
        let mut ledger = ReliefLedger::default();
        let off = ReliefView {
            active: false,
            ..view(0.0, true, 0.0, None)
        };
        assert!(ledger.events(1, &off).is_empty());
    }

    #[test]
    fn a_walk_a_jump_and_a_landing_read_as_such() {
        let mut ledger = ReliefLedger::default();
        let opening = ledger.events(1, &view(0.0, true, 0.0, None));
        assert_eq!(opening.len(), 1);
        assert!(
            opening[0].contains("stands on the floor plane"),
            "{opening:?}"
        );
        // Walking up: a line only once the ground has moved two metres.
        assert!(
            ledger
                .events(2, &view(150.0, true, 150.0, Some(150.0)))
                .is_empty()
        );
        let up = ledger.events(3, &view(210.0, true, 210.0, Some(210.0)));
        assert_eq!(up.len(), 1);
        assert!(
            up[0].contains("ground is 210, the relief, 210 off"),
            "{up:?}"
        );
        // A jump and the landing in a dip.
        assert!(
            ledger
                .events(4, &view(900.0, false, 210.0, Some(210.0)))
                .is_empty()
        );
        let landed = ledger.events(5, &view(-312.0, true, -312.0, Some(-312.0)));
        assert_eq!(landed.len(), 1);
        assert!(
            landed[0].contains("lands at -312, on the relief, -312 off"),
            "{landed:?}"
        );
        // On a building's roof.
        assert!(
            ledger
                .events(6, &view(800.0, false, -312.0, None))
                .is_empty()
        );
        let roof = ledger.events(7, &view(1_500.0, true, 1_500.0, None));
        assert!(roof[0].contains("on a placed surface at 1500"), "{roof:?}");
        // Shots, and the census past a hundred tiles.
        let mut shot = view(1_500.0, true, 1_500.0, None);
        shot.relief_impacts = 3;
        shot.census = Some((150, 120, 60, 9_000));
        let lines = ledger.events(8, &shot);
        assert!(
            lines
                .iter()
                .any(|l| l.contains("3 shots land on the relief"))
        );
        assert!(lines.iter().any(|l| l.contains("60 of 120 tiles")));
        // The next step lands nothing and the census has not grown: quiet.
        shot.relief_impacts = 0;
        assert!(ledger.events(9, &shot).is_empty(), "each said once");
    }
}
