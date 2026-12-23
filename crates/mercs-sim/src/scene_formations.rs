//! **Whether a scene that loads no formations has the standard ones**
//! (`RULE` 156, ADR 0330; a player's report: "If you bring lancemates on
//! MAS7CAM1 you spawn on top of one of your lancemates and can't move").
//!
//! A scene's star record names each group's formation, and the scene includes
//! the resource that defines it: `formatns`, the archive's ten. `wou1scn1`,
//! `MAS7CAM1`'s, names `Star` for all its groups and includes no `formatns`,
//! in the DOS release and in both Titanium builds; it is the only scene of
//! the 108 that does not. Both builds' lookup fails without a word and leaves
//! a member on the group's marker, so every wingman stands inside the player.
//!
//! Under [`SceneFormations::Standard`] such a scene has the standard ones and
//! the lance stands in its star, 120 m behind the player. The enemies are
//! groups of one and stay on their markers. The Command Computer's formation
//! menu, which had nothing to choose from there, works as on any other map.

/// **What a scene that loads no formations has.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SceneFormations {
    /// None, as every release has it. Every recording made before `RULE`
    /// version 156, the soak and the harnesses.
    #[default]
    Authored,
    /// The archive's standard ones: both columns.
    Standard,
}
