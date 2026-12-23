//! **The fall of a craft without its engines** (`RULE` 153, ADR 0325):
//! the runtime's half of [`crate::engine_loss`].

use super::{MissionRuntime, StepReport, Struck};
use crate::engine_loss::{
    EngineLoss, HELICOPTER_DRAG, dive_pitch, engine_gone, helicopter_turn, is_coming_down,
    is_helicopter, lost_its_engines,
};
use crate::mech::MechInput;
use mercs_maths::Maths;

impl MissionRuntime {
    /// **AI actor `index`'s update while it comes down**: let go on the
    /// first update it has no drive, then integrated with nothing commanded
    /// until it stands on something, where it is destroyed. Returns whether
    /// this was its update; under [`EngineLoss::Hovers`] never.
    pub(super) fn step_coming_down(&mut self, index: usize, report: &mut StepReport) -> bool {
        if self.engine_loss != EngineLoss::Crashes {
            return false;
        }
        let mech = &mut self.ai[index].mech;
        if lost_its_engines(mech) {
            mech.wreck_falls = true;
            mech.supported = false;
            // Nothing holds it up: a lift left standing (a hired fighter's
            // over the ground, a route's over a building) is where it would
            // land, in the air.
            mech.craft_lift = 0.0;
            mech.engines_shot_by = mech.last_damaged_by;
        }
        if !is_coming_down(mech) {
            return false;
        }
        self.ai[index].input = MechInput::default();
        let input = self.ai[index].input;
        Self::integrate(
            &mut self.ai[index].mech,
            &input,
            (&self.support, self.actor_ground, self.actor_rest),
            self.walk_off,
            self.jump_lift,
            self.walkoff_push,
            (self.slope_pull, self.slope_limit),
        );
        let mech = &mut self.ai[index].mech;
        if mech.supported {
            self.comes_apart(Struck::Ai(index), report);
        } else if is_helicopter(mech) {
            mech.motion_x.velocity *= HELICOPTER_DRAG;
            mech.motion_z.velocity *= HELICOPTER_DRAG;
            mech.heading_degrees += helicopter_turn(mech, -mech.motion_y.velocity);
        } else {
            let along = mech.motion_x.velocity.hypotenuse(mech.motion_z.velocity);
            mech.pitch_degrees = dive_pitch(mech.pitch_degrees, along, -mech.motion_y.velocity);
        }
        true
    }

    /// **Whether AI actor `index`'s rotor turns down in the air**: a living
    /// helicopter this rule brings down. By what a co-op guest's copy is told
    /// too, which steps nothing.
    #[must_use]
    pub fn rotor_runs_down(&self, index: usize) -> bool {
        let mech = &self.ai[index].mech;
        self.engine_loss == EngineLoss::Crashes
            && !mech.destroyed
            && is_helicopter(mech)
            && mech.gravity.multiplier() >= crate::engine_loss::VACUUM_GRAVITY_BELOW
            && engine_gone(mech)
    }

    /// Whether `struck` is a craft on its way down, alive.
    pub(super) fn is_crashing(&self, struck: Struck) -> bool {
        matches!(struck, Struck::Ai(index) if is_coming_down(&self.ai[index].mech))
    }

    /// **A craft in the air comes apart on what it met**: a wreck is
    /// scattered as ever, and one on its way down is destroyed first,
    /// the kill that of whoever shot its engines out.
    pub(super) fn comes_apart(&mut self, struck: Struck, report: &mut StepReport) {
        if self.is_crashing(struck) {
            let mech = self.mech_of(struck);
            mech.destroyed = true;
            mech.supported = true;
            let by = mech.engines_shot_by;
            self.light_death(struck, by, report);
        }
        self.scatter_wreck(struck, report);
    }
}
