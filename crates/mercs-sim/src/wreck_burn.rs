//! **A wreck's fire follows the wreck, and a falling flyer's burns until it
//! lands** (wave 5, V11; ADR section a placeholder; the owner's Q3 and Q2 of
//! stage 6).
//!
//! **What both original builds do.** A Mech's destroyed arm calls the burn on
//! every update while its deadline (`+0xDBC`, `now + 0x712` at the death) is
//! clear (16-bit `0x1003B677`-`0x1003B6ED`, the call at `0x1003B6D3`; 8-bit
//! `0x1002AF7E`-`0x1002AFC6`, the call at `0x1002AFBE`), and the burn spawns
//! every pop at the object's position as it is on that update (16-bit
//! `0x1003292E` reads `+0x50..+0x58`, 8-bit `0x100247B0` the same). So a
//! wreck that moves after its death (a Mech killed in mid-jump falling, a
//! flyer's wreck coming down, a wreck the collision solver moves) takes its
//! fire with it. This project's pool
//! keeps each burn where the death lit it (`crate::effects::Wreck`), and
//! before this moved only a falling flyer's (V10).
//!
//! **The recovery, in both presets** (Q3: "yes, lets recover that for every
//! wreck."): under [`WreckBurn::Follows`] every burning wreck's fire is moved
//! to the wreck's origin (`crate::mech::MechState::classic_origin`) on every
//! update of the wreck, as the original's burn reads it.
//!
//! **And the correction, in both presets** (Q2: "Yes, burn until it lands."):
//! a flyer's wreck let go to fall (`crate::flyer_wrecks`) holds its burn's
//! deadline open while it is in the air, so the fire does not go out half way
//! down a long fall; from the landing (or from coming apart on the way) it
//! burns its own `0x712` ticks, as a wreck on the ground does from its death.
//! The original's deadline runs from the death and its flyer never falls, so
//! there is no original remainder to keep: a falling wreck's burn is the
//! burn the original lights at the death, run from where the wreck comes to
//! rest.
//!
//! [`WreckBurn::AtDeath`] is every recording made before `RULE` version 36
//! (a placeholder): the burn stays where the death lit it, but for V10's
//! falling flyer, whose burn follows it and lapses after its `0x712` ticks.

/// Where a wreck's fire burns, and how long a falling flyer's lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WreckBurn {
    /// **This project's before `RULE` version 36**: where the death lit it;
    /// only a falling flyer's follows its wreck, and it lapses after its
    /// `0x712` ticks wherever the wreck is.
    AtDeath,
    /// **Both original builds' burn, and the owner's long fall**: every
    /// wreck's fire at its origin on every update, and a falling flyer's
    /// held until it lands.
    #[default]
    Follows,
}

impl WreckBurn {
    /// Whether a wreck that is not a falling flyer carries its fire.
    #[must_use]
    pub fn follows_every_wreck(self) -> bool {
        self == Self::Follows
    }

    /// Whether a flyer's wreck still in the air holds its burn open.
    #[must_use]
    pub fn holds_a_fall(self) -> bool {
        self == Self::Follows
    }
}
