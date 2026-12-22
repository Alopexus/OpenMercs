//! Turning normalised device intent into the simulation's own control units.
//!
//! [`crate::input::ActionState`] is the device-facing contract: unitless axes in
//! `-1..=1`, knowing nothing about a key or a chassis. [`MechInput`] is the
//! simulation-facing one, and its fields are **not** all in the same units — some
//! are the same unitless demand, one is degrees bounded by the chassis. This is
//! the conversion between them, and it is the seam
//! [ADR 0009](../../../docs/decisions/0009-mission-aggregate-ownership.md) opened:
//! `MissionRuntime` consumes intent and does not care who produced it.
//!
//! Keeping the conversion here rather than in the runtime is what lets a script,
//! a replay and a real device all reach the same kernels. The soak's scripted
//! pilot is one producer of `MechInput`; this is another.

use mercs_sim::mech::MechInput;
use mercs_sim::movement::JumpJetControls;

use crate::input::ActionState;

/// Full-scale torso tilt, in the units `MechInput::torso_tilt` carries.
///
/// **Not recovered.** The kernel applies no clamp to tilt — unlike pan, which is
/// bounded by the chassis's authored limit — and the only recovered relation is
/// that presentation pitch is half the ramped value. So a full-deflection stick
/// has to mean *something*, and this is the something, chosen rather than found.
/// A caller that cares should set its own with
/// [`PlayerController::with_torso_tilt_range`].
pub const DEFAULT_TORSO_TILT_RANGE: f32 = 90.0;

/// Converts one frame of device intent into one step of simulation intent.
///
/// It holds the little state a conversion needs and the simulation does not: the
/// chassis limit that scales an axis into degrees, and which weapon is selected.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerController {
    torso_pan_limit_degrees: f32,
    torso_tilt_range: f32,
    selected_weapon: Option<usize>,
}

impl PlayerController {
    /// A controller for a chassis with the given authored torso pan limit.
    ///
    /// The limit is a **recovered** per-chassis quantity — `MGEO`'s field, 90° on
    /// 82 of the 125 shipped chassis — so it is required rather than defaulted.
    #[must_use]
    pub fn new(torso_pan_limit_degrees: f32) -> Self {
        Self {
            torso_pan_limit_degrees: torso_pan_limit_degrees.abs(),
            torso_tilt_range: DEFAULT_TORSO_TILT_RANGE,
            selected_weapon: None,
        }
    }

    /// Override the not-recovered tilt full scale.
    #[must_use]
    pub fn with_torso_tilt_range(mut self, range: f32) -> Self {
        self.torso_tilt_range = range.abs();
        self
    }

    /// The chassis's authored torso pan limit, in degrees: what a full-scale
    /// pan axis means, and what a device holding an aim in degrees clamps to.
    #[must_use]
    pub fn torso_pan_limit_degrees(&self) -> f32 {
        self.torso_pan_limit_degrees
    }

    /// The tilt full scale, in degrees; see [`DEFAULT_TORSO_TILT_RANGE`].
    #[must_use]
    pub fn torso_tilt_range(&self) -> f32 {
        self.torso_tilt_range
    }

    /// Select a weapon by index into the chassis's list, or `None` for none.
    ///
    /// Selection is **controller state, not a per-frame axis**: it persists until
    /// changed, so it does not belong in `ActionState` beside the axes. A device
    /// layer that binds a "next weapon" key resolves the edge and calls this.
    pub fn select_weapon(&mut self, index: Option<usize>) {
        self.selected_weapon = index;
    }

    /// Which weapon is selected.
    #[must_use]
    pub fn selected_weapon(&self) -> Option<usize> {
        self.selected_weapon
    }

    /// Convert one frame's intent.
    ///
    /// Sanitises first, so a miscalibrated device cannot put a `NaN` into the
    /// simulation through this path any more than through the loop's own.
    #[must_use]
    pub fn intent(&self, actions: &ActionState) -> MechInput {
        let actions = actions.sanitised();
        MechInput {
            // Throttle and turn are the same unitless demand the kernels take:
            // `classic_commanded_speed` applies the recovered 5/32 full scale
            // itself, and the leg yaw its own input range. Scaling here would
            // apply it twice.
            throttle: actions.throttle,
            reverse: actions.reverse,
            turn: actions.turn,
            // Pan is **degrees**, bounded by the chassis. The kernel clamps the
            // target too, so this scaling decides the feel and the clamp decides
            // the limit.
            torso_pan: actions.torso_pan * self.torso_pan_limit_degrees,
            torso_tilt: actions.torso_tilt * self.torso_tilt_range,
            // The sideways demand (`RULE` 143), unitless as the turn is: the
            // drive scales it by the chassis's own speed.
            strafe: actions.strafe,
            jump: actions.jump,
            jump_direction: JumpJetControls {
                left: actions.jump_left,
                right: actions.jump_right,
                forward: actions.jump_forward,
                backward: actions.jump_backward,
            },
            fire: actions.fire,
            selected_weapon: self.selected_weapon,
            // **Filled by the runtime, not the controller.** The lock is
            // simulation state, not the player's intent; the controller
            // carries the intent and `MissionRuntime::step` supplies this
            // from the lock it stepped a moment earlier.
            missile_lock: None,
            // **Filled by the runtime too**, and for the same reason: the
            // convergence point is what an aim ray met in the world, which
            // the controller has no world to ask. See
            // `mercs_sim::convergence`.
            aim_point: None,
            fire_group: actions.fire_group,
            fire_groups: actions.fire_groups,
            // The weapon grid's presses (`RULE` 142), as they came; the
            // runtime edges and consumes them.
            group_grid: actions.group_grid,
            fire_all: actions.fire_all,
            fire_current_group: actions.fire_current_group,
            next_weapon_group: actions.next_weapon_group,
            toggle_group_fire: actions.toggle_group_fire,
            assign_weapon_group: actions.assign_weapon_group,
            // **The runtime owns this and overwrites it**, because it is the
            // module's global rather than the pilot's intent; the controller
            // has nothing to say about it. `false` is chain fire, which is what
            // `.data` ships. See
            // `MissionRuntime::step_weapon_group_commands`.
            group_fire: false,
            // The pilot's press, as it came (item 21). The runtime reduces
            // it to its rising edge and holds the pan command while the legs
            // turn (`mercs_sim::mission_runtime::LegAlign`).
            feet_to_torso: actions.feet_to_torso,
            // The MASC's press (`RULE` 147); the runtime edges and spends it.
            toggle_masc: actions.toggle_masc,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn controller() -> PlayerController {
        PlayerController::new(90.0)
    }

    /// Audit step: 6 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_controller_fixture_holds() {
        // throttle_and_turn_pass_through_unscaled
        {
            let intent = controller().intent(&ActionState {
                throttle: 1.0,
                turn: -1.0,
                ..ActionState::default()
            });
            assert_eq!(
                intent.throttle, 1.0,
                "throttle_and_turn_pass_through_unscaled: the kernel applies 5/32 itself"
            );
            assert_eq!(intent.turn, -1.0, "throttle_and_turn_pass_through_unscaled");
        }
        // a_negative_throttle_survives_the_conversion
        // The boundary contract is signed, and the kernel's reverse is reached
        // through a negative demand. See `docs/behavior/mech-movement.md`.
        {
            let intent = controller().intent(&ActionState {
                throttle: -1.0,
                ..ActionState::default()
            });
            assert_eq!(
                intent.throttle, -1.0,
                "a_negative_throttle_survives_the_conversion"
            );
        }
        // pan_scales_into_degrees_by_the_chassis_limit
        {
            let intent = controller().intent(&ActionState {
                torso_pan: 1.0,
                ..ActionState::default()
            });
            assert_eq!(
                intent.torso_pan, 90.0,
                "pan_scales_into_degrees_by_the_chassis_limit"
            );

            let narrow = PlayerController::new(45.0).intent(&ActionState {
                torso_pan: -0.5,
                ..ActionState::default()
            });
            assert_eq!(
                narrow.torso_pan, -22.5,
                "pan_scales_into_degrees_by_the_chassis_limit"
            );
        }
        // the_four_jump_directions_are_carried_verbatim
        {
            let intent = controller().intent(&ActionState {
                jump: true,
                jump_left: true,
                jump_backward: true,
                ..ActionState::default()
            });
            assert!(intent.jump, "the_four_jump_directions_are_carried_verbatim");
            assert!(
                intent.jump_direction.left,
                "the_four_jump_directions_are_carried_verbatim"
            );
            assert!(
                intent.jump_direction.backward,
                "the_four_jump_directions_are_carried_verbatim"
            );
            assert!(
                !intent.jump_direction.right,
                "the_four_jump_directions_are_carried_verbatim"
            );
            assert!(
                !intent.jump_direction.forward,
                "the_four_jump_directions_are_carried_verbatim"
            );
        }
        // a_non_finite_axis_cannot_reach_the_simulation
        // The loop sanitises too, but a controller can be driven directly, so it
        // must not be the hole through which a `NaN` reaches the kernels.
        {
            let intent = controller().intent(&ActionState {
                throttle: f32::NAN,
                torso_pan: f32::INFINITY,
                ..ActionState::default()
            });
            assert_eq!(
                intent.throttle, 0.0,
                "a_non_finite_axis_cannot_reach_the_simulation"
            );
            assert_eq!(
                intent.torso_pan, 0.0,
                "a_non_finite_axis_cannot_reach_the_simulation"
            );
        }
        // out_of_range_axes_are_clamped_before_scaling
        {
            let intent = controller().intent(&ActionState {
                torso_pan: 5.0,
                ..ActionState::default()
            });
            assert_eq!(
                intent.torso_pan, 90.0,
                "out_of_range_axes_are_clamped_before_scaling: clamped to 1.0 first, then scaled — not scaled to 450"
            );
        }
    }

    /// A limit is a magnitude: an authored negative must not flip the axis.
    #[test]
    fn a_negative_authored_limit_is_taken_as_a_magnitude() {
        let intent = PlayerController::new(-90.0).intent(&ActionState {
            torso_pan: 1.0,
            ..ActionState::default()
        });
        assert_eq!(intent.torso_pan, 90.0);
    }

    #[test]
    fn weapon_selection_persists_across_frames() {
        let mut controller = controller();
        assert_eq!(
            controller.intent(&ActionState::default()).selected_weapon,
            None
        );
        controller.select_weapon(Some(2));
        assert_eq!(
            controller.intent(&ActionState::default()).selected_weapon,
            Some(2)
        );
        assert_eq!(
            controller.intent(&ActionState::default()).selected_weapon,
            Some(2),
            "selection is state, not a per-frame axis"
        );
    }
}
