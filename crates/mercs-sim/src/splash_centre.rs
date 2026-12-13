//! **Where a splash measures its reach from** (wave 5, V11; ADR section a
//! placeholder; the owner's note 3 of stage 6 and his "Agreed." after the
//! stage 7 research read).
//!
//! **What both original builds do.** The splash sweep walks every actor and
//! measures from the actor's node position, `+0x50..+0x58`, to the burst,
//! against the effect's radius plus the actor's collision radius (`+0xE1C`,
//! `MGEO` field 6): 16-bit `0x10012B59`, the node's `+0x50`, `+0x54` and
//! `+0x58` less the burst at `0x10012BBE`-`0x10012BDF`, the radius sum at
//! `0x10012BE5`; 8-bit `0x1000D0B0`, the same three at `0x1000D104`-
//! `0x1000D11D` and `+0xE1C` at `0x1000D11F`, with the fixed-point build's
//! own approximate length (`(4 max + mid + min) / 4`, `0x1000D139`-
//! `0x1000D15F`). That node position is the object's origin: `MGEO` field 0
//! over its support, at the model's root
//! (`crate::mech::MechState::classic_origin`).
//!
//! **This project measured from the actor's position**, its frame on the
//! ground, which for a Mech is its soles (an origin 440 to 890 units lower
//! than the original's) and for a flyer is the frame its model hangs
//! 10,000 units over (`AIRCRFTA`'s root): so no splash ever reached bet1's
//! helicopter, in either preset. [`SplashCentre::Origin`] is the recovery,
//! in both presets; [`SplashCentre::Position`] is every recording made before
//! `RULE` version 36 (a placeholder).

use crate::mech::MechState;
use crate::movement::Vector3;

/// Where the splash sweep measures an actor from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplashCentre {
    /// **This project's before `RULE` version 36**: the actor's position,
    /// its frame on the ground.
    Position,
    /// **Both original builds**: the object's origin, the model's root,
    /// `MGEO` field 0 over the support and carried round a topple's arc.
    #[default]
    Origin,
}

impl SplashCentre {
    /// The point the sweep measures `mech` from under this rule.
    #[must_use]
    pub fn of(self, mech: &MechState) -> Vector3 {
        match self {
            Self::Position => mech.position,
            Self::Origin => mech.classic_origin(),
        }
    }
}

/// The census's kinds of actor: a Mech, any other actor on the ground (a
/// vehicle, an emplacement), and a flyer (`MechState::flies`, its model
/// drawn clear of its support).
pub const CENSUS_KINDS: [&str; 3] = ["Mech", "ground vehicle", "flyer"];

/// **The splash centre's census, per opportunity** (V11, a diagnostic):
/// at every actor the splash sweep tests, whether the burst reaches it from
/// its position and from its origin, the runtime's rule driving the fight
/// (`MissionRuntime::splash_census`). Per kind of [`CENSUS_KINDS`]:
/// `[tests, both reach, the position alone, the origin alone]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SplashCensus {
    pub by_kind: [[u64; 4]; 3],
}

impl SplashCensus {
    /// The kind of `mech` in [`CENSUS_KINDS`].
    #[must_use]
    pub fn kind_of(mech: &MechState) -> usize {
        if mech.flies() {
            2
        } else if mech.is_mech() {
            0
        } else {
            1
        }
    }

    /// Record one test of `kind`.
    pub fn record(&mut self, kind: usize, from_position: bool, from_origin: bool) {
        let Some(row) = self.by_kind.get_mut(kind) else {
            return;
        };
        row[0] += 1;
        match (from_position, from_origin) {
            (true, true) => row[1] += 1,
            (true, false) => row[2] += 1,
            (false, true) => row[3] += 1,
            (false, false) => {}
        }
    }

    /// Add another census to this one.
    pub fn add(&mut self, other: &Self) {
        for (row, more) in self.by_kind.iter_mut().zip(&other.by_kind) {
            for (count, extra) in row.iter_mut().zip(more) {
                *count += extra;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_census_counts_each_answer_by_kind() {
        let mut census = SplashCensus::default();
        census.record(0, true, true);
        census.record(0, true, false);
        census.record(2, false, true);
        census.record(2, false, false);
        census.record(7, true, true);
        assert_eq!(census.by_kind[0], [2, 1, 1, 0]);
        assert_eq!(census.by_kind[2], [2, 0, 0, 1]);
        let mut total = SplashCensus::default();
        total.add(&census);
        total.add(&census);
        assert_eq!(total.by_kind[2], [4, 0, 0, 2]);
    }
}
