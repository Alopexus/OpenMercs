//! **A net game's client side that is not presentation** (the multiplayer
//! plan's phase 3; ADR 0112, *Prediction and reconciliation*).
//!
//! - [`predict`]: the pilot's own Mech predicted with the simulation's own
//!   step against the map's static world, and reconciled with the server's
//!   exact movement state ([`mercs_net::motion::OwnMotion`]); and the
//!   mapping between that state and the simulation's Mech, which the
//!   server uses to send it.
//! - [`relief_ahead`]: the ground relief built round the predicted Mech on
//!   a thread of its own, as the single-player client builds it, so a
//!   predicted step does not stall on it.
//! - [`told`]: what the server tells a pilot of his own Mech that his
//!   prediction cannot make (his blows, a shot's jolt, a palette dip; ADR
//!   0117), made on the server and presented on the client's copy.

pub mod predict;
pub mod relief_ahead;
pub mod told;
