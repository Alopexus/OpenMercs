//! What the server's archive tests that hold a fight as it was measured
//! share (each test file takes it with `mod common;`).

use mercs_campaign::ruleset::{AiGroupFire, RangeFalloff, Ruleset};

/// **The fight's rules as when these tests were measured.** A test that
/// counts what a fight produces (a lock's hits, the impacts a pool had room
/// for) is pinned to the fight as it ran when its figures were taken, so that
/// a rule that changes a fight does not move it; this is the one place that
/// list is kept. A new rule that changes a fight adds its line here, and its
/// commit says which tests moved.
///
/// - `ai_group_fire = Cursor` (`RULE` 119, ADR 0241): the AI's pilots with a
///   mode press the cursor's trigger, one weapon a press, as before the rule.
///   Under the rule bet1scn1's two AI actors of pilot record 4 fire 14 to 19
///   group sweeps in ten seconds, which costs Classic's "pilot 1" lock its
///   one hit (lane alpha, 2026-12-07) and leaves single player's pool no slot
///   for one impact the client's copy has room for (68 impacts asked for
///   against 67, 2026-12-07). `RULE` 119's own evidence is `mercs-session`'s
///   `path_keep_off` tests.
/// - `range_falloff = Whole` (`RULE` 160, ADR 0334): a shot past its weapon's
///   listed range does its whole damage, as before the rule. Under the rule
///   bet1scn1's Mechs lose their parts at other moments, and single player's
///   full pool drops one of a pilot's impacts the client's copy has room for
///   (71 asked for against 70, 2026-12-24). `RULE` 160's own evidence is
///   `mercs-sim`'s `range_falloff` tests.
///
/// Each test adds what is its own on top (`lock.rs` pins the seeker `RULE`
/// 111 changed, for Enhanced).
pub fn fight_rules_as_measured(mut ruleset: Ruleset) -> Ruleset {
    ruleset.rules.ai_group_fire = AiGroupFire::Cursor;
    ruleset.rules.range_falloff = RangeFalloff::Whole;
    ruleset
}
