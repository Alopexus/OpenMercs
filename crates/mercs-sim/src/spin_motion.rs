//! **A spin task's turn** (`TSK\0` type 0, `mercs_formats::spin_task`): a
//! node turned about its own axes at a steady rate, as `iva1scn1`'s wind
//! turbines turn their blades.
//!
//! Read from both Titanium builds (W8, 2026-10-15; `docs/behavior/spin-tasks.md`).
//! The update arm of `0x1000E170` (8-bit `0x100099E0`), once a frame from
//! the object's task walk:
//!
//! ```text
//! node = the object's node, refetched              ; 0x1000466D
//! t    = (clock - task+0x18) / task+0x14           ; ticks since the last pass over ticks a period
//! 0x1005AB08(node, x * t, y * t, z * t, 0)          ; concatenate a local rotation, degrees
//! task+0x18 = clock
//! 0x1005AF3D(node)                                  ; refresh the subtree
//! ```
//!
//! The 8-bit build computes the same in 16.16 fixed point
//! (`((clock - last) << 16) / ticks`, then each rate times it, `>> 16`).
//! `0x1005AB08` builds the three-axis rotation (`0x10031EC9`) and multiplies
//! it onto the node's **local** matrix on the right (`0x1005A926` through
//! `0x100319C8`), so the node turns about its own axes, and every 64th or so
//! concatenation re-orthonormalises the matrix (`0x1003247E`).
//!
//! **Taken in closed form here**: the steps sum to the whole turn since the
//! task was made, so the angle at a tick is the rate times the ticks since
//! load over the ticks a period, whatever the frame rate. The original's
//! per-frame float (or fixed-point) steps differ from that by rounding
//! alone. Nothing here touches the simulation's state: the client draws the
//! turn ([`spin_carry`]), and the blade's collider stays where the world
//! baked it (a question for the owner, see the spec).

use crate::path_motion::Rigid;
use mercs_maths::Maths;

/// **The degrees a spin task has turned** about each axis, `ticks` after
/// it was made, each wrapped into `-360..360`: `degrees` a period of
/// `ticks_per_period` ticks.
#[must_use]
pub fn classic_spin_degrees(degrees: [f32; 3], ticks_per_period: f32, ticks: i64) -> [f64; 3] {
    let periods = ticks as f64 / f64::from(ticks_per_period);
    degrees.map(|rate| (f64::from(rate) * periods) % 360.0)
}

/// **What carries a spun node's baked geometry**: its baked frame (the
/// world matrix it was placed with, in the scene's basis), times the turn
/// about its own axes, times the frame's inverse. Applied to a face the
/// world baked at the node, it gives the face turned as the node has.
///
/// The turn is composed X, then Y, then Z, in the local frame, as
/// `mercs_sim::effects::Orientation::rotate_by_degrees` composes the same
/// call; every shipped spin task turns about one axis (`z`), where the
/// order cannot show. In the scene's basis (`z` negated), a turn about `x`
/// or `y` changes sign and one about `z` does not.
#[must_use]
pub fn spin_carry(frame: &Rigid, angles: [f64; 3]) -> Rigid {
    let turn = local_turn(angles);
    frame.multiply(&turn).multiply(&frame.orthogonal_inverse())
}

/// The local turn `Rx · Ry · Rz` in the scene's basis, `B · R · B` with `B`
/// negating `z`.
fn local_turn(angles: [f64; 3]) -> Rigid {
    let (sx, cx) = angles[0].to_radians().sine_cosine();
    let (sy, cy) = angles[1].to_radians().sine_cosine();
    let (sz, cz) = angles[2].to_radians().sine_cosine();
    let about_x = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let about_y = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let about_z = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    let rotation = multiply3(multiply3(about_x, about_y), about_z);
    let mut rows = [[0.0; 4]; 3];
    for (row, out) in rows.iter_mut().enumerate() {
        for column in 0..3 {
            // Conjugating by a z negation flips every entry with exactly one
            // z index.
            let sign = if (row == 2) != (column == 2) {
                -1.0
            } else {
                1.0
            };
            out[column] = sign * rotation[row][column];
        }
    }
    Rigid { rows }
}

fn multiply3(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    for (row, cells) in out.iter_mut().enumerate() {
        for (column, cell) in cells.iter_mut().enumerate() {
            *cell = (0..3).map(|k| a[row][k] * b[k][column]).sum();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-6)
    }

    /// **The turn is the rate times the time**: a blade at 90 degrees a
    /// second has turned a quarter at 181 ticks and wrapped at 4 s; the
    /// steps a frame would take sum to the same.
    #[test]
    fn the_turn_is_the_rate_times_the_time() {
        assert_eq!(
            classic_spin_degrees([0.0, 0.0, 90.0], 181.0, 181),
            [0.0, 0.0, 90.0]
        );
        assert_eq!(classic_spin_degrees([0.0, 0.0, 90.0], 181.0, 724)[2], 0.0);
        let stepped: f64 = [3i64, 2, 3, 2, 3, 2]
            .iter()
            .map(|dt| 120.0 * *dt as f64 / 181.0)
            .sum();
        assert!((classic_spin_degrees([0.0, 0.0, 120.0], 181.0, 15)[2] - stepped).abs() < 1e-9);
    }

    /// **A blade turns about its own axis through its own origin**: the
    /// carry leaves the frame's origin where it is, moves a point on the
    /// node's `x` axis round its `z` axis, and at a full turn is the
    /// identity.
    #[test]
    fn a_node_turns_about_its_own_axis_through_its_origin() {
        // A node placed at (100, 50, -30), turned 90 degrees about y.
        let frame = Rigid::placement([100.0, 50.0, 30.0], [0.0, 90.0, 0.0]);
        let origin = frame.apply([0.0, 0.0, 0.0]);
        let carry = spin_carry(&frame, [0.0, 0.0, 90.0]);
        assert!(close(carry.apply(origin), origin), "the hub stays put");
        // The node's own x axis tip goes to its own y axis tip.
        let tip_x = frame.apply([10.0, 0.0, 0.0]);
        let tip_y = frame.apply([0.0, 10.0, 0.0]);
        assert!(
            close(carry.apply(tip_x), tip_y),
            "{:?} -> {:?}, want {tip_y:?}",
            tip_x,
            carry.apply(tip_x)
        );
        // Its own z axis is the axle: unmoved.
        let axle = frame.apply([0.0, 0.0, 10.0]);
        assert!(close(carry.apply(axle), axle));
        let whole = spin_carry(&frame, [0.0, 0.0, 360.0]);
        let p = [7.0, -3.0, 11.0];
        assert!(close(whole.apply(p), p));
    }

    /// The turn about `z` is the placement builder's own about `z`, so a
    /// spun node is where a node placed at that angle would be.
    #[test]
    fn a_turn_about_z_agrees_with_the_placement_builder() {
        let turned = Rigid::placement([0.0; 3], [0.0, 0.0, 30.0]);
        let carry = spin_carry(&Rigid::IDENTITY, [0.0, 0.0, 30.0]);
        let p = [5.0, 2.0, -1.0];
        assert!(close(turned.apply(p), carry.apply(p)));
        let tilted = Rigid::placement([0.0; 3], [20.0, 0.0, 0.0]);
        let carry = spin_carry(&Rigid::IDENTITY, [20.0, 0.0, 0.0]);
        assert!(close(tilted.apply(p), carry.apply(p)));
    }
}
