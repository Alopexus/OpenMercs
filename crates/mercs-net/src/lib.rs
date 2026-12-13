//! The network layer of a net game (`docs/PLAN_MULTIPLAYER.md`, phase 3;
//! ADR 0112).
//!
//! - [`bits`]: the bit packer every message is written with.
//! - [`book`]: direct connect by address, and the client's recent and
//!   favourite servers with their pinned fingerprints.
//! - [`clock`]: the client's estimate of the server's tick, the lead its
//!   inputs run at, and the server's rule for a late input.
//! - [`quant`]: quantisation per field (positions to a centimetre in 24
//!   bits, angles in 12 to 16, phase in 8, velocity in 16).
//! - [`delta`]: the snapshot's per-actor, per-field delta encoder against
//!   the last snapshot the client acknowledged.
//! - [`msg`]: the messages, their fields and channels; input is carried
//!   losslessly so the server steps with what the client predicted with.
//! - [`motion`]: a pilot's own Mech's movement state, exact, which the
//!   client's prediction reconciles with.
//! - [`audience`]: each message's recipients and the per-client snapshot
//!   built from what that player is entitled to know.
//! - [`discovery`]: LAN discovery, a query broadcast on UDP 47199 and
//!   every server's reply.
//! - [`identity`]: the player's keypair and the server's certificate.
//! - [`interp`]: other actors drawn about 100 ms in the past, between
//!   snapshots, extrapolated briefly over a gap.
//! - [`conditioner`]: the link conditioner (latency, jitter, loss,
//!   reordering, duplication) from a command-line string.
//! - [`transport`]: QUIC through `quinn` on a thread of its own, with the
//!   conditioner on every socket; a server's game port shared with STUN
//!   and hole punching through `transport::SidePort` (ADR 0160).
//! - [`stun`]: STUN binding queries (RFC 8489), hand-rolled, and a
//!   loopback stand-in; [`nat_relay`]: a userspace NAT for tests.
//!
//! **No simulation or client crate is a dependency**, and none may become
//! one: the wire types mirror what they carry, and a later layer maps the
//! simulation's types onto them. The async runtime the transport needs runs
//! on the transport's own thread; nothing here is async to its callers.

pub mod audience;
pub mod bits;
pub mod book;
pub mod clock;
pub mod conditioner;
pub mod content;
pub mod coop;
pub mod damage;
pub mod delta;
pub mod discovery;
pub mod identity;
pub mod interp;
pub mod limits;
pub mod motion;
pub mod msg;
pub mod nat_relay;
pub mod quant;
pub mod stun;
pub mod transport;

/// **The build both ends of a net game must run** (the handshake's strict
/// match, ADR 0114): the version and the commit the build began from
/// (`build.rs`), so a friend on another commit with the same protocol is
/// refused rather than predicting against a server that steps otherwise.
/// A ten-digit commit with `-dirty` fills [`discovery::MAX_BUILD`] exactly.
pub const BUILD: &str = concat!(
    "openmercs ",
    env!("CARGO_PKG_VERSION"),
    " ",
    env!("MERCS_BUILD_ID")
);

#[cfg(test)]
mod build_tests {
    #[test]
    fn the_build_names_a_commit() {
        let id = super::BUILD
            .strip_prefix(concat!("openmercs ", env!("CARGO_PKG_VERSION"), " "))
            .expect("the version first");
        let commit = id.strip_suffix("-dirty").unwrap_or(id);
        assert!(
            commit == "nogit"
                || (commit.len() >= 7 && commit.bytes().all(|b| b.is_ascii_hexdigit())),
            "{id:?} is not a commit"
        );
        assert!(super::BUILD.len() <= super::discovery::MAX_BUILD);
    }
}

#[cfg(test)]
pub(crate) mod test_rng {
    /// A small deterministic generator, so the tests need no crate.
    pub struct Lcg(pub u64);

    impl Lcg {
        pub fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let x = self.0;
            (x ^ (x >> 33)).wrapping_mul(0xff51afd7ed558ccd) ^ (x >> 29)
        }

        /// Uniform in `[0, 1)`.
        pub fn unit(&mut self) -> f64 {
            (self.next() >> 11) as f64 / (1u64 << 53) as f64
        }

        /// Uniform in `[lo, hi)`.
        pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
            lo + (hi - lo) * self.unit()
        }
    }
}
