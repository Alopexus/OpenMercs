//! **The co-operative campaign's host** (ADR 0222): the commander hosts his
//! career in his client's process; up to three players fly his lance.
//!
//! - [`lobby`]: the lobby between missions, driven on the commander's own
//!   thread over his [`mercs_shell::Shell`] (admit, assign, refits, the
//!   launch, the settlement), and each mission's match host.
//! - [`mission_return`]: a finished co-op session made into the career's
//!   `MissionReturn`, as single player's flight makes one.
//! - [`page`]: the commander's co-op page as a view-model, for the
//!   client's CO-OP tab.
//! - [`edits`]: a player's Mechlab edits on the wire and back.
//! - [`player`]: a headless player for the loopback tests: joins the lobby,
//!   refits, marks ready, flies each mission as a bot.
//! - [`remote`]: a player's lobby connection, pumped without blocking (the
//!   client's lobby page and the headless player).

// **The designs and the lab's edits on the wire** live in the server's
// crate, so a versus server judges a joiner's design by the same code the
// co-op host and the Instant Action pickers use (protocol 30).
pub use mercs_server::{design as loadout, lab_edits as edits};
pub mod lobby;
pub mod mission_return;
pub mod page;
pub mod player;
pub mod remote;
