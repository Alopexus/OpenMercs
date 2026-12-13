//! **The original's slope term, derived, and a pull free of the frame rate**
//! ([ADR 0174](../../../docs/decisions/0174-a-slope-pull-free-of-the-frame-rate.md),
//! *accepted*; `docs/behavior/mech-movement.md`, *The slope term*).
//!
//! **The drive takes the pull under [`SlopePull::Pulled`]**, `RULE` version
//! 99, both presets (the owner's word, 2026-11-07: "Yes for both Enhanced
//! and Classic."): `MechState`'s drive asks the support for the face under
//! it and forms its command with [`drive_command`]. [`SlopePull::Level`],
//! no pull, is this project before the version (the 8-bit build's, whose
//! term rounds to zero) and `MERCS_SLOPE_PULL=level`. The rest of the module
//! is the instrument the ADR was derived with: the two builds' terms as they
//! run and the law they settle to, for tests and the client's census of the
//! game's ramps (`mercs-client`'s `mech_gait::slope_census`).
//!
//! # What the 16-bit build does, once a frame
//!
//! A frame is `n` whole ticks of the 182 Hz clock (`[0x100A6644]`, the clock
//! less its last reading, `0x10016022`). The physical update `0x1003880D`:
//!
//! 1. steps the signed-speed ramp, movement `+0x24` (`0x10038905`; helper
//!    `0x100253ED`): `current += elapsed * (target - current) / 90.5`, landing
//!    on the target if that would reach or pass it, or if the gap is under
//!    `1e-7` ([`classic16_ramp`]);
//! 2. drives the Mech along its heading at that `current` (`0x1003898F`);
//! 3. after the support query, adds the slope term to `current`
//!    (`0x1003974B`-`0x100397FE`, [`classic16_term`]):
//!    `current += gravity * s / n` where `|s| > limit`, on the ground
//!    (actor `+0x78`), over a face whose normal has a horizontal part.
//!
//! So the next frame's ramp starts from the pulled speed and takes back
//! `n / 90.5` of the gap. It settles at `target + gravity * s * (90.5 - n) / n²`
//! ([`classic16_settled`]): at one tick a frame the pull's full `gravity * s`
//! a tick against a half-second drive, at three ticks a ninth of it a tick.
//!
//! # What it was meant to do
//!
//! Dimensionally the term is an acceleration (`gravity` is units a tick a
//! tick, `s` the sine of the slope along the heading) and the only sound
//! use of the frame's ticks is to multiply by them, which is what the 8-bit
//! build writes (its `fixmul` by the tick count, [`classic8_term`], only
//! mistakes the count for a 16.16 fraction and so rounds to zero). Both builds
//! agree at one tick a frame, where the division and the multiplication are
//! the same: **gravity's pull along the slope, `gravity * s` a tick, fought
//! by the drive's half-second ramp**. That is a shift of the drive's target by
//! `gravity * s * 90.5`, the same for every chassis and every throttle.
//!
//! # The proposal
//!
//! Each tick, on the ground and under the drive, the drive's commanded speed
//! is shifted by [`pull_per_tick`] times the drive's response
//! ([`pulled_command`]); the drive then carries the Mech there with its own
//! response, as it carries any command. Its parts:
//!
//! - `s` is the full dot product of the heading with the face's unit normal
//!   ([`heading_slope`]): the 16-bit build's `heading_z * n_z + n_x`
//!   ([`classic16_slope`]) lacks the heading's `x` and so pulls a Mech on a
//!   face falling along world `x` whichever way it faces, across the slope
//!   too; the 8-bit build has the full product.
//! - the limit the original's: `|s| > 0.125` (7.18 degrees), or the planet's
//!   `+0x34` where positive ([`slope_limit`]; one planet, `PLT1`, 0.1).
//! - the pulled command keeps the command's side of zero: a Mech never slides
//!   backwards against its throttle, and one standing still holds its ground.
//!   The original at one tick a frame does both (a standing Mech on 20 degrees
//!   creeps downhill at 166 units a second).

use crate::movement::{HORIZONTAL_SPEED_DEAD_ZONE, SIGNED_SPEED_RAMP_TICKS, Vector3};

/// **Whether the drive feels the slope it walks on** (`RULE` version 99, ADR
/// 0174). The runtime hands it to every actor's integration
/// (`MechState::slope_pull`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SlopePull {
    /// No pull: a Mech keeps its horizontal speed up and down a slope. The
    /// 8-bit build's, whose term rounds to zero at every playable frame rate
    /// ([`classic8_term`]); this project before `RULE` version 99, every
    /// recording made before it, and `MERCS_SLOPE_PULL=level`. The default,
    /// so every harness and the soak fly as before.
    #[default]
    Level,
    /// **Gravity's pull along the heading's slope, fought by the drive**
    /// ([`drive_command`]): both columns' (the owner's word, 2026-11-07).
    Pulled,
}

/// **The drive's command under the pull**, units a tick along the heading:
/// `commanded` (the throttle's, before the drive's dead zone) through the
/// drive's dead zone, then shifted by `pull` ([`pull_per_tick`]) over the
/// drive's signed-speed response ([`pulled_command`]). A zero pull leaves
/// the command exactly as it was, dead zone and all, for the drive to treat
/// as it always has.
///
/// The drive (`movement::classic_drive_acceleration`, untouched) applies its
/// dead zone again to what this returns: a pulled command inside it, a
/// stall short of zero by under a two-thousandth of a unit a tick, is zero,
/// as the stall the clamp gives.
#[must_use]
pub fn drive_command(commanded: f32, pull: f32) -> f32 {
    if pull == 0.0 {
        return commanded;
    }
    let dead_zoned =
        if commanded < HORIZONTAL_SPEED_DEAD_ZONE && commanded > -HORIZONTAL_SPEED_DEAD_ZONE {
            0.0
        } else {
            commanded
        };
    pulled_command(dead_zoned, pull, SIGNED_SPEED_RAMP_TICKS)
}

/// The compiled slope limit, `[0x10099FEC]`: `0.125`, the sine of 7.18
/// degrees. Both builds test `|s|` strictly past it (8-bit `[0x10078C3C]`,
/// `0x2000` in 16.16).
pub const CLASSIC_SLOPE_LIMIT: f32 = 0.125;

/// The scale the planet loader applies to `PLNT +0x34` (`0x10071067`:
/// `fild`, `fmul [0x10088468]`), `2^-16`.
pub const PLANET_SLOPE_LIMIT_SCALE: f32 = 1.0 / 65_536.0;

/// The ramp helper's snap, `[0x100872C8]`: a gap under `1e-7` lands on the
/// target.
pub const CLASSIC_RAMP_SNAP: f32 = 1.0e-7;

/// The slope limit a map runs on: the planet record's `+0x34` scaled by
/// `2^-16` where it is positive (`0x1007105B`-`0x10071070`), else the
/// compiled [`CLASSIC_SLOPE_LIMIT`]. Of the 68 records only `PLT1`'s
/// (gravity 0.3) authors one, `6553`: `0.09999`, 5.74 degrees.
#[must_use]
pub fn slope_limit(planet_34: i32) -> f32 {
    if planet_34 > 0 {
        planet_34 as f32 * PLANET_SLOPE_LIMIT_SCALE
    } else {
        CLASSIC_SLOPE_LIMIT
    }
}

/// **The proposal's slope along the heading**: the heading (a horizontal unit,
/// `x` and `z`) against the face's unit normal. Positive where the face falls
/// away ahead (downhill), negative uphill, zero across the slope; for a face
/// of slope `a` taken head on it is `sin a`.
#[must_use]
pub fn heading_slope(forward_x: f32, forward_z: f32, normal: Vector3) -> f32 {
    forward_x * normal.x + forward_z * normal.z
}

/// **The 16-bit build's slope** (`0x100397A9`-`0x100397B5`):
/// `[actor+0xB8] * n_z + n_x`, the heading's `z` (`+0xB8`, the drive's `z`
/// factor at `0x100389D8`) times the normal's `z`, plus the normal's `x`
/// **without the heading's `x`** (`+0xBC`, which the drive multiplies by at
/// `0x100389C7`). The 8-bit build forms the full product (`0x10029CA0`-
/// `0x10029CDA`).
#[must_use]
pub fn classic16_slope(forward_z: f32, normal: Vector3) -> f32 {
    forward_z * normal.z + normal.x
}

/// **The 16-bit build's term, a frame's** (`0x100397BB`-`0x100397FE`): past
/// the limit either way, `gravity * s / ticks`, added to the signed speed;
/// else nothing. `gravity` is the map's `[0x10090148]` (`PLNT +0x08 * 2^-16 *
/// 0.0296`, [`crate::movement::ClassicGravity`]), `ticks` the frame's
/// `[0x100A6644]` (`fidiv`). The caller gates it as the update does: on the
/// ground, over a face whose normal's `x` or `z` is `1e-7` or more.
#[must_use]
pub fn classic16_term(gravity: f32, s: f32, limit: f32, ticks: u32) -> f32 {
    if s > limit || s < -limit {
        gravity * s / ticks as f32
    } else {
        0.0
    }
}

/// **The ramp helper `0x100253ED`** on the signed speed: the gap to the
/// target times the ticks since the last call over the duration (movement
/// `+0x30`, 90.5 once driven), landing on the target where the step would
/// reach or pass it or the gap is under [`CLASSIC_RAMP_SNAP`].
#[must_use]
pub fn classic16_ramp(current: f32, target: f32, duration: f32, elapsed: u32) -> f32 {
    let gap = target - current;
    if gap.abs() < CLASSIC_RAMP_SNAP {
        return target;
    }
    let step = elapsed as f32 * gap / duration;
    let passes = if gap < 0.0 { step <= gap } else { step >= gap };
    if passes { target } else { current + step }
}

/// **One frame of the 16-bit build**: the ramp, then the term. Returns the
/// speed the drive moves the Mech at this frame and the speed the next
/// frame's ramp starts from.
#[must_use]
pub fn classic16_frame(
    current: f32,
    target: f32,
    duration: f32,
    ticks: u32,
    term: f32,
) -> (f32, f32) {
    let driven = classic16_ramp(current, target, duration, ticks);
    (driven, driven + term)
}

/// **Where the 16-bit build settles**, the speed the drive moves at:
/// `target + gravity * s * (duration - n) / n²` past the limit. With the term
/// `q = gravity * s / n` a frame and the ramp taking back `n / duration` of
/// the gap, the fixed point `D = D + q + n (target - D - q) / duration`.
#[must_use]
pub fn classic16_settled(
    target: f32,
    gravity: f32,
    s: f32,
    limit: f32,
    duration: f32,
    ticks: u32,
) -> f32 {
    let q = classic16_term(gravity, s, limit, ticks);
    let n = ticks as f32;
    target + q * (duration - n) / n
}

/// The 8-bit build's fixed-point multiply: the 64-bit product shifted down
/// 16, rounded by the last bit shifted out (`imul`, `shrd eax, edx, 0x10`,
/// `adc eax, 0`).
#[must_use]
pub fn fixmul(a: i32, b: i32) -> i32 {
    let product = i64::from(a) * i64::from(b);
    ((product >> 16) + ((product >> 15) & 1)) as i32
}

/// **The 8-bit build's term, a frame's, in 16.16** (`0x10029CEF`-
/// `0x10029D15`): `fixmul(fixmul(gravity, s), ticks)` past `limit` either
/// way (`0x10029CE2`-`0x10029CED`), with `ticks` the frame's whole count
/// (`[0x100836B4]`, written by the clock at `0x1000FB4D`) **as a plain
/// integer**, so the product is `gravity * s * ticks / 65536`: zero, rounded,
/// below 34 ticks a frame on 30 degrees at gravity one.
#[must_use]
pub fn classic8_term(gravity: i32, s: i32, limit: i32, ticks: i32) -> i32 {
    if s > limit || s < -limit {
        fixmul(fixmul(gravity, s), ticks)
    } else {
        0
    }
}

/// **The proposal's pull, a tick's**: `gravity * s` past the limit either way,
/// else nothing; units a tick a tick. Both builds at one tick a frame.
#[must_use]
pub fn pull_per_tick(gravity: f32, s: f32, limit: f32) -> f32 {
    if s > limit || s < -limit {
        gravity * s
    } else {
        0.0
    }
}

/// **The proposal's command**: the drive's commanded speed (after its dead
/// zone) shifted by the pull over the drive's response, `commanded + pull *
/// response`, kept on the command's side of zero; a zero command stays zero.
///
/// The drive moves the velocity `(command - v) / response` a tick, so this is
/// the same as adding the pull to the velocity each tick, `v += (commanded -
/// v) / response + pull`, and it settles exactly where that does, on this
/// command, in the drive's own time (`1 - 1/e` in a response, 95% in three).
#[must_use]
pub fn pulled_command(commanded: f32, pull: f32, response: f32) -> f32 {
    let shifted = commanded + pull * response;
    if commanded > 0.0 {
        shifted.max(0.0)
    } else if commanded < 0.0 {
        shifted.min(0.0)
    } else {
        0.0
    }
}

/// One tick of the proposal along the heading, the drive's arithmetic: the
/// velocity moved a response's share of the way to [`pulled_command`].
#[must_use]
pub fn proposal_tick(velocity: f32, commanded: f32, pull: f32, response: f32) -> f32 {
    velocity + (pulled_command(commanded, pull, response) - velocity) / response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::{CLASSIC_GRAVITY_MAGNITUDE, SIGNED_SPEED_RAMP_TICKS};

    const G: f32 = CLASSIC_GRAVITY_MAGNITUDE;
    const TAU: f32 = SIGNED_SPEED_RAMP_TICKS;
    /// The Catapult's half throttle, 594 units a second at 182.017.
    const CATAPULT_HALF: f32 = 594.0 / 182.017;

    fn face(degrees: f32, falling_x: f32, falling_z: f32) -> Vector3 {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Vector3 {
            x: falling_x * sin,
            y: cos,
            z: falling_z * sin,
        }
    }

    fn iterate16(target: f32, s: f32, ticks: u32) -> f32 {
        let term = classic16_term(G, s, CLASSIC_SLOPE_LIMIT, ticks);
        let (mut current, mut driven) = (target, target);
        for _ in 0..20_000 {
            (driven, current) = classic16_frame(current, target, TAU, ticks, term);
        }
        driven
    }

    #[test]
    fn gravity_is_a_metre_a_second_squared_in_centimetres_a_tick() {
        // 0.0296 units a tick a tick at the ramp's 181 ticks a second is
        // 9.70 m/s^2 with a unit a centimetre: the term is an acceleration.
        let metres = G * 181.0 * 181.0 / 100.0;
        assert!((metres - 9.70).abs() < 0.01, "{metres}");
    }

    #[test]
    fn the_ramp_takes_its_share_and_lands_on_the_target() {
        assert!((classic16_ramp(0.0, 10.0, TAU, 1) - 10.0 / TAU).abs() < 1e-6);
        assert_eq!(classic16_ramp(0.0, 10.0, TAU, 91), 10.0);
        assert_eq!(classic16_ramp(9.0, 10.0, 1.0, 1), 10.0);
        assert_eq!(classic16_ramp(5.0, 5.0 + 5e-8, TAU, 1), 5.0 + 5e-8);
        assert!((classic16_ramp(10.0, 0.0, TAU, 3) - (10.0 - 30.0 / TAU)).abs() < 1e-5);
    }

    #[test]
    fn the_16_bit_closed_form_is_its_frames_fixed_point() {
        for ticks in [1, 2, 3, 6, 12] {
            for degrees in [10.0_f32, 20.0, 30.0] {
                for sign in [-1.0_f32, 1.0] {
                    let s = sign * degrees.to_radians().sin();
                    let iterated = iterate16(CATAPULT_HALF, s, ticks);
                    let closed =
                        classic16_settled(CATAPULT_HALF, G, s, CLASSIC_SLOPE_LIMIT, TAU, ticks);
                    assert!(
                        (iterated - closed).abs() < 1e-4,
                        "{ticks} ticks, {degrees} deg x {sign}: {iterated} against {closed}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_16_bit_build_at_20_degrees_loses_3_7_and_28_percent() {
        // Round nine's first read (ik-ramps' slope-term effect.txt).
        let up = -20.0_f32.to_radians().sin();
        for (ticks, loss) in [(3, 0.030), (2, 0.069), (1, 0.278)] {
            let settled = iterate16(CATAPULT_HALF, up, ticks);
            let share = 1.0 - settled / CATAPULT_HALF;
            assert!((share - loss).abs() < 0.001, "{ticks} ticks: {share}");
            let down = iterate16(CATAPULT_HALF, -up, ticks);
            assert!((down - CATAPULT_HALF - (CATAPULT_HALF - settled)).abs() < 1e-4);
        }
    }

    #[test]
    fn the_8_bit_term_rounds_to_zero_at_any_playable_rate() {
        let gravity = 0x794; // 0.0296 in 16.16, the loader's at multiplier one
        for (degrees, first) in [(10.0_f32, 98), (20.0, 50), (30.0, 34)] {
            let s = (degrees.to_radians().sin() * 65_536.0).round() as i32;
            for ticks in 1..first {
                assert_eq!(
                    classic8_term(gravity, s, 0x2000, ticks),
                    0,
                    "{degrees} {ticks}"
                );
                assert_eq!(
                    classic8_term(gravity, -s, 0x2000, ticks),
                    0,
                    "{degrees} {ticks}"
                );
            }
            assert_ne!(classic8_term(gravity, s, 0x2000, first), 0, "{degrees}");
            // What it would have been with the count in 16.16: the 16-bit
            // build's one-tick term, times the count.
            let meant = fixmul(fixmul(gravity, s), 3 << 16);
            let one_tick = G * degrees.to_radians().sin() * 3.0 * 65_536.0;
            assert!((meant as f32 - one_tick).abs() < 6.0, "{meant} {one_tick}");
        }
    }

    #[test]
    fn the_limit_is_strict_and_one_planet_moves_it() {
        assert_eq!(slope_limit(0), CLASSIC_SLOPE_LIMIT);
        assert_eq!(slope_limit(-5), CLASSIC_SLOPE_LIMIT);
        assert!((slope_limit(6553) - 0.099_990_845).abs() < 1e-8);
        assert_eq!(pull_per_tick(G, 0.125, CLASSIC_SLOPE_LIMIT), 0.0);
        assert_eq!(pull_per_tick(G, -0.125, CLASSIC_SLOPE_LIMIT), 0.0);
        assert!(pull_per_tick(G, 0.1251, CLASSIC_SLOPE_LIMIT) > 0.0);
        assert_eq!(classic16_term(G, 0.125, CLASSIC_SLOPE_LIMIT, 1), 0.0);
        // 7.18 degrees, head on.
        assert!((CLASSIC_SLOPE_LIMIT.asin().to_degrees() - 7.18).abs() < 0.01);
    }

    #[test]
    fn the_16_bit_slope_lacks_the_heading_s_x() {
        // A face falling toward -x at 20 degrees.
        let n = face(20.0, -1.0, 0.0);
        let sin = 20.0_f32.to_radians().sin();
        // Facing +x, up the face: both agree, uphill.
        assert!((heading_slope(1.0, 0.0, n) + sin).abs() < 1e-6);
        assert!((classic16_slope(0.0, n) + sin).abs() < 1e-6);
        // Facing -x, down the face: the proposal downhill, the 16-bit uphill.
        assert!((heading_slope(-1.0, 0.0, n) - sin).abs() < 1e-6);
        assert!((classic16_slope(0.0, n) + sin).abs() < 1e-6);
        // Facing +z, across it: the proposal nothing, the 16-bit uphill.
        assert_eq!(heading_slope(0.0, 1.0, n), 0.0);
        assert!((classic16_slope(1.0, n) + sin).abs() < 1e-6);
        // A face falling along z: the two agree whichever way.
        let m = face(20.0, 0.0, 1.0);
        for (fx, fz) in [(0.0, 1.0), (0.0, -1.0), (0.6, 0.8)] {
            assert!((heading_slope(fx, fz, m) - classic16_slope(fz, m)).abs() < 1e-6);
        }
    }

    #[test]
    fn the_proposal_is_the_16_bit_build_at_one_tick_a_frame() {
        // The 16-bit build's drive reads the speed before the term, a tick's
        // pull short of the proposal's: `T + p (tau - 1)` against `T + p tau`.
        for degrees in [10.0_f32, 20.0, 30.0] {
            for sign in [-1.0_f32, 1.0] {
                let s = sign * degrees.to_radians().sin();
                let p = pull_per_tick(G, s, CLASSIC_SLOPE_LIMIT);
                let proposal = pulled_command(CATAPULT_HALF, p, TAU);
                let original = iterate16(CATAPULT_HALF, s, 1);
                assert!((proposal - original - p).abs() < 1e-4, "{degrees} {sign}");
            }
        }
    }

    #[test]
    fn the_proposal_settles_on_its_command_in_the_drive_s_time() {
        let s = -20.0_f32.to_radians().sin();
        let p = pull_per_tick(G, s, CLASSIC_SLOPE_LIMIT);
        let goal = pulled_command(CATAPULT_HALF, p, TAU);
        // Every chassis and throttle loses the same: 0.916 units a tick.
        assert!((CATAPULT_HALF - goal - 0.916).abs() < 0.001, "{goal}");
        let mut v = CATAPULT_HALF;
        let mut ticks = 0;
        while (v - goal).abs() > 0.05 * (CATAPULT_HALF - goal) {
            v = proposal_tick(v, CATAPULT_HALF, p, TAU);
            ticks += 1;
        }
        // 95% of the way in three responses (271 ticks, 1.5 s).
        assert!((270..=272).contains(&ticks), "{ticks}");
    }

    /// **The drive's command**: no pull leaves the command exactly as it
    /// was, a creep inside the dead zone included; a pull takes the command
    /// through the dead zone first, so a creep stays a standstill.
    #[test]
    fn the_drive_command_takes_the_dead_zone_before_the_pull() {
        let creep = HORIZONTAL_SPEED_DEAD_ZONE / 2.0;
        for commanded in [3.0, -1.5, creep, -creep, 0.0] {
            assert_eq!(drive_command(commanded, 0.0).to_bits(), commanded.to_bits());
        }
        let down = pull_per_tick(G, 20.0_f32.to_radians().sin(), CLASSIC_SLOPE_LIMIT);
        assert_eq!(drive_command(creep, down), 0.0);
        assert_eq!(drive_command(-creep, -down), 0.0);
        assert_eq!(drive_command(3.0, down), pulled_command(3.0, down, TAU));
        assert_eq!(drive_command(-3.0, -down), pulled_command(-3.0, -down, TAU));
    }

    #[test]
    fn the_proposal_never_turns_a_mech_round_and_a_standing_one_holds() {
        let up = pull_per_tick(G, -30.0_f32.to_radians().sin(), CLASSIC_SLOPE_LIMIT);
        let down = -up;
        // A slow walk uphill stalls; it does not slide back.
        assert_eq!(pulled_command(0.5, up, TAU), 0.0);
        // Standing still holds, uphill or down.
        assert_eq!(pulled_command(0.0, up, TAU), 0.0);
        assert_eq!(pulled_command(0.0, down, TAU), 0.0);
        // Backing up the slope (facing down it, the pull positive) is slowed
        // and stops short of zero; backing down it (facing up) is sped up.
        assert_eq!(pulled_command(-0.5, down, TAU), 0.0);
        assert!(pulled_command(-3.0, down, TAU) > -3.0);
        assert!(pulled_command(-3.0, up, TAU) < -3.0);
        // Downhill forward is faster by the same amount uphill is slower.
        let fast = pulled_command(5.0, down, TAU) - 5.0;
        let slow = 5.0 - pulled_command(5.0, up, TAU);
        assert!((fast - slow).abs() < 1e-5);
    }
}
