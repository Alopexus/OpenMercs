//! **A head kill throws the head** (wave 5, V9; found by the stage 5
//! research on the owner's helicopter note of 2026-10-18).
//!
//! The section-destruction handler's head arm (16-bit `0x100369B5`, the
//! location dispatch's default; 8-bit the same default, `0x10027B04`
//! `ja 0x10027CA6`) draws `0..99`, and on a draw of 20 or more restores the
//! head to one point. Below 20, for the local player or outside a network
//! game, it enters full-unit destruction (16-bit `call 0x10035EF6` at
//! `0x100369E9`; 8-bit `call 0x10027650` at `0x10027CCE`) and then **does
//! not return**:
//!
//! - 16-bit, `0x100369F1 jmp 0x10036A10`, into the tail the centre torso
//!   falls into: with the handler's fourth argument zero it throws the
//!   section's own tagged nodes, `0x1005B528(model, section)` at
//!   `0x10036A23`; with it set it detaches them unthrown through
//!   `0x1005B4BE` (`0x10036A3A`). The tail's own death at `0x10036A42` finds
//!   the lifecycle already 4 and passes.
//! - 8-bit, straight on: `0x10044040(model, section)` at `0x10027CE5` with
//!   the argument zero, `0x10043FF0` at `0x10027CF2` with it set, and the
//!   same lifecycle test at `0x10027CFE`.
//!
//! So both builds throw a Mech's head and cockpit parts on a head kill.
//! This project read the jump as a return and threw nothing
//! ([`HeadThrow::Kept`], every recording made before `RULE` version 30,
//! placeholder). [`HeadThrow::Thrown`] is the original's, in both presets.
//! The full-unit destruction itself (`0x10035EF6`, read to its `ret` at
//! `0x1003653C`) throws nothing and moves nothing: it writes the lifecycle,
//! the contact flags, the tallies and the kill line.

/// What the head arm does with the head's tagged parts on a head kill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeadThrow {
    /// This project before `RULE` version 30: the Mech dies and its head
    /// stays on it.
    Kept,
    /// **The original's, both builds**: the head's tagged nodes are thrown
    /// as an arm's are, or detached unthrown for a section lost at launch.
    #[default]
    Thrown,
}
