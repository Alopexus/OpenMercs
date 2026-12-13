//! **A class 8 craft's smoke leaves from behind its engines, not its nose**
//! (wave 5, R18; the owner's Q8 of stage 11: "the smoke stream that is
//! supposed to be coming from the back of the engines on the aerotech
//! fighters on big1scn1 is currently coming from the nose of the fighters,
//! so we'll want to fix that").
//!
//! **What both builds do.** The AI pre-update's tail runs the class 8
//! trail for an AI-controlled actor outside state 12 (16-bit `0x10009214`
//! from `0x10009068`; 8-bit `0x10005D40`). It carries two **model-local**
//! points, `(0, 0, -1000)` and `(0, 0, -1300)` (16-bit floats `0xC47A0000`
//! and `0xC4A28000` at `0x10009233`/`0x1000923A`; 8-bit integers
//! `0xFFFFFC18` and `0xFFFFFAEC` at `0x10005D5A`/`0x10005D62`), through the
//! world matrix of the actor's model node (`[actor + 0x40] + 0x3C`, 16-bit
//! `0x1005AFCD` then the affine point transform `0x10031730`; 8-bit
//! `0x10043C80` then `0x10023A20`, the same three rows and the
//! translation at `+0x24`), and hands the first point and the difference to
//! the missile trail's shed (16-bit `0x1004DCC4`; 8-bit `0x10038F50`). The
//! matrix is the one the model's own geometry is drawn by, and the
//! archive's models are authored nose at `+Z` (`AIRCRFTC`'s nose at the
//! model's `+Z` end, its engines and fins at the `-Z` end; every projectile
//! model likewise, `weapons-and-projectiles.md`), so both builds shed the
//! smoke 10 to 13 m **behind** the model's root, along its tail.
//!
//! **This project's misread.** `MissionRuntime::shed_class8_trail` (2026-09-17)
//! read the model as facing `-Z` and put the two points **ahead** of the
//! root along the heading, at the nose. The authored frame maps to the
//! world's by negating `X` alone (`mercs_assets::chassis_model::
//! MODEL_TO_WORLD_YAW_DEGREES`): an authored `-Z` is behind the heading
//! here too.
//!
//! **The correction, both presets** (`RULE` version 70, a placeholder):
//! under [`CraftTrail::Engines`] the points are taken where both builds
//! take them, behind the root. It is not presentation alone: the shed draws
//! sixty values from the simulation's random stream when its point lies
//! within the viewer's reach, so where the point lies decides, at the edge
//! of that reach, whether the draws are taken. [`CraftTrail::Nose`] is this
//! project's rule before, under which every recording made before version
//! 70 replays.

/// **Where a class 8 craft's smoke leaves it.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CraftTrail {
    /// This project's rule before `RULE` version 70: the two points ahead of
    /// the root, at the nose.
    #[default]
    Nose,
    /// Both builds: the model's own `(0, 0, -1000)` and `(0, 0, -1300)`,
    /// behind the root, from the engines.
    Engines,
}

impl CraftTrail {
    /// The lever's word: `nose` (`before`) or `engines` (`aft`).
    #[must_use]
    pub fn from_lever(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "nose" | "before" | "off" => Some(Self::Nose),
            "engines" | "aft" | "on" => Some(Self::Engines),
            _ => None,
        }
    }

    /// The trail's two points, as distances ahead of the root along the
    /// model's forward axis (negative behind it): the cloud's start and the
    /// end of the vector it is shed along.
    #[must_use]
    pub fn points(self) -> (f32, f32) {
        match self {
            Self::Nose => (-NEAR_Z, -FAR_Z),
            Self::Engines => (NEAR_Z, FAR_Z),
        }
    }
}

/// The trail's start in the model's own frame, `z` (both builds).
pub const NEAR_Z: f32 = -1_000.0;
/// The end of the vector it is shed along, `z` (both builds).
pub const FAR_Z: f32 = -1_300.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// Both builds shed behind the root; this project's rule before ahead.
    #[test]
    fn the_engines_are_behind_the_root_and_the_nose_ahead() {
        assert_eq!(CraftTrail::Engines.points(), (-1_000.0, -1_300.0));
        assert_eq!(CraftTrail::Nose.points(), (1_000.0, 1_300.0));
        assert_eq!(CraftTrail::default(), CraftTrail::Nose);
        assert_eq!(CraftTrail::from_lever("aft"), Some(CraftTrail::Engines));
        assert_eq!(CraftTrail::from_lever("before"), Some(CraftTrail::Nose));
        assert_eq!(CraftTrail::from_lever("tail"), None);
    }
}
