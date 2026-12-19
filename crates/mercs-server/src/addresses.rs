//! **Where a server listens and where friends join it** (ADR 0291): the
//! address a server binds when `--bind` names none, and this machine's
//! addresses a host gives a friend.
//!
//! The addresses are found without listing the machine's network adapters
//! (nothing in the standard library does, and no new dependency is taken):
//! a UDP socket connected toward an address, with nothing sent, names the
//! source address the system's routes pick for it
//! (`mercs_net::discovery::route_source`). Asked toward the default route
//! and toward one address of each range a home network, a LAN party or a
//! virtual LAN uses, the answers are the addresses of the adapters those
//! routes leave by. An adapter on a range none of [`PROBES_V4`] falls in,
//! and off the default route, is not found.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

/// **The address a server binds when `--bind` names none** (ADR 0291):
/// every IPv4 address of this machine, so a player on the LAN or the
/// internet can join a server started with no setting touched. Before, the
/// loopback (`127.0.0.1`), which only this machine reaches.
pub const DEFAULT_BIND: IpAddr = IpAddr::V4(Ipv4Addr::UNSPECIFIED);

/// **Where this machine's IPv4 addresses are looked for**, in the order
/// they are listed: the default route (`192.0.2.1`, a documentation
/// address no network holds), the LAN broadcast's route (a LAN with no
/// way to the internet has no default route), the three private ranges
/// (a second adapter on another LAN), the shared range `100.64.0.0/10`
/// (carrier NAT, and virtual LANs such as Tailscale) and `25.0.0.0/8`
/// (Hamachi's).
pub const PROBES_V4: [Ipv4Addr; 8] = [
    Ipv4Addr::new(192, 0, 2, 1),
    Ipv4Addr::BROADCAST,
    Ipv4Addr::new(192, 168, 0, 1),
    Ipv4Addr::new(192, 168, 1, 1),
    Ipv4Addr::new(10, 0, 0, 1),
    Ipv4Addr::new(172, 16, 0, 1),
    Ipv4Addr::new(100, 64, 0, 1),
    Ipv4Addr::new(25, 0, 0, 1),
];

/// **Where this machine's IPv6 addresses are looked for**: the default
/// route (`2001:db8::1`, a documentation address) and the unique local
/// range (`fd00::1`).
pub const PROBES_V6: [Ipv6Addr; 2] = [
    Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1),
    Ipv6Addr::new(0xfd00, 0, 0, 0, 0, 0, 0, 1),
];

/// At most this many addresses are listed.
pub const MAX_LISTED: usize = 6;

/// **This machine's addresses a friend joins a game bound at `bound` at**,
/// with `route` naming the source address toward a probe:
///
/// - bound to one address (the loopback, or an adapter's): that address
///   alone, and `route` is never asked;
/// - bound to every address of a family (`0.0.0.0`, `::`): the address
///   `route` names toward each probe of that family ([`PROBES_V4`],
///   [`PROBES_V6`]), in their order, with the unspecified, the loopback,
///   IPv6 link-local addresses (their zone is this machine's) and repeats
///   left out, at most [`MAX_LISTED`]. `0.0.0.0` listens on IPv4 alone, so
///   it lists IPv4 alone; `::` lists IPv6.
pub fn join_addresses_with(
    bound: IpAddr,
    route: impl Fn(SocketAddr) -> Option<IpAddr>,
) -> Vec<IpAddr> {
    if !bound.is_unspecified() {
        return vec![bound];
    }
    let probes: Vec<IpAddr> = if bound.is_ipv4() {
        PROBES_V4.map(IpAddr::V4).to_vec()
    } else {
        PROBES_V6.map(IpAddr::V6).to_vec()
    };
    let mut out: Vec<IpAddr> = Vec::new();
    for probe in probes {
        let Some(ip) = route(SocketAddr::new(probe, 9)) else {
            continue;
        };
        let link_local_v6 = matches!(ip, IpAddr::V6(v6) if (v6.segments()[0] & 0xffc0) == 0xfe80);
        if ip.is_unspecified()
            || ip.is_loopback()
            || link_local_v6
            || ip.is_ipv4() != bound.is_ipv4()
            || out.contains(&ip)
        {
            continue;
        }
        out.push(ip);
        if out.len() == MAX_LISTED {
            break;
        }
    }
    out
}

/// [`join_addresses_with`] over the system's routes. For a game bound to
/// one address nothing is opened; bound to every address, each probe opens
/// a UDP socket on every address of the family and connects it (nothing is
/// sent), as LAN discovery's replies do. A test never binds a server so.
#[must_use]
pub fn join_addresses(bound: IpAddr) -> Vec<IpAddr> {
    join_addresses_with(bound, mercs_net::discovery::route_source)
}

/// [`join_addresses`] with the game's port.
#[must_use]
pub fn join_at(bound: SocketAddr) -> Vec<SocketAddr> {
    join_addresses(bound.ip())
        .into_iter()
        .map(|ip| SocketAddr::new(ip, bound.port()))
        .collect()
}

/// **Where friends join, in a line**, for a game bound at `bound` whose
/// [`join_at`] is `join_at`: `join at 192.168.7.32:47100 or 25.4.5.6:47100`;
/// on the loopback, that only this machine reaches it.
#[must_use]
pub fn join_line(bound: SocketAddr, join_at: &[SocketAddr]) -> String {
    if join_at.is_empty() {
        return if bound.ip().is_unspecified() {
            "bound to every address, but none of this machine's was found to give a friend"
                .to_owned()
        } else {
            format!("join at {bound}")
        };
    }
    let at: Vec<String> = join_at.iter().map(ToString::to_string).collect();
    if bound.ip().is_loopback() {
        format!(
            "join at {}: this machine alone (bound to the loopback)",
            at.join(" or ")
        )
    } else {
        format!("join at {}", at.join(" or "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A machine with a LAN adapter on `192.168.7.32` (the default route),
    /// a second on `10.1.2.3`, a Hamachi adapter on `25.4.5.6` and IPv6 on
    /// `2001:db8:7::32` and a link-local address; every other probe leaves
    /// by the default route. The fake route is all that is asked: no socket
    /// is opened.
    fn route(to: SocketAddr) -> Option<IpAddr> {
        let lan: IpAddr = "192.168.7.32".parse().unwrap();
        Some(match to.ip() {
            IpAddr::V4(v4) if v4.octets()[0] == 10 => "10.1.2.3".parse().unwrap(),
            IpAddr::V4(v4) if v4.octets()[0] == 25 => "25.4.5.6".parse().unwrap(),
            IpAddr::V4(_) => lan,
            IpAddr::V6(v6) if v6.segments()[0] == 0xfd00 => "fe80::1".parse().unwrap(),
            IpAddr::V6(_) => "2001:db8:7::32".parse().unwrap(),
        })
    }

    #[test]
    fn every_interface_lists_each_adapter_a_route_leaves_by() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        assert_eq!(
            join_addresses_with(ip("0.0.0.0"), route),
            [ip("192.168.7.32"), ip("10.1.2.3"), ip("25.4.5.6")],
            "IPv4 alone, the default route's first, no repeats"
        );
        assert_eq!(
            join_addresses_with(ip("::"), route),
            [ip("2001:db8:7::32")],
            "IPv6 alone, its link-local address left out"
        );
        // Each probe of the family is asked once, nothing else.
        let asked = std::cell::RefCell::new(Vec::new());
        let _ = join_addresses_with(ip("0.0.0.0"), |to| {
            asked.borrow_mut().push(to.ip());
            None
        });
        assert_eq!(
            *asked.borrow(),
            PROBES_V4.map(IpAddr::V4).to_vec(),
            "every IPv4 probe, in order"
        );
        // No route at all (no adapter up): nothing to list.
        assert!(join_addresses_with(ip("0.0.0.0"), |_| None).is_empty());
        // A route that names the loopback or nothing is left out.
        assert!(join_addresses_with(ip("0.0.0.0"), |_| Some(ip("127.0.0.1"))).is_empty());
    }

    #[test]
    fn one_address_bound_is_listed_alone_and_no_route_is_asked() {
        let never = |to: SocketAddr| -> Option<IpAddr> { panic!("asked toward {to}") };
        for bound in ["127.0.0.1", "::1", "192.168.7.32"] {
            let bound: IpAddr = bound.parse().unwrap();
            assert_eq!(join_addresses_with(bound, never), [bound]);
        }
        // The loopback's join: `join_at` opens nothing for a loopback bind.
        assert_eq!(
            join_at("127.0.0.1:47100".parse().unwrap()),
            ["127.0.0.1:47100".parse::<SocketAddr>().unwrap()]
        );
    }

    #[test]
    fn a_server_given_no_bind_listens_on_every_ipv4_address() {
        assert_eq!(DEFAULT_BIND, IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    }
}
