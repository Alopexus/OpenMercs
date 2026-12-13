//! **The cockpit view's hit jolt** (`docs/behavior/external-camera.md`,
//! *Mode 0: the hit jolt*): the original's three-key sequence, loaded by
//! `0x10032CFB` and played by `0x10022B1A` over the cockpit's view.
//!
//! The simulation asks for one (`MissionRuntime::player_jolts`); this holds
//! the keys and plays them. **Classic is the original's**: the kick from
//! the vector alone, in the world's axes. **Under the Enhanced HUD** (the
//! owner, 2026-10-02) a projectile's kick keeps the original's keys and
//! eases but is sized by the blows of its step, as the displays' shake is
//! ([`crate::cockpit_instruments::hit_strength`]), and turned to the side
//! the shot came from: its pitch by the shot's travel along the cockpit's
//! facing, a yaw by its travel across, the eye moved along it. **The
//! cockpit is what the blow throws** (the owner, after his first flight):
//! it is jolted harder than the head inside it, so the view moves toward
//! the shot, the head left behind ([`enhanced_full`]'s sign;
//! `MERCS_COCKPIT_JOLT_SENSE=head` the other way, the first build's). A
//! landing and a collision are the original's in both.

use mercs_sim::movement::Vector3;

/// **The keys' lengths in ticks**: 0.2, 0.5 and 0.2 seconds, each
/// truncated as the key store takes them (`0x10022EED`, × 181).
pub const KEY_TICKS: [u32; 3] = [36, 90, 36];
/// The pitch kick when the vector is straight up or down, `[0x10087E78]`,
/// times its `y`.
const STRAIGHT_PITCH: f32 = 30.0;
/// Otherwise the pitch kick is this times `y − z`, `[0x10087E7C]`.
const ACROSS_PITCH: f32 = 5.0;
/// The eye's kick along the vector, `[0x10087E80]` (the 8-bit build's
/// −25): against a shot's travel, down for a landing.
const SHIFT: f32 = -10.0;
/// What the second key holds of the first, negated (`[0x10087E84]`).
const REBOUND: f32 = 2.0;
/// Below this a ramp's gap is closed outright (`[0x100872C8]`).
const CLOSED: f32 = 1.0e-7;

/// **The Enhanced HUD's kick for a full blow** (the displays' full shake,
/// 20 damage or a PPC's 10): this project's, the owner's to tune
/// (`MERCS_COCKPIT_JOLT=<degrees>,<units>`). A level shot's original kick
/// is 5 degrees and 10 units whatever its damage.
pub const ENHANCED_FULL_DEGREES: f32 = 6.0;
pub const ENHANCED_FULL_SHIFT: f32 = 15.0;

/// A kick, or the offset now: the eye moved in the world's axes, the pitch
/// in degrees positive down (the original's; the ejection's 90 looks
/// straight down), the yaw in degrees positive to the pilot's left (the
/// glance's).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Offset {
    pub shift: [f32; 3],
    pub pitch: f32,
    pub yaw: f32,
}

impl Offset {
    fn channels(self) -> [f32; 5] {
        [
            self.shift[0],
            self.shift[1],
            self.shift[2],
            self.pitch,
            self.yaw,
        ]
    }

    fn of(channels: [f32; 5]) -> Self {
        Self {
            shift: [channels[0], channels[1], channels[2]],
            pitch: channels[3],
            yaw: channels[4],
        }
    }
}

/// **The original's kick for a vector** (`0x10032D2B`–`0x10032DAB`):
/// normalised; a pitch of `30·y` when it has no `x` and no `z` at all,
/// otherwise `5·(y − z)`, in the world's axes; the eye `−10` along it. A
/// zero vector, which the original would divide by, kicks nothing here.
#[must_use]
pub fn classic_kick(vector: Vector3) -> Option<Offset> {
    let length = (vector.x * vector.x + vector.y * vector.y + vector.z * vector.z).sqrt();
    if length <= 0.0 || !length.is_finite() {
        return None;
    }
    let n = [vector.x / length, vector.y / length, vector.z / length];
    let pitch = if n[0] == 0.0 && n[2] == 0.0 {
        STRAIGHT_PITCH * n[1]
    } else {
        ACROSS_PITCH * (n[1] - n[2])
    };
    Some(Offset {
        shift: n.map(|c| c * SHIFT),
        pitch,
        yaw: 0.0,
    })
}

/// **The Enhanced HUD's kick for a shot**: its travel taken into the
/// cockpit's frame (`facing` the cockpit's heading in degrees, `+Z` at
/// zero as the camera's), the head thrown along it: a shot from ahead
/// tips the view up and one from behind down, one from the left turns it
/// right; all of it `strength` (`0..=1`) of `full`, whose sign says
/// whether the head (positive) or the cockpit (negative) is thrown.
#[must_use]
pub fn enhanced_kick(
    travel: Vector3,
    facing_degrees: f32,
    strength: f32,
    full: Offset,
) -> Option<Offset> {
    let length = (travel.x * travel.x + travel.y * travel.y + travel.z * travel.z).sqrt();
    if length <= 0.0 || !length.is_finite() || strength <= 0.0 {
        return None;
    }
    let n = [travel.x / length, travel.y / length, travel.z / length];
    let (sin, cos) = facing_degrees.to_radians().sin_cos();
    // The camera's forward at a heading is (sin, 0, cos), and a heading
    // grows to the pilot's left (the glance's sign), so the pilot's right
    // is (−cos, 0, sin).
    let ahead = n[0] * sin + n[2] * cos;
    let right = -n[0] * cos + n[2] * sin;
    let strength = strength.min(1.0);
    Some(Offset {
        shift: n.map(|c| c * full.shift[0] * strength),
        pitch: full.pitch * ahead * strength,
        // Thrown to the right is a turn to the right: the glance's left
        // negated.
        yaw: -full.yaw * right * strength,
    })
}

/// The full blow's kick under the Enhanced HUD: its degrees for the pitch
/// and the yaw, its units for the eye (in `shift[0]`); **negative, the
/// cockpit thrown**, so the eye moves back toward the shot and the view
/// turns to it, unless `MERCS_COCKPIT_JOLT_SENSE=head`.
#[must_use]
pub fn enhanced_full() -> Offset {
    let sense = if std::env::var("MERCS_COCKPIT_JOLT_SENSE")
        .is_ok_and(|v| v.trim().eq_ignore_ascii_case("head"))
    {
        1.0
    } else {
        -1.0
    };
    let lever = std::env::var("MERCS_COCKPIT_JOLT").ok();
    let mut parts = lever
        .as_deref()
        .unwrap_or("")
        .split(',')
        .map(|p| p.trim().parse::<f32>().ok());
    let degrees = parts.next().flatten().unwrap_or(ENHANCED_FULL_DEGREES);
    let units = parts.next().flatten().unwrap_or(ENHANCED_FULL_SHIFT);
    Offset {
        shift: [units * sense, 0.0, 0.0],
        pitch: degrees * sense,
        yaw: degrees * sense,
    }
}

/// **The jolt playing**, the playback's state: the keys loaded, the key
/// it is on, the ticks counted into it, and the five ramps (the eye's
/// three, the pitch, the yaw; the original's roll is zero in every key).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Jolt {
    keys: [[f32; 5]; 3],
    key: usize,
    counted: u32,
    current: [f32; 5],
    target: [f32; 5],
    running: bool,
}

impl Jolt {
    /// Whether a jolt is playing, which refuses another (`0x10022F11`).
    #[cfg(test)]
    #[must_use]
    pub fn running(&self) -> bool {
        self.running
    }

    /// **Load a kick's keys and start** (`0x10032DAE`–`0x10032E58`): the
    /// kick over 0.2 s, half of it back over 0.5 s, then home over 0.2 s;
    /// refused while one plays. The first key eases from where the view
    /// stands, which is the plain view, nothing.
    pub fn start(&mut self, kick: Offset) -> bool {
        if self.running {
            return false;
        }
        let first = kick.channels();
        self.keys = [first, first.map(|c| -c / REBOUND), [0.0; 5]];
        self.key = 0;
        self.counted = 0;
        self.current = [0.0; 5];
        self.target = first;
        self.running = true;
        true
    }

    /// **Drop it** (`0x10022E55`): the cockpit's first frame, so a jolt
    /// asked for outside the cockpit never plays.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// **`ticks` more of it** (`0x10022B1A`): ended once the last key has
    /// run, the offset snapping home; otherwise the ticks counted into the
    /// key, the next loaded when they reach its length (its ramps starting
    /// from where they stand, and not moving the update they are loaded),
    /// and every other ramp eased.
    pub fn step(&mut self, ticks: u32) {
        if !self.running {
            return;
        }
        if self.key >= KEY_TICKS.len() {
            self.reset();
            return;
        }
        self.counted += ticks;
        if self.counted >= KEY_TICKS[self.key] {
            self.counted = 0;
            self.key += 1;
            if let Some(key) = self.keys.get(self.key) {
                self.target = *key;
                return;
            }
        }
        // The key whose ramps these are: the last one once all have run.
        let constant = KEY_TICKS[self.key.min(KEY_TICKS.len() - 1)] as f32;
        for (current, target) in self.current.iter_mut().zip(self.target) {
            *current = ease(*current, target, ticks as f32, constant);
        }
    }

    /// The offset now.
    #[must_use]
    pub fn offset(&self) -> Offset {
        if self.running {
            Offset::of(self.current)
        } else {
            Offset::default()
        }
    }
}

/// **The ease every ramp takes** (`0x100253ED`, the glance's): `elapsed`
/// ticks over `constant` of the gap closed, snapping to the target where
/// that would reach or pass it, or the gap is all but closed.
fn ease(current: f32, target: f32, elapsed: f32, constant: f32) -> f32 {
    let gap = target - current;
    if gap.abs() < CLOSED {
        return target;
    }
    let step = elapsed * gap / constant;
    if step.abs() >= gap.abs() {
        target
    } else {
        current + step
    }
}

/// A kick scaled by the owner's lever, for the original's too:
/// `MERCS_COCKPIT_JOLT=off` (or `0`) none.
#[must_use]
pub fn lever_allows() -> bool {
    !std::env::var("MERCS_COCKPIT_JOLT").is_ok_and(|v| matches!(v.trim(), "off" | "0"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// **The original's kicks**: a landing's `(0, +, 0)` thirty degrees
    /// down and the eye ten units down; a level shot along `+Z` five up and
    /// the eye ten back against it; one along `X` no pitch at all.
    #[test]
    fn the_originals_kicks_go_by_the_worlds_axes() {
        let landing = classic_kick(v(0.0, 9.0, 0.0)).unwrap();
        assert_eq!(landing.pitch, 30.0);
        assert_eq!(landing.shift, [0.0, -10.0, 0.0]);
        let along_z = classic_kick(v(0.0, 0.0, 280.0)).unwrap();
        assert_eq!(along_z.pitch, -5.0);
        assert_eq!(along_z.shift, [0.0, 0.0, -10.0]);
        let along_x = classic_kick(v(280.0, 0.0, 0.0)).unwrap();
        assert_eq!(along_x.pitch, 0.0);
        assert!(classic_kick(v(0.0, 0.0, 0.0)).is_none());
    }

    /// **The envelope, at the original's ~2.5 ticks a frame and a tick at a
    /// time**: the peak about 0.63 of the kick near tick 35, a swing past
    /// level to about −0.09 near tick 125, home at the end; nothing left
    /// after 162 ticks and a few.
    #[test]
    fn the_envelope_peaks_swings_back_and_ends() {
        let mut jolt = Jolt::default();
        assert!(jolt.start(Offset {
            pitch: 1.0,
            ..Offset::default()
        }));
        let mut trace = Vec::new();
        for _ in 0..170 {
            jolt.step(1);
            trace.push(jolt.offset().pitch);
        }
        let (peak_at, peak) = trace
            .iter()
            .copied()
            .enumerate()
            .fold((0, f32::MIN), |a, (i, p)| if p > a.1 { (i, p) } else { a });
        assert!((0.6..0.66).contains(&peak), "peak {peak}");
        assert!((33..=37).contains(&peak_at), "at {peak_at}");
        let trough = trace.iter().copied().fold(f32::MAX, f32::min);
        assert!((-0.11..-0.07).contains(&trough), "trough {trough}");
        assert!(!jolt.running() && jolt.offset() == Offset::default());
        assert!(trace[160].abs() < 0.05);
    }

    /// **One at a time**: a kick while one plays is refused, as the
    /// loader's `0x10022F11` test refuses it, and a reset drops it.
    #[test]
    fn a_jolt_refuses_another_until_it_ends_or_is_dropped() {
        let mut jolt = Jolt::default();
        let kick = classic_kick(v(0.0, 1.0, 0.0)).unwrap();
        assert!(jolt.start(kick));
        jolt.step(10);
        assert!(!jolt.start(kick));
        jolt.reset();
        assert_eq!(jolt.offset(), Offset::default());
        assert!(jolt.start(kick));
    }

    /// **The Enhanced HUD's kick goes by the side and the damage**: a shot
    /// from ahead tips the view up, from behind down, from the left turns
    /// it right, and a quarter blow a quarter of the full kick.
    #[test]
    fn the_enhanced_kick_turns_to_the_side_and_scales_with_the_blow() {
        let full = Offset {
            shift: [15.0, 0.0, 0.0],
            pitch: 6.0,
            yaw: 6.0,
        };
        // Facing +Z: a shot from ahead travels −Z.
        let ahead = enhanced_kick(v(0.0, 0.0, -1.0), 0.0, 1.0, full).unwrap();
        assert!((ahead.pitch + 6.0).abs() < 1e-5 && ahead.yaw.abs() < 1e-5);
        let behind = enhanced_kick(v(0.0, 0.0, 1.0), 0.0, 1.0, full).unwrap();
        assert!((behind.pitch - 6.0).abs() < 1e-5);
        // Facing +Z the pilot's left is +X, so a shot from the left
        // travels −X, to the pilot's right.
        let left = enhanced_kick(v(-1.0, 0.0, 0.0), 0.0, 1.0, full).unwrap();
        assert!((left.yaw + 6.0).abs() < 1e-5, "a turn right: {left:?}");
        assert_eq!(left.shift, [-15.0, 0.0, 0.0], "along the shot");
        // Turned half round, ahead is behind.
        let turned = enhanced_kick(v(0.0, 0.0, -1.0), 180.0, 1.0, full).unwrap();
        assert!((turned.pitch - 6.0).abs() < 1e-4);
        let quarter = enhanced_kick(v(0.0, 0.0, -1.0), 0.0, 0.25, full).unwrap();
        assert!((quarter.pitch + 1.5).abs() < 1e-5);
        assert!(enhanced_kick(v(0.0, 0.0, -1.0), 0.0, 0.0, full).is_none());
        // **The default throws the cockpit**: a shot from ahead and to the
        // left tips the view down and turns it left, toward the shot, the
        // eye moved back against the shot's travel.
        if std::env::var("MERCS_COCKPIT_JOLT_SENSE").is_err()
            && std::env::var("MERCS_COCKPIT_JOLT").is_err()
        {
            let from_front_left = v(-0.7, 0.0, -0.7);
            let kick = enhanced_kick(from_front_left, 0.0, 1.0, enhanced_full()).unwrap();
            assert!(kick.pitch > 0.0, "down, toward it: {kick:?}");
            assert!(kick.yaw > 0.0, "left, toward it: {kick:?}");
            assert!(
                kick.shift[0] > 0.0 && kick.shift[2] > 0.0,
                "against its travel"
            );
        }
    }
}
