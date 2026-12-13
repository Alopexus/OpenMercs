//! **The set-off sound, recovered** (read339, 2026-12-11; both presets):
//! the original asks for `STOP2WLK` (339) once, for the player's own Mech,
//! in the update its throttle first opens from a settled stand, to a walk
//! or to a run. Its control update writes the gait request and runs the
//! gait-sound helper `0x10028C64` before the animation sequencer revives
//! the walk cycle (`0x1000DD80`, then `0x1000D84B` on a later pass);
//! `ChassisAnimation::advance` writes the request and revives the cycle in
//! one call, so the helper, handed the gait after it, saw a walk asked of a
//! walk and was silent. The client hands it the gait the cycle had reached
//! before the update. Every other gait change sounds one update later than
//! before, as the original orders them.
//!
//! `MERCS_AUDIO_SET_OFF=silent` hands the helper the gait after the update
//! again: no 339, every other change as flown before.

use std::sync::OnceLock;

/// The lever's name.
pub const LEVER: &str = "MERCS_AUDIO_SET_OFF";

/// Whether the helper reads the gait from before the update (the default).
pub fn recovered() -> bool {
    static RECOVERED: OnceLock<bool> = OnceLock::new();
    *RECOVERED.get_or_init(|| {
        let silent = std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("silent"));
        println!(
            "audio: the set-off sound {} ({LEVER}=silent for the flown silence)",
            if silent {
                "silent, the gait helper handed the gait after the update (as flown before)"
            } else {
                "recovered: STOP2WLK (339) once as the throttle opens from a stand (read339)"
            }
        );
        !silent
    })
}

#[cfg(test)]
mod tests {
    use mercs_sim::audio::{GAIT_SOUND_CACHE_SETTLED, classic_gait_sound};

    #[test]
    fn reversing_from_rest_then_walking_sounds_each_transition_once() {
        use Gait::{Idle, Reverse, Walk};
        use mercs_sim::movement::{Gait, classic_gait_throttle, classic_select_gait};

        // Reverse is latched separately from the positive throttle ramp.
        // The cycle revives in walk before entering the reverse segment.
        let mut cache = GAIT_SOUND_CACHE_SETTLED;
        let heard: Vec<_> = [
            (Idle, true),
            (Walk, true),
            (Walk, true),
            (Reverse, true),
            (Reverse, true),
            (Reverse, false),
            (Reverse, false),
            (Walk, false),
            (Walk, false),
        ]
        .into_iter()
        .filter_map(|(before, reverse)| {
            let asked = classic_select_gait(classic_gait_throttle(0.5), before, reverse);
            classic_gait_sound(before as i8, asked.gait as i8, &mut cache)
        })
        .collect();
        assert_eq!(heard, [352, 338, 293, 339]);
    }

    /// **Setting off from a stand sounds `STOP2WLK` once** when the helper
    /// is handed the gait reached before the update and the request written
    /// in it (the original's order), to a walk and to a run, and not again
    /// while walking; handed the gait after the cycle's revival in the same
    /// update (as flown before), it is silent. Reaching a run still sounds
    /// `WALK2RUN`, and a stop `WLK2STOP`.
    #[test]
    fn setting_off_from_a_stand_sounds_stop2wlk_once_in_the_originals_order() {
        // (reached before, reached after, requested) a step.
        let walk = [
            (-1, 0, 0),
            (0, 0, 0),
            (0, 0, 0),
            (0, 0, -1),
            (0, -1, -1),
            (-1, -1, -1),
        ];
        let run = [(-1, 0, 1), (0, 0, 1), (0, 1, 1), (1, 1, 1), (1, 1, 1)];
        let play = |steps: &[(i8, i8, i8)], before: bool| -> Vec<i32> {
            let mut cache = GAIT_SOUND_CACHE_SETTLED;
            steps
                .iter()
                .filter_map(|&(was, now, asked)| {
                    classic_gait_sound(if before { was } else { now }, asked, &mut cache)
                })
                .collect()
        };
        assert_eq!(play(&walk, true), [339, 352]);
        assert_eq!(play(&walk, false), [352]);
        assert_eq!(play(&run, true), [339, 348]);
        assert_eq!(play(&run, false), [348]);
    }
}
