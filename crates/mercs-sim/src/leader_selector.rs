//! **Where a rule that names the group's leader sends an actor** (`RULE`
//! version 151, ADR 0323; the owner, 23 December 2026, asked whether the
//! second of two wingmen, who after a kill walked to the wrong place, should
//! be mended: "yes to all").
//!
//! `DEFLT`'s way back from a kill is *follow* `0x2201`, the leader of the
//! asking actor's group. Both builds' state entry (`0x1000AF67`) expands a
//! destination with a selector bit through the acquisition search
//! (`0x100094AA`, `0x100098FF`), which answers `0x2201` with the group's
//! recorded leader (`0x1002A689`), and writes that handle to both of the
//! actor's targets. A leader sent to follow himself goes idle first. When a
//! leader dies the next living member takes his place (`0x1000930C`) and
//! whoever followed him follows it (`0x10009417`).
//!
//! This simulation kept the raw word, which reads as the actor in **world
//! slot 1**. In the player's group the first wingman was idled as if he led
//! it and then sent back to the player, so it was the second who walked to
//! whoever stood in slot 1.
//!
//! **Mended for the player's group.** The other groups' actors name the
//! leader by the same rules, and expanding theirs moves enemies: see the
//! census in ADR 0323.

/// Whose rules have the leader's selector expanded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LeaderSelector {
    /// Nobody's: the raw word, world slot 1. Every recording made before
    /// `RULE` version 151, the soak and the harnesses.
    #[default]
    WorldSlot,
    /// The player's group's, whose leader is the player: both columns.
    PlayersGroup,
    /// Every group's, as both builds do.
    EveryGroup,
}

impl LeaderSelector {
    /// Whether an actor's entry at the selector is expanded, `ours` saying
    /// whether it is of the player's group.
    #[must_use]
    pub const fn expands(self, ours: bool) -> bool {
        match self {
            Self::WorldSlot => false,
            Self::PlayersGroup => ours,
            Self::EveryGroup => true,
        }
    }
}
