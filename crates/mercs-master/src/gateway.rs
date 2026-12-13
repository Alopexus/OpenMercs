//! **The default gateway's IPv4 address** (ADR 0162): the router NAT-PMP
//! and PCP ask for a port mapping ([`crate::portmap`]).
//!
//! - **Windows**: IP Helper's `GetBestRoute` toward a public address, its
//!   next hop (the route the system would send by; nothing is sent).
//! - **Linux**: `/proc/net/route`'s default route
//!   ([`parse_proc_net_route`]), the lowest metric when there are several.
//! - Elsewhere (macOS): not read here; `--portmap <gateway>` names it.
//!
//! Reading the table sends nothing.

use std::io;
use std::net::Ipv4Addr;

/// **The default gateway** of the route toward the internet: an error
/// when there is none (no network, an on-link default route) or the
/// system's table is not read here.
pub fn default_gateway() -> io::Result<Ipv4Addr> {
    imp::default_gateway()
}

/// **The default route's gateway in `/proc/net/route`'s text**: the
/// destination and mask `00000000`, the flags up (`0x1`) and gateway
/// (`0x2`), the lowest metric. Each address there is the kernel's
/// network-order word printed as a native `u32`.
#[must_use]
pub fn parse_proc_net_route(text: &str) -> Option<Ipv4Addr> {
    const RTF_UP: u32 = 0x1;
    const RTF_GATEWAY: u32 = 0x2;
    let hex = |s: &str| u32::from_str_radix(s, 16).ok();
    let mut best: Option<(u32, Ipv4Addr)> = None;
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 8 {
            continue;
        }
        let (Some(dest), Some(gw), Some(flags), Some(mask)) =
            (hex(f[1]), hex(f[2]), hex(f[3]), hex(f[7]))
        else {
            continue;
        };
        let metric = f[6].parse::<u32>().unwrap_or(u32::MAX);
        if dest != 0 || mask != 0 || flags & (RTF_UP | RTF_GATEWAY) != RTF_UP | RTF_GATEWAY {
            continue;
        }
        let gateway = Ipv4Addr::from(gw.to_ne_bytes());
        if gateway.is_unspecified() {
            continue;
        }
        if best.is_none_or(|(m, _)| metric < m) {
            best = Some((metric, gateway));
        }
    }
    best.map(|(_, g)| g)
}

#[cfg(windows)]
mod imp {
    use std::io;
    use std::net::Ipv4Addr;

    use windows_sys::Win32::NetworkManagement::IpHelper::{GetBestRoute, MIB_IPFORWARDROW};

    pub fn default_gateway() -> io::Result<Ipv4Addr> {
        // Any address beyond the LAN picks the default route; 1.1.1.1 in
        // network order. The lookup reads the local table alone.
        let toward = u32::from_ne_bytes([1, 1, 1, 1]);
        let mut row = MIB_IPFORWARDROW::default();
        // SAFETY: `row` is a valid, writable MIB_IPFORWARDROW for the
        // call's duration; the addresses are plain values.
        let code = unsafe { GetBestRoute(toward, 0, &raw mut row) };
        if code != 0 {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        let hop = Ipv4Addr::from(row.dwForwardNextHop.to_ne_bytes());
        if hop.is_unspecified() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "the route toward the internet has no gateway (on-link)",
            ));
        }
        Ok(hop)
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::io;
    use std::net::Ipv4Addr;

    pub fn default_gateway() -> io::Result<Ipv4Addr> {
        let text = std::fs::read_to_string("/proc/net/route")?;
        super::parse_proc_net_route(&text).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "no default route with a gateway in /proc/net/route",
            )
        })
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    use std::io;
    use std::net::Ipv4Addr;

    pub fn default_gateway() -> io::Result<Ipv4Addr> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this system's routing table is not read here (name the router with --portmap <address>)",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Linux machine's table: a LAN route, two default routes (Wi-Fi at
    /// metric 600, wired at 100), a down one.
    const ROUTES: &str =
        "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT
wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0
eth0\t00000000\t0132A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0
eth0\t0032A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0
eth1\t00000000\t0102A8C0\t0002\t0\t0\t1\t00000000\t0\t0\t0
";

    #[test]
    fn the_lowest_metric_default_route_with_a_gateway() {
        let expected = if cfg!(target_endian = "little") {
            Ipv4Addr::new(192, 168, 50, 1)
        } else {
            Ipv4Addr::new(1, 50, 168, 192)
        };
        assert_eq!(parse_proc_net_route(ROUTES), Some(expected));
        let lan_only = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\n\
                        eth0\t0032A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\n";
        assert_eq!(parse_proc_net_route(lan_only), None);
        assert_eq!(parse_proc_net_route(""), None);
        assert_eq!(parse_proc_net_route("junk\nmore junk here\n"), None);
    }

    /// **This machine's gateway** (read only: the routing table is asked,
    /// nothing is sent). On a machine with a default route it is a private
    /// IPv4 address; without one, an error that says why.
    #[test]
    fn this_machines_gateway_reads() {
        match default_gateway() {
            Ok(g) => {
                println!("default gateway: {g}");
                assert!(!g.is_unspecified() && !g.is_loopback() && !g.is_multicast());
            }
            Err(e) => println!("no default gateway here: {e}"),
        }
    }
}
