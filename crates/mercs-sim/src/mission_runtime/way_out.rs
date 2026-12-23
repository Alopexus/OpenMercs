//! **The legs of an AI ground actor on its way out** (`RULE` 157, ADR
//! 0331): the runtime's half of [`crate::way_out`].

use super::MissionRuntime;
use crate::ai;
use crate::way_out::{Leg, Way, WayOut};

impl MissionRuntime {
    /// **What the way out puts on AI actor `index`'s legs this tick**, as
    /// `(turn, reverse)` at full throttle, or `None` while it gets on or
    /// under [`WayOut::Presses`]. Every AI actor that drives over the
    /// ground, in any state; what it presses against does not matter.
    pub(super) fn way_out_legs(&mut self, index: usize) -> Option<(f32, bool)> {
        if self.way_out != WayOut::BacksOff
            || self.ai[index].mech.is_emplacement()
            || self.ai[index].mech.flies()
        {
            return None;
        }
        if self.way_outs.len() < self.ai.len() {
            self.way_outs.resize(self.ai.len(), Way::default());
        }
        let mech = &mut self.ai[index].mech;
        // In the air nothing is learnt: it drives nowhere until it lands.
        if !mech.supported {
            return None;
        }
        let commanded = if mech.power.running() && !mech.heat.shut_down {
            mech.commanded_speed().abs()
        } else {
            0.0
        };
        let leg =
            self.way_outs[index].step(self.tick, mech.position, mech.heading_degrees, commanded)?;
        // A hovercraft has no walk cycle to reverse by, and a Mech's would
        // turn over the back's second and a half: the drive's own reverse,
        // as the player's.
        mech.reverse_by_cycle = false;
        Some(match leg {
            Leg::Back => (0.0, true),
            Leg::Round(heading) => {
                let error = Self::bearing_error(heading, mech.heading_degrees);
                (
                    ai::classic_ai_yaw_command(error) / crate::movement::LEG_PAN_INPUT_RANGE,
                    false,
                )
            }
        })
    }
}
