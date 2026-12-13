//! **What the AI's avoidance probes at a piece drawn open** (Classic's
//! column, `RULE` version 132, ADR 0258).
//!
//! `RULE` 123 (and 131) draw a piece with an opening in the air as its
//! triangles, each of an open shell from either side, for a shot, a Mech's
//! sweep and an AI's probe alike. Under [`OpenProbe::Boxed`] the avoidance
//! probe meets such a piece as its old world box instead, as both builds'
//! AI did; the player and a shot still meet it as drawn.

/// What the AI's avoidance probes at a piece drawn open (`RULE` version 132).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OpenProbe {
    /// The drawn piece, as a shot meets it. Enhanced's column, every
    /// recording made before `RULE` version 132, and the runtime's default
    /// (harnesses, the soak).
    #[default]
    Drawn,
    /// The piece's old box: the AI steers round it as the original's did.
    /// Classic's column.
    Boxed,
}
