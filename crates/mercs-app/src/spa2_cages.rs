//! **spa2's three cages drop their Mechs as they rise** (wave 5, G8; the
//! owner's aside under stage 6's Q11: "if memory serves the carrier is
//! supposed to drop off hostile mechs, however it never does so").
//!
//! `spa2scn1` spawns its three Merc Mechs (groups 1 to 3) on the plates of
//! three cages, `SPA2ARE5` #3, #5 and #7: a `BOXY` scaled to a 5 m by 5 m
//! plate, kind 0, so its top holds a Mech up, with a larger `BOXY` hung off
//! it that is drawn only. Each cage holds 52 m over the ice until the
//! carrier arrives over it and then rises to y 600,000 in 910 ticks
//! ("enter1" to "enter3"). Both builds carry the Mech up only while the
//! plate climbs less than its support band (about 1,000 units plus the
//! Mech's field 0, 504 to 582) in one physical update; at period frame rates
//! the plate's peak 434 units a tick outran that, and the Mech fell to the
//! ice under the carrier, as the mission means.
//!
//! This project steps one tick at a time, so the plate never left the band:
//! in the owner's flight 1792335497 each Mech rode its cage to 6.8 to 7.7
//! km over the ice, stepped off when its hold expired, fell for 7,000 to
//! 7,700 ticks and was
//! killed by the landing, out of sight, credited to the player.
//!
//! **A correction, both presets** (`RULE` version 38, a placeholder;
//! `mercs_sim::path_motion::PathRepairs`): each of the three cages lets go
//! of what stands on it from the first tick it rises, its support withdrawn
//! ([`mercs_sim::path_motion::MovingPlacement::holds_up`]). The narrowest
//! form: no other moving support changes. See
//! `docs/behavior/face-tasks.md` (the cages are drawn black by their face
//! tasks) and `docs/formats/bwd-path-tasks.md`, *spa2's cages*.

/// The cages, as the resource and the placement key their path task moves.
pub const CAGES: [(&str, i16); 3] = [("SPA2ARE5", 3), ("SPA2ARE5", 5), ("SPA2ARE5", 7)];

/// Whether the path task on `resource`'s placement `key` is one of
/// [`CAGES`], which lets go of what stands on it as it rises.
#[must_use]
pub fn releases_rising(resource: &str, key: i16) -> bool {
    CAGES
        .iter()
        .any(|(name, k)| *k == key && name.eq_ignore_ascii_case(resource))
}

/// **spa2's carrier**, `SPA2ARE3` #2 (`V_1JMID`, "Mercenary Carrier"),
/// whose path task `droper` holds over each cage and then, authored, climbs
/// away at 305 units a tick (552 m/s) and flies on at 2,198 (about 4
/// km/s), from a hover.
pub const CARRIER: (&str, i16) = ("SPA2ARE3", 2);

/// **Whether the path task on `resource`'s placement `key` is spa2's
/// carrier**, which leaves at its own cruise speed (G9; the owner's Q20 of
/// stage 7, "flying off at an impossible speed. lets fix that too"; `RULE`
/// version 43, a placeholder, both presets): the segments after its last
/// hold are flown no faster than its fastest leg between the cages, 39.7
/// units a tick (72 m/s), as it flew them
/// (`mercs_sim::path_motion::departure_plan`). Nothing else changes.
#[must_use]
pub fn leaves_at_cruise(resource: &str, key: i16) -> bool {
    key == CARRIER.1 && resource.eq_ignore_ascii_case(CARRIER.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_carrier_leaves_at_cruise_and_nothing_else_does() {
        assert!(leaves_at_cruise("spa2are3", 2));
        assert!(leaves_at_cruise("SPA2ARE3", 2));
        // Its doors and window, the cages and the JumpShip.
        for (resource, key) in [
            ("SPA2ARE3", 3),
            ("SPA2ARE3", 5),
            ("SPA2ARE5", 3),
            ("SPA2ARE5", 0),
        ] {
            assert!(!leaves_at_cruise(resource, key));
        }
    }

    #[test]
    fn the_three_cages_release_and_nothing_else_does() {
        for key in [3, 5, 7] {
            assert!(releases_rising("spa2are5", key));
            assert!(releases_rising("SPA2ARE5", key));
        }
        // The JumpShip (#0), the cages' drawn boxes (#4, #6, #8), and the
        // carrier's resource.
        for key in [0, 4, 6, 8] {
            assert!(!releases_rising("SPA2ARE5", key));
        }
        assert!(!releases_rising("SPA2ARE3", 3));
    }
}
