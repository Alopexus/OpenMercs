//! What the integration binary's modules share (the tests' audit, 2026-12-08, decision 6).
//!
//! Before this module each file pasted its own `fn archive()` (79 of them) and its own
//! `StandIns { .. }` literal of 26 fields (66 of them), so a rule that added a `StandIns` field
//! edited 66 files. A module now takes `archive()` and `stand_ins()` from here and says, by
//! struct update, only the fields where it differs: `StandIns { ground_relief: true, ..stand_ins() }`.
//!
//! **A new `StandIns` field is set once, in [`stand_ins`].**

use mercs_sim::convergence::{Convergence, MINIMUM_CONVERGENCE_DISTANCE};
use mercs_sim::mission_runtime::{
    FacingHeading, HeatOverridePenalty, LegLoss, OVERRIDE_STRUCTURE_SHARE, StandIns,
};

/// The original archive's bytes, from `MERCS_PRJ`. Panics, naming the path, when it is unset or
/// unreadable: an archive test is `#[ignore]`d and run on purpose.
pub fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

/// The archive's bytes, or `None` when `MERCS_PRJ` is unset (the render tests skip then, and say so).
/// Panics when it is set and unreadable.
pub fn archive_if_set() -> Option<Vec<u8>> {
    let path = std::env::var("MERCS_PRJ").ok()?;
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

/// The stand-ins every integration test assembles a mission with unless it says otherwise.
///
/// Every switch is the recovered or measured behaviour rather than a shipped balance choice, so
/// a test measures what the archive authored; a module that wants another value for a field
/// names it with struct update (`StandIns { place_player_at_spawn: false, ..stand_ins() }`).
/// The values are those the 66 pasted literals held where they did not say otherwise; a field a
/// later rule adds is given its value here, once.
pub fn stand_ins() -> StandIns {
    StandIns {
        target_radius: 3_000.0,
        target_range: 10_000.0,
        destruction_threshold: 40.0,
        player_actor: 0,
        muzzle_height: 800.0,
        stand_in_actor: None,
        ai_circle_strafe: false,
        // The shipped setting: a leg holds once and goes the second
        // time. See ADR 0013.
        leg_loss: LegLoss::TwoStage,
        facing_heading: FacingHeading::Torso,
        // The archive's own numbers: a test measures what it
        // authored, not the shipped balance. See ADR 0014.
        durability_scale: 1.0,
        difficulty: None,
        // **The player where the mission puts him**, which is the configuration a
        // parked group is authored for. Left at the world origin he satisfies
        // reach objectives he has not reached and releases reserves early (see
        // the effects handover). A module that walks him from the origin says `false`.
        place_player_at_spawn: true,
        spawn_fall_is_harmless: false,
        // **The recovered aim-distance fire**, so a test measures the kernel's own
        // trajectory rather than a balance choice; the soak takes the shipped
        // one and moves with it. See ADR 0018.
        convergence: Convergence::Classic,
        convergence_minimum: MINIMUM_CONVERGENCE_DISTANCE,
        heat_override_penalty: HeatOverridePenalty::CentreTorso,
        heat_override_share: OVERRIDE_STRUCTURE_SHARE,
        ai_needs_line_of_fire: false,
        ai_clears_wrecks: false,
        flyers_give_way: false,
        ground_relief: false,
        reticle_takes_first_press: false,
        lock_with_any_launcher: false,
        lock_needs_sight: false,
        narc_plants_beacon: true,
        group_volleys: true,
    }
}
