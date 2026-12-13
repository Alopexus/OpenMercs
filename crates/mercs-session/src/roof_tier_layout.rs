//! **Which layout of the city roofs' tiers a flight takes** (ADR 0108):
//! the one in force ([`mercs_terrain::roofs::TIER_VERSION`]) for a flight
//! now, and for a replay the one its recording names, pinned over the
//! build of the mission as `crate::relief_recipe` pins the relief's recipe.
//! A recording made before the header named it (the first build of the
//! tiers, `a0a88e07`) was flown with the first.

use std::cell::Cell;

use mercs_terrain::roofs::{TIER_VERSION, tier_scale};

thread_local! {
    static PINNED: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Pin a replay's layout over the mission's build, or `None` after it.
pub fn pin(version: Option<u64>) {
    PINNED.with(|p| p.set(version));
}

/// The layout a flight builds its tiers by: the pinned one, else the one
/// in force.
#[must_use]
pub fn in_force() -> u64 {
    PINNED.with(Cell::get).unwrap_or(TIER_VERSION)
}

/// The layout a recording names, the first where it names none.
///
/// # Errors
///
/// A layout this build does not know.
pub fn of_recording(recorded: Option<u64>) -> Result<u64, String> {
    let version = recorded.unwrap_or(1);
    tier_scale(version)
        .map(|_| version)
        .ok_or_else(|| format!("its roof tiers' layout {version}, which this build does not know"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_that_names_no_layout_replays_the_first() {
        assert_eq!(of_recording(None), Ok(1));
        assert_eq!(of_recording(Some(2)), Ok(2));
        assert!(of_recording(Some(99)).is_err());
        assert_eq!(in_force(), TIER_VERSION);
        pin(Some(1));
        assert_eq!(in_force(), 1);
        pin(None);
        assert_eq!(in_force(), TIER_VERSION);
    }
}
