//! Device input, normalised before it reaches any compatibility rule.
//!
//! [Primary Mech movement](../../../docs/behavior/mech-movement.md) is explicit
//! that input devices map into modern normalised actions **before** entering the
//! classic rules. Keeping raw device state out of the kernels is what lets the
//! same recovered arithmetic serve a keyboard, a mouse, a pad and a HOTAS
//! without a branch per device.
//!
//! Nothing here knows what a key is. Producing an [`ActionState`] from a device
//! is the windowing layer's job; this is the contract between them.

/// One frame's worth of player intent, normalised and clamped.
///
/// Axes are `-1..=1` and unitless. Converting them into the engine's control
/// quantities — throttle capacity, yaw rate, torso pan — is the simulation's
/// job and uses the recovered scaling, so nothing here anticipates it.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct ActionState {
    /// Drive demand, `0..=1`. **Not signed**, and that is recovered rather than
    /// a simplification: the drive's dead zone is one-sided and yields no
    /// negative speed, so reverse is [`Self::reverse`] — a separate control, as
    /// it is in the original.
    pub throttle: f32,
    /// `REVERSE_DIRECTION`. Latched by the caller, not held.
    ///
    /// The original binds it to Backspace and backquote, apart from the throttle
    /// entirely. With it set and the throttle open the drive runs at **half**
    /// speed backwards; with the throttle at rest it does nothing at all.
    pub reverse: bool,
    /// Signed leg yaw demand.
    pub turn: f32,
    /// Signed torso yaw demand, relative to the legs.
    pub torso_pan: f32,
    /// Signed torso pitch demand.
    pub torso_tilt: f32,
    /// **Signed sideways demand**, left positive as [`Self::turn`] is
    /// (`RULE` 143, ADR 0283; tester feedback item 30): what a hovercraft
    /// seat's A and D and the pad's left stick across ask of its sideways
    /// drive (`mercs_sim::mech::MechInput::strafe`). A held level, not a
    /// press. `0` in a recording made before it, and from every other seat.
    pub strafe: f32,
    pub jump: bool,
    pub fire: bool,
    /// A held fire-group command, `0..=2`.
    ///
    /// Separate from [`Self::fire`] because the simulation treats them as separate
    /// commands: the trigger fires the selected weapon for as long as it is held,
    /// while a group command fires **one** weapon per press and advances within
    /// its group.
    /// The group a held group command names, or `None`. No bound: see
    /// `mercs_sim::mech::MechInput::fire_group`.
    pub fire_group: Option<u8>,
    /// **Every group key held, a bit a group** (bit 0 group 1), from every
    /// device: `mercs_sim::mech::MechInput::fire_groups`, which the
    /// simulation reads under `RULE` 137 only (ADR 0272). `0` in a
    /// recording made before it.
    pub fire_groups: u8,
    /// **The weapon grid's inputs, a bit a request** (`RULE` 142, ADR
    /// 0282): `mercs_sim::group_keys::GRID_UP`, `GRID_DOWN`, `GRID_LEFT`,
    /// `GRID_RIGHT` and `GRID_TOGGLE`, each an edge. `0` in a recording made
    /// before it.
    pub group_grid: u8,
    /// **Fire every ready weapon at once**, the alpha strike, on the press.
    ///
    /// A third command again, and separate from both for the same reason: the
    /// original's sits on its own control byte and clears itself the moment it
    /// is handled, so it is an edge where the trigger is a level and a group
    /// command is a held key. See `mercs_sim::weapons::alpha_strike`.
    pub fire_all: bool,
    /// `FIRE_WEAPON_GROUP`: fire the next weapon of the group the cursor is
    /// already in. Held, like the three group keys, because the latch that
    /// makes it one shot per press lives in the simulation.
    pub fire_current_group: bool,
    /// `NEXT_WEAPON_GROUP`: an edge.
    pub next_weapon_group: bool,
    /// `TOGGLE_GROUP_FIRE`: an edge.
    pub toggle_group_fire: bool,
    /// `ADD_WEAPON_TO_GROUP_1`…`_5`, as the group `0..=4`: an edge.
    pub assign_weapon_group: Option<u8>,
    /// Directional jump intent. The engine resolves priority between
    /// simultaneous directions itself, so all four are carried verbatim.
    pub jump_left: bool,
    pub jump_right: bool,
    pub jump_forward: bool,
    pub jump_backward: bool,
    /// `FEET_TO_TORSO`, **align the legs to the torso**: an edge (tester
    /// feedback item 21). The simulation latches it, turns the legs under
    /// the torso and holds the pan command while it does
    /// (`mercs_sim::mission_runtime::LegAlign`). `false` in a recording
    /// made before it.
    pub feet_to_torso: bool,
    /// `TOGGLE_MASC`, **engage or disengage the MASC**: an edge (`RULE` 147,
    /// ADR 0319; `mercs_sim::masc`). `false` in a recording made before it,
    /// and nothing on a Mech without the equipment.
    pub toggle_masc: bool,
}

impl ActionState {
    /// Clamp every axis into range and neutralise anything non-finite.
    ///
    /// A `NaN` from a miscalibrated device would otherwise propagate into the
    /// simulation and poison every subsequent `f32` it touches, silently and
    /// irreversibly. Sanitising at the boundary is cheaper than defending every
    /// kernel.
    pub fn sanitised(self) -> Self {
        fn axis(value: f32) -> f32 {
            if value.is_finite() {
                value.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        }
        Self {
            throttle: axis(self.throttle),
            turn: axis(self.turn),
            torso_pan: axis(self.torso_pan),
            torso_tilt: axis(self.torso_tilt),
            strafe: axis(self.strafe),
            ..self
        }
    }

    /// Bit-exact contribution to a state fingerprint.
    ///
    /// Uses raw bit patterns rather than value comparison so that two runs
    /// agreeing here really did see identical input, including the sign of a
    /// zero.
    pub fn fold_into(self, hash: &mut u64) {
        // **Destructured whole, so a new field does not compile until it is
        // folded.** Seven were added after this was written and left out, and
        // two recordings differing only in an alpha strike or the reverse
        // latch shared a fingerprint — the fault the module's note warns of.
        let Self {
            throttle,
            reverse,
            turn,
            torso_pan,
            torso_tilt,
            strafe,
            jump,
            fire,
            fire_group,
            fire_groups,
            group_grid,
            fire_all,
            fire_current_group,
            next_weapon_group,
            toggle_group_fire,
            assign_weapon_group,
            jump_left,
            jump_right,
            jump_forward,
            jump_backward,
            feet_to_torso,
            toggle_masc,
        } = self;
        for bits in [
            throttle.to_bits(),
            turn.to_bits(),
            torso_pan.to_bits(),
            torso_tilt.to_bits(),
        ] {
            crate::fold_u64(hash, u64::from(bits));
        }
        let flags = u64::from(jump)
            | u64::from(fire) << 1
            | u64::from(jump_left) << 2
            | u64::from(jump_right) << 3
            | u64::from(jump_forward) << 4
            | u64::from(jump_backward) << 5
            | u64::from(reverse) << 6
            | u64::from(fire_all) << 7
            | u64::from(fire_current_group) << 8
            | u64::from(next_weapon_group) << 9
            | u64::from(toggle_group_fire) << 10
            // Above the rest, so an input without it folds as it did.
            | u64::from(feet_to_torso) << 11
            | u64::from(toggle_masc) << 12;
        crate::fold_u64(hash, flags);
        // `None` apart from every group, group 0 included.
        let group = |group: Option<u8>| group.map_or(0, |group| u64::from(group) + 1);
        // The held keys (`RULE` 137) above both, so an input with none
        // folds as it did before the field.
        crate::fold_u64(
            hash,
            group(fire_group)
                | group(assign_weapon_group) << 16
                | u64::from(fire_groups) << 32
                // The grid's presses (`RULE` 142) above the rest, so an
                // input with none folds as it did before the field.
                | u64::from(group_grid) << 40,
        );
        // The sideways demand (`RULE` 143), folded only when it is not a
        // positive zero, so an input without it folds as it did before the
        // field.
        if strafe.to_bits() != 0 {
            crate::fold_u64(hash, 1 << 48 | u64::from(strafe.to_bits()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_are_clamped_into_range() {
        let wild = ActionState {
            throttle: 5.0,
            turn: -9.0,
            ..ActionState::default()
        }
        .sanitised();
        assert_eq!(wild.throttle, 1.0);
        assert_eq!(wild.turn, -1.0);
    }

    #[test]
    fn non_finite_axes_are_neutralised_at_the_boundary() {
        let poisoned = ActionState {
            throttle: f32::NAN,
            turn: f32::INFINITY,
            torso_pan: f32::NEG_INFINITY,
            ..ActionState::default()
        }
        .sanitised();
        assert_eq!(poisoned.throttle, 0.0);
        assert_eq!(poisoned.turn, 0.0);
        assert_eq!(poisoned.torso_pan, 0.0);
    }

    #[test]
    fn sanitising_leaves_valid_input_untouched() {
        let valid = ActionState {
            throttle: 0.25,
            turn: -0.5,
            fire: true,
            ..ActionState::default()
        };
        assert_eq!(valid.sanitised(), valid);
    }

    /// Every command changes the fingerprint, and no two change it alike.
    #[test]
    fn every_command_reaches_the_fingerprint() {
        let base = ActionState::default();
        let variants = [
            base,
            ActionState {
                reverse: true,
                ..base
            },
            ActionState { jump: true, ..base },
            ActionState { fire: true, ..base },
            ActionState {
                fire_group: Some(0),
                ..base
            },
            ActionState {
                fire_group: Some(1),
                ..base
            },
            ActionState {
                fire_all: true,
                ..base
            },
            ActionState {
                fire_current_group: true,
                ..base
            },
            ActionState {
                next_weapon_group: true,
                ..base
            },
            ActionState {
                toggle_group_fire: true,
                ..base
            },
            ActionState {
                assign_weapon_group: Some(0),
                ..base
            },
            ActionState {
                assign_weapon_group: Some(1),
                ..base
            },
            ActionState {
                jump_left: true,
                ..base
            },
            ActionState {
                feet_to_torso: true,
                ..base
            },
            ActionState {
                toggle_masc: true,
                ..base
            },
            ActionState {
                group_grid: 1,
                ..base
            },
            ActionState {
                group_grid: 1 << 4,
                ..base
            },
            ActionState {
                strafe: 1.0,
                ..base
            },
            ActionState {
                strafe: -1.0,
                ..base
            },
            ActionState {
                strafe: -0.0,
                ..base
            },
        ];
        let prints: std::collections::BTreeSet<u64> = variants
            .iter()
            .map(|state| {
                let mut hash = 0u64;
                state.fold_into(&mut hash);
                hash
            })
            .collect();
        assert_eq!(prints.len(), variants.len());
    }

    #[test]
    fn the_fingerprint_distinguishes_states_that_differ_only_in_a_flag() {
        let mut a = 0u64;
        let mut b = 0u64;
        ActionState::default().fold_into(&mut a);
        ActionState {
            fire: true,
            ..ActionState::default()
        }
        .fold_into(&mut b);
        assert_ne!(a, b);
    }
}
