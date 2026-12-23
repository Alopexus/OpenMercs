//! **A Mech woken by an attack starts quickly** (`RULE` 159, ADR 0334; the
//! report: a player with several ER PPCs destroys sleeping Mechs before they
//! power up).
//!
//! **What both builds do.** A parked Mech's reactor is down. Leaving the
//! state restarts it from cold (16-bit `0x1000A5EE`, 8-bit `0x10007010`),
//! by the same two arms as every start-up (`0x1003B448`, `0x1003B558`):
//! `0x43E` ticks and a draw of up to `0x16A` more, six to eight seconds,
//! for all of which it stands where it is shot.
//!
//! **The rule** ([`QuickStart::Quick`], Enhanced's column): a parked Mech
//! that leaves its state because it was attacked walks and fires
//! [`QUICK_TICKS`] later, three seconds. Every other start-up keeps its six
//! to eight: a mission's opening, a hold that ends, a hostile it sees, a
//! reactor the heat shut down.
//!
//! [`QuickStart::Cold`] is both builds': Classic's column and every
//! recording made before version 159. `MERCS_QUICK_START=cold|quick`.

/// **How long a Mech woken by an attack takes to start up.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuickStart {
    /// Six to eight seconds, as any start-up: Classic's column, and every
    /// recording made before `RULE` version 159.
    #[default]
    Cold,
    /// [`QUICK_TICKS`]: Enhanced's column.
    Quick,
}

/// The quick start-up, ticks: three seconds.
pub const QUICK_TICKS: i32 = 3 * 181;
