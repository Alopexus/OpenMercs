//! **Whether a net game's bot turns on a human pilot who hits it** (both
//! columns, `RULE` version 136, ADR 0268; the owner on checklist 8, item 32:
//! "Bots should target and destroy other bots in a free-for-all net game,
//! though perhaps they should prioritize players over other bots if a player
//! opens fire on them").
//!
//! In a net game every world actor's own allegiance is the same, so the
//! original's reactive acquisition, which skips an attacker of the asker's
//! own side, never found the pilot who hit a bot (lane botdiag, 2026-12-09:
//! a bot kept its target until one of them died). Under [`BotReact::Pilot`]
//! it asks the net game's group relations instead, and of the attackers
//! takes only a human pilot. A single-player mission has no relations and is
//! not touched.

/// Whether a net game's bot turns on a human pilot who hits it (`RULE`
/// version 136).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BotReact {
    /// The bot keeps its target when a pilot hits it. Every recording made
    /// before `RULE` version 136, `MERCS_BOT_REACT=off`, and the runtime's
    /// default (harnesses, the soak).
    #[default]
    Kept,
    /// The bot turns on the pilot who hit it, for a hold after his last
    /// hit that lands. Both columns'.
    Pilot,
}

/// **How long a bot stays on a pilot after his last hit on it that lands**
/// (`RULE` 136): 10 s, [`crate::player_threat::THREAT_WINDOW_TICKS`] (1,820
/// ticks), the window in which a net game's AI actor already counts a
/// pilot's blows for its `PlayerActor`. Past it the bot chooses as before the
/// rule: the nearest live Mech its group sees as hostile.
pub const HOLD_TICKS: i32 = crate::player_threat::THREAT_WINDOW_TICKS;
