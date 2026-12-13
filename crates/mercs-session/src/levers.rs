//! **The environment's levers, as the simulation reads them** (ADR 0111).
//!
//! Every lever the session reads while it assembles a mission goes through
//! [`var`]: the environment's variable in a single-player flight, as it
//! always was, and nothing at all while a net game's mission is built
//! ([`Seal`]), so a net game's simulation takes the match's settings and
//! nothing else. The helpers below parse the credits', the corrections' and
//! the hidden failures' levers from any source of variables (`var`).

use std::cell::Cell;

thread_local! {
    static SEALED: Cell<bool> = const { Cell::new(false) };
}

/// **The lever `name`**: the environment's variable, or `None` while the
/// levers are sealed on this thread.
#[must_use]
pub fn var(name: &str) -> Option<String> {
    if sealed() {
        None
    } else {
        std::env::var(name).ok()
    }
}

/// Whether the levers are sealed on this thread.
#[must_use]
pub fn sealed() -> bool {
    SEALED.with(Cell::get)
}

/// **The levers sealed on this thread** for as long as this lives: what a
/// net game's mission is built under, so no environment lever reaches its
/// simulation. A seal inside a seal leaves them sealed when it goes.
#[must_use = "the levers are sealed only while the seal lives"]
pub struct Seal {
    was: bool,
}

impl Seal {
    pub fn new() -> Self {
        Self {
            was: SEALED.with(|sealed| sealed.replace(true)),
        }
    }
}

impl Default for Seal {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Seal {
    fn drop(&mut self) {
        SEALED.with(|sealed| sealed.set(self.was));
    }
}

/// The landing credit's lever (wave 5's D7): `player` for both original
/// builds' rule, every Mech's landing credited to the local player, the
/// control. Not a rule of the career: the credit moves no state a recording
/// replays (`mercs_sim::kill_credit`).
pub const LANDING_CREDIT_LEVER: &str = "MERCS_LANDING_CREDIT";

/// **Who a landing is credited to** for this flight: the last unit whose
/// damage reached the Mech, else nobody (the owner's Q5 of stage 7, both
/// presets), unless [`LANDING_CREDIT_LEVER`] says `player` (or `original`).
pub fn landing_credit_from(
    var: impl Fn(&str) -> Option<String>,
) -> mercs_sim::kill_credit::LandingCredit {
    let player = var(LANDING_CREDIT_LEVER)
        .is_some_and(|v| v.eq_ignore_ascii_case("player") || v.eq_ignore_ascii_case("original"));
    if player {
        mercs_sim::kill_credit::LandingCredit::Player
    } else {
        mercs_sim::kill_credit::LandingCredit::LastDamager
    }
}

/// The wreck's blast credit's lever (wave 5's D8): `wreck` (or `before`)
/// for this project's rule before, a wreck's blast and pops credited to the
/// wreck itself, so nobody's tally, the control. Not a rule of the career:
/// the credit moves no state a recording replays (`mercs_sim::kill_credit`).
pub const BLAST_CREDIT_LEVER: &str = "MERCS_BLAST_CREDIT";

/// **Who a wreck's blast and its pops are credited to** for this flight:
/// the wreck's killer, as both original builds credit them (the owner's Q4
/// of stage 8, both presets), unless [`BLAST_CREDIT_LEVER`] says `wreck`
/// (or `before`).
pub fn blast_credit_from(
    var: impl Fn(&str) -> Option<String>,
) -> mercs_sim::kill_credit::BlastCredit {
    let wreck = var(BLAST_CREDIT_LEVER)
        .is_some_and(|v| v.eq_ignore_ascii_case("wreck") || v.eq_ignore_ascii_case("before"));
    if wreck {
        mercs_sim::kill_credit::BlastCredit::Wreck
    } else {
        mercs_sim::kill_credit::BlastCredit::Killer
    }
}

/// The world collision credit's lever (wave 5's D8): `nobody` (or
/// `original`) for both original builds' rule, a Mech that dies against a
/// wall or a building credited to nobody, the control. Not a rule of the
/// career, as [`LANDING_CREDIT_LEVER`] is not.
pub const COLLISION_CREDIT_LEVER: &str = "MERCS_COLLISION_CREDIT";

/// **Who a collision with the world is credited to** for this flight: the
/// last unit whose damage reached the Mech, else nobody (the owner's Q5 of
/// stage 8, both presets, as a landing is), unless
/// [`COLLISION_CREDIT_LEVER`] says `nobody` (or `original`).
pub fn collision_credit_from(
    var: impl Fn(&str) -> Option<String>,
) -> mercs_sim::kill_credit::CollisionCredit {
    let nobody = var(COLLISION_CREDIT_LEVER)
        .is_some_and(|v| v.eq_ignore_ascii_case("nobody") || v.eq_ignore_ascii_case("original"));
    if nobody {
        mercs_sim::kill_credit::CollisionCredit::Nobody
    } else {
        mercs_sim::kill_credit::CollisionCredit::LastDamager
    }
}

/// The ammunition explosion's credit lever (wave 5's G12): `victim` (or
/// `before`) for this project's rule before, the blast of a bin going up
/// credited to the exploding Mech itself, so nobody's tally, the control.
/// Not a rule of the career: the credit moves no state a recording replays
/// (`mercs_sim::kill_credit`).
pub const AMMUNITION_CREDIT_LEVER: &str = "MERCS_AMMUNITION_CREDIT";

/// **Who an ammunition explosion's blast is credited to** for this flight:
/// whoever's blow set the bin off, as both original builds credit it (the
/// owner's Q7 of stage 9, both presets), unless [`AMMUNITION_CREDIT_LEVER`]
/// says `victim` (or `before`).
pub fn ammunition_credit_from(
    var: impl Fn(&str) -> Option<String>,
) -> mercs_sim::kill_credit::AmmunitionCredit {
    let victim = var(AMMUNITION_CREDIT_LEVER)
        .is_some_and(|v| v.eq_ignore_ascii_case("victim") || v.eq_ignore_ascii_case("before"));
    if victim {
        mercs_sim::kill_credit::AmmunitionCredit::Victim
    } else {
        mercs_sim::kill_credit::AmmunitionCredit::Attacker
    }
}

/// The binding corrections' lever (wave 5's G14 follow-up): `authored` (or
/// `original`) binds the tables as both builds bind them; otherwise
/// `mercs_sim::unbound_targets::CORRECTIONS` bind (dom1's hidden "inspect the
/// Leader" tied to the Leader, mcc4's POW Barracks records narrowed to the
/// three barracks), both presets.
pub const BINDING_CORRECTIONS_LEVER: &str = "MERCS_BINDING_CORRECTIONS";

/// **Whether the binding corrections apply** for this flight: they do (the
/// owner's answers to G14, both presets), unless
/// [`BINDING_CORRECTIONS_LEVER`] says `authored`.
pub fn binding_corrections_from(
    var: impl Fn(&str) -> Option<String>,
) -> mercs_sim::unbound_targets::BindingCorrections {
    let authored = var(BINDING_CORRECTIONS_LEVER).is_some_and(|v| {
        ["authored", "original"]
            .iter()
            .any(|word| v.trim().eq_ignore_ascii_case(word))
    });
    if authored {
        mercs_sim::unbound_targets::BindingCorrections::Authored
    } else {
        mercs_sim::unbound_targets::BindingCorrections::Corrected
    }
}

/// The hidden records' lever (wave 5's G14): `authored` (or `original`,
/// `hidden`) keeps a hidden record hidden when it fails, as both builds do;
/// otherwise each record `mercs_sim::hidden_failures::REVEALS` names (mcc7's
/// "Do not destroy POW Barracks") is shown on the pass it fails, both
/// presets. Not a rule of the career: visibility moves no state a recording
/// replays.
pub const HIDDEN_FAILURES_LEVER: &str = "MERCS_HIDDEN_FAILURES";

/// **Whether a hidden record named to be is shown when it fails** for this
/// flight: shown (the owner's answer to G13's follow-up, both presets),
/// unless [`HIDDEN_FAILURES_LEVER`] says `authored`.
pub fn hidden_failures_from(
    var: impl Fn(&str) -> Option<String>,
) -> mercs_sim::hidden_failures::HiddenFailures {
    let authored = var(HIDDEN_FAILURES_LEVER).is_some_and(|v| {
        ["authored", "original", "hidden"]
            .iter()
            .any(|word| v.trim().eq_ignore_ascii_case(word))
    });
    if authored {
        mercs_sim::hidden_failures::HiddenFailures::Authored
    } else {
        mercs_sim::hidden_failures::HiddenFailures::Shown
    }
}
