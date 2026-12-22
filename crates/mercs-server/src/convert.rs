//! **The wire's types and the simulation's, field for field**: a pilot's
//! actions and the input that carries them (losslessly: ADR 0112's fourth
//! decision), and a discrete order and the session's input. Nothing here
//! reads the runtime.

use mercs_app::input::ActionState;
use mercs_net::msg::{InputState, Order};
use mercs_session::flight_record::SimInput;

/// The input that carries `a`, every axis's bits as they are.
#[must_use]
pub fn input_of(a: &ActionState) -> InputState {
    InputState {
        throttle: a.throttle,
        reverse: a.reverse,
        turn: a.turn,
        torso_pan: a.torso_pan,
        torso_tilt: a.torso_tilt,
        strafe: a.strafe,
        jump: a.jump,
        fire: a.fire,
        fire_group: a.fire_group,
        fire_groups: a.fire_groups,
        fire_all: a.fire_all,
        fire_current_group: a.fire_current_group,
        next_weapon_group: a.next_weapon_group,
        toggle_group_fire: a.toggle_group_fire,
        assign_weapon_group: a.assign_weapon_group,
        jump_left: a.jump_left,
        jump_right: a.jump_right,
        jump_forward: a.jump_forward,
        jump_backward: a.jump_backward,
        feet_to_torso: a.feet_to_torso,
        toggle_masc: a.toggle_masc,
        group_grid: a.group_grid,
    }
}

/// The actions `i` carries.
#[must_use]
pub fn actions_of(i: &InputState) -> ActionState {
    ActionState {
        throttle: i.throttle,
        reverse: i.reverse,
        turn: i.turn,
        torso_pan: i.torso_pan,
        torso_tilt: i.torso_tilt,
        // The sideways demand (protocol 30, item 30, `RULE` 143).
        strafe: i.strafe,
        jump: i.jump,
        fire: i.fire,
        fire_group: i.fire_group,
        // Every held group key (protocol 30, item 32): a net game under
        // Enhanced flies `RULE` 137's keys together (ADR 0272).
        fire_groups: i.fire_groups,
        fire_all: i.fire_all,
        fire_current_group: i.fire_current_group,
        next_weapon_group: i.next_weapon_group,
        toggle_group_fire: i.toggle_group_fire,
        assign_weapon_group: i.assign_weapon_group,
        jump_left: i.jump_left,
        jump_right: i.jump_right,
        jump_forward: i.jump_forward,
        jump_backward: i.jump_backward,
        feet_to_torso: i.feet_to_torso,
        toggle_masc: i.toggle_masc,
        // The weapon grid's presses (protocol 30, item 29, `RULE` 142).
        group_grid: i.group_grid,
    }
}

/// The session's input for an order. A weapon slot, an order's command or a
/// formation's index that does not fit this machine's `usize` cannot come
/// from a real client and is `None`.
#[must_use]
pub fn sim_input_of(order: Order) -> Option<SimInput> {
    use Order as O;
    use SimInput as S;
    Some(match order {
        O::SelectWeapon(slot) => S::SelectWeapon(match slot {
            Some(s) => Some(usize::try_from(s).ok()?),
            None => None,
        }),
        O::TargetNearest => S::TargetNearest,
        O::TargetNext => S::TargetNext,
        O::TargetPrevious => S::TargetPrevious,
        O::TargetAtReticle => S::TargetAtReticle,
        O::TargetFriendly => S::TargetFriendly,
        O::ClearTarget => S::ClearTarget,
        O::Inspect => S::Inspect,
        O::NavPoint { forward } => S::NavPoint { forward },
        O::Autopilot => S::Autopilot,
        O::PowerToggle => S::PowerToggle,
        O::ShutdownOverride => S::ShutdownOverride,
        O::JettisonAmmo => S::JettisonAmmo,
        O::Eject => S::Eject,
        O::AddressPoint(a) => S::AddressPoint(a),
        O::IssueOrder { addressee, command } => S::IssueOrder {
            addressee,
            command: usize::try_from(command).ok()?,
        },
        O::ChangeFormation(f) => S::ChangeFormation(usize::try_from(f).ok()?),
        O::Regenerate => S::Regenerate,
        O::ToggleAms => S::ToggleAms,
    })
}

/// The order that carries a session's input; `None` for the effects'
/// viewer, which is the client's own presentation and never crosses the
/// wire, and for a number too large for the wire's 32 bits.
#[must_use]
pub fn order_of(input: SimInput) -> Option<Order> {
    use Order as O;
    use SimInput as S;
    Some(match input {
        S::SelectWeapon(slot) => O::SelectWeapon(match slot {
            Some(s) => Some(u32::try_from(s).ok()?),
            None => None,
        }),
        S::TargetNearest => O::TargetNearest,
        S::TargetNext => O::TargetNext,
        S::TargetPrevious => O::TargetPrevious,
        S::TargetAtReticle => O::TargetAtReticle,
        S::TargetFriendly => O::TargetFriendly,
        S::ClearTarget => O::ClearTarget,
        S::Inspect => O::Inspect,
        S::NavPoint { forward } => O::NavPoint { forward },
        S::Autopilot => O::Autopilot,
        S::PowerToggle => O::PowerToggle,
        S::ShutdownOverride => O::ShutdownOverride,
        S::JettisonAmmo => O::JettisonAmmo,
        S::Eject => O::Eject,
        S::AddressPoint(a) => O::AddressPoint(a),
        S::IssueOrder { addressee, command } => O::IssueOrder {
            addressee,
            command: u32::try_from(command).ok()?,
        },
        S::ChangeFormation(f) => O::ChangeFormation(u32::try_from(f).ok()?),
        S::Viewer(_) => return None,
        S::Regenerate => O::Regenerate,
        S::ToggleAms => O::ToggleAms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every field of the actions survives the wire bit for bit, `-0.0`
    /// and an analogue value included.
    #[test]
    fn actions_cross_the_wire_bit_for_bit() {
        let a = ActionState {
            throttle: 0.734_521,
            reverse: true,
            turn: -0.0,
            torso_pan: 1.0,
            torso_tilt: -1.0,
            // The sideways demand (item 30), an analogue value.
            strafe: -0.618_034,
            jump: true,
            fire: true,
            fire_group: Some(2),
            // Every held group key (protocol 30, item 32): `RULE` 137's
            // keys together fly a net game too.
            fire_groups: 0b1_0101,
            fire_all: true,
            fire_current_group: true,
            next_weapon_group: true,
            toggle_group_fire: true,
            assign_weapon_group: Some(4),
            jump_left: true,
            jump_right: false,
            jump_forward: true,
            jump_backward: false,
            feet_to_torso: true,
            toggle_masc: true,
            // The weapon grid's presses (item 29).
            group_grid: 0b1_0110,
        };
        let i = input_of(&a);
        let mut w = mercs_net::bits::BitWriter::new();
        i.write(&mut w);
        let bytes = w.finish();
        let back = InputState::read(&mut mercs_net::bits::BitReader::new(&bytes)).expect("reads");
        assert!(back.bits_eq(&i));
        let b = actions_of(&back);
        assert_eq!(b.turn.to_bits(), (-0.0f32).to_bits());
        assert_eq!(b.throttle.to_bits(), a.throttle.to_bits());
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
        // The alignment's press is its own bit: without it, nothing else
        // on the wire says it.
        let quiet = input_of(&ActionState {
            feet_to_torso: false,
            ..a
        });
        assert!(!quiet.bits_eq(&i));
        assert!(i.feet_to_torso && !quiet.feet_to_torso);
        // So are the held group keys: another set is another input.
        let fewer = input_of(&ActionState {
            fire_groups: 0b0_0101,
            ..a
        });
        assert!(!fewer.bits_eq(&i), "the held keys are on the wire");
        // And the grid's presses (item 29).
        let other = input_of(&ActionState {
            group_grid: 0b0_0001,
            ..a
        });
        assert!(!other.bits_eq(&i), "the grid's presses are on the wire");
        // And the sideways demand (item 30), a fifth axis.
        let level = input_of(&ActionState { strafe: 0.0, ..a });
        assert!(!level.bits_eq(&i), "the strafe is on the wire");
        assert_eq!(b.strafe.to_bits(), a.strafe.to_bits());
    }

    /// Every order maps to the session's input and back, and the viewer
    /// never becomes an order.
    #[test]
    fn orders_map_both_ways_and_the_viewer_stays_home() {
        let inputs = [
            SimInput::SelectWeapon(Some(3)),
            SimInput::SelectWeapon(None),
            SimInput::TargetNearest,
            SimInput::TargetNext,
            SimInput::TargetPrevious,
            SimInput::TargetAtReticle,
            SimInput::TargetFriendly,
            SimInput::ClearTarget,
            SimInput::Inspect,
            SimInput::NavPoint { forward: false },
            SimInput::Autopilot,
            SimInput::PowerToggle,
            SimInput::ToggleAms,
            SimInput::ShutdownOverride,
            SimInput::JettisonAmmo,
            SimInput::Eject,
            SimInput::AddressPoint(-2),
            SimInput::IssueOrder {
                addressee: 1,
                command: 7,
            },
            SimInput::ChangeFormation(5),
            SimInput::Regenerate,
        ];
        for input in inputs {
            let order = order_of(input).expect("an order");
            assert_eq!(sim_input_of(order), Some(input));
        }
        assert_eq!(order_of(SimInput::Viewer([1.0, 2.0, 3.0])), None);
    }
}
