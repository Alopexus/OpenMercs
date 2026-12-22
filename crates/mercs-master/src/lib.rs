//! **The game's side of the master server** (ADR 0157; the multiplayer
//! plan's phase 5; the contract `tools/master-server/PROTOCOL.md`).
//!
//! The title's server browser reads the list with it, and the dedicated
//! server lists itself with it (`mercs_server::listing`).
//!
//! - [`http`]: a small blocking HTTP/1.1 client over `std::net`, with TLS
//!   through `rustls` (the ring provider); [`roots`]: the operating
//!   system's trust roots for it.
//! - [`protocol`]: the master's bodies and error codes; [`sign`]: the
//!   signature of a server's calls; [`master`]: the calls themselves
//!   ([`Master::list`], [`Master::register`], [`Master::heartbeat`],
//!   [`Master::remove`]).
//! - [`listing_version`]: **the contract between a server and a browser**,
//!   the one string both put in the listing's `version`; [`master_url`]:
//!   where the master is, for both.
//! - [`stand_in`]: a loopback master for tests.
//! - [`ws`]: a small WebSocket client over [`http`]'s connection;
//!   [`rendezvous`]: the master's hole-punching rendezvous, a listed
//!   server's socket and a joining client's introduction; [`reach`]: a
//!   client's way in to a listed server, directly and then through its
//!   host's router (ADR 0160).
//! - [`report`]: the bug-report relay's post (go-live plan, section 16;
//!   nothing is sent unless the owner has configured a relay's address).
//! - [`portmap`]: a hosting server's port mapping on its home router
//!   (PCP, NAT-PMP, UPnP-IGD; ADR 0162); [`gateway`]: the default
//!   gateway's address from the routing table.
//!
//! Blocking and thread-free: a caller runs it on a thread of its own (the
//! server's listing thread, the browser's refresh), never on a frame's or
//! a match's. No async runtime.

pub mod gateway;
pub mod http;
pub mod master;
pub mod portmap;
pub mod protocol;
pub mod reach;
pub mod rendezvous;
pub mod report;
pub mod roots;
pub mod sign;
pub mod stand_in;
pub mod ws;

pub use master::{Listing, Master, MasterError};
pub use protocol::{
    Heartbeat, ListQuery, ListedServer, Region, Registration, ServerList, ServerState,
};

/// The master the game uses unless told otherwise (the owner's domain,
/// 2026-11-01; not deployed yet).
pub const DEFAULT_MASTER_URL: &str = "https://master.openmercs.com";

/// The lever that names another master (a local `wrangler dev`, a test).
pub const MASTER_URL_LEVER: &str = "MERCS_MASTER_URL";

/// **Where the master is**: [`MASTER_URL_LEVER`] when it is set and not
/// empty, else [`DEFAULT_MASTER_URL`]. The server and the browser both ask
/// here, so one lever moves both.
#[must_use]
pub fn master_url() -> String {
    master_url_from(std::env::var(MASTER_URL_LEVER).ok().as_deref())
}

/// [`master_url`] with the lever's value given.
#[must_use]
pub fn master_url_from(lever: Option<&str>) -> String {
    match lever.map(str::trim) {
        Some(url) if !url.is_empty() => url.to_owned(),
        _ => DEFAULT_MASTER_URL.to_owned(),
    }
}

/// **The listing's `version`: what decides whether this build's client
/// can join a listed server** (ADR 0157). The handshake refuses a client
/// on the wire's protocol and on the build (ADR 0114's strict match, ADR
/// 0143 §4: `mercs_net::BUILD`, the version and the commit), so the
/// listing carries both: `<version>-p<protocol>-<commit>[-dirty]`, as in
/// `0.1.0-p22-80ea3683ab`. A server registers with it and a browser
/// filters or marks by it, each calling this one function, so the two
/// cannot disagree on its form.
///
/// The master accepts `^[A-Za-z0-9][A-Za-z0-9._+-]{0,31}$`. A character it
/// would refuse (a build id given by `MERCS_BUILD_ID` may hold any) becomes
/// `_`, and a version longer than 32 characters ends instead in `h` and
/// the first 12 hex digits of the build's SHA-256, so two builds still
/// differ.
///
/// The archive (`MW2.PRJ`'s hash) is checked at the handshake too, but it
/// is not the build's to know; every OpenMercs player holds the same
/// Titanium archive, and a client with another is refused by the server
/// with a reason, as on the LAN.
#[must_use]
pub fn listing_version() -> String {
    version_of(mercs_net::BUILD, mercs_net::msg::PROTOCOL_VERSION)
}

/// [`listing_version`] of any build string (`openmercs <version> <id>`)
/// and protocol.
#[must_use]
pub fn version_of(build: &str, protocol: u16) -> String {
    let rest = build.strip_prefix("openmercs ").unwrap_or(build);
    let (version, id) = rest.split_once(' ').unwrap_or((rest, ""));
    let clean = |s: &str| -> String {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-') {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    };
    let mut text = format!("{}-p{protocol}", clean(version));
    if !id.is_empty() {
        text.push('-');
        text.push_str(&clean(id));
    }
    if !text.starts_with(|c: char| c.is_ascii_alphanumeric()) {
        text.insert(0, 'v');
    }
    if text.len() > protocol::VERSION_MAX {
        let hash =
            sign::hex(ring::digest::digest(&ring::digest::SHA256, build.as_bytes()).as_ref());
        let head: String = clean(version).chars().take(12).collect();
        text = format!("{head}-p{protocol}-h{}", &hash[..12]);
        if !text.starts_with(|c: char| c.is_ascii_alphanumeric()) {
            text.insert(0, 'v');
        }
        text.truncate(protocol::VERSION_MAX);
    }
    text
}

/// Whether `version` is one the master accepts.
#[must_use]
pub fn version_acceptable(version: &str) -> bool {
    let mut chars = version.chars();
    version.len() <= protocol::VERSION_MAX
        && chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_builds_version_carries_the_protocol_and_the_build() {
        let v = listing_version();
        assert!(version_acceptable(&v), "{v}");
        let mut words = mercs_net::BUILD.split(' ');
        let (version, id) = (words.nth(1).unwrap(), words.next().unwrap());
        assert_eq!(
            v,
            format!("{version}-p{}-{id}", mercs_net::msg::PROTOCOL_VERSION),
            "{}",
            mercs_net::BUILD
        );
        // Protocol 28 added the negotiated gameplay digest and team
        // capability. The listing names the protocol this build speaks,
        // 32 today, so servers of another protocol are told apart.
        assert!(v.contains("-p32-"), "{v}");
    }

    #[test]
    fn versions_of_other_builds() {
        assert_eq!(
            version_of("openmercs 0.1.0 80ea3683ab", 22),
            "0.1.0-p22-80ea3683ab"
        );
        assert_eq!(
            version_of("openmercs 0.1.0 80ea3683ab-dirty", 22),
            "0.1.0-p22-80ea3683ab-dirty"
        );
        assert_eq!(version_of("openmercs 0.1.0 nogit", 23), "0.1.0-p23-nogit");
        // Another protocol, another version.
        assert_ne!(
            version_of("openmercs 0.1.0 80ea3683ab", 22),
            version_of("openmercs 0.1.0 80ea3683ab", 23)
        );
        // A build id with characters the master refuses, and one too long.
        assert_eq!(
            version_of("openmercs 0.1.0 my build/1", 22),
            "0.1.0-p22-my_build_1"
        );
        let long = version_of("openmercs 0.1.0 the-owners-own-very-long-build-name", 22);
        let other = version_of("openmercs 0.1.0 the-owners-own-very-long-build-name2", 22);
        assert!(
            long.starts_with("0.1.0-p22-h") && long.len() == 23,
            "{long}"
        );
        assert_ne!(long, other);
        for v in [long, other, version_of("openmercs ", 1), version_of("", 1)] {
            assert!(version_acceptable(&v), "{v:?}");
        }
        assert!(!version_acceptable("-x"));
        assert!(!version_acceptable(&"a".repeat(33)));
    }

    #[test]
    fn the_lever_names_the_master() {
        assert_eq!(master_url_from(None), "https://master.openmercs.com");
        assert_eq!(master_url_from(Some("  ")), DEFAULT_MASTER_URL);
        assert_eq!(
            master_url_from(Some("http://127.0.0.1:8787")),
            "http://127.0.0.1:8787"
        );
    }
}
