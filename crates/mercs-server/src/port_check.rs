//! Check delivery to the game's own UDP socket from a separate ephemeral
//! socket. Run only on the listing thread between STUN queries, so nothing
//! races the transaction reader. No QUIC connections or pilot slots are used.

use super::{Reach, Verdict};
use mercs_net::stun::{self, Datagrams};
use mercs_net::transport::SidePort;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

fn local_target(mut address: SocketAddr) -> SocketAddr {
    if address.ip().is_unspecified() {
        address.set_ip(if address.is_ipv4() {
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        } else {
            IpAddr::V6(Ipv6Addr::LOCALHOST)
        });
    }
    address
}

// Only use an assigned mapping corroborated by the game port's STUN
// observation. Never send a test to an address supplied by a listing.
fn mapped_target(reach: &Reach) -> Option<SocketAddr> {
    if !matches!(reach.verdict, Verdict::Mapped(_)) {
        return None;
    }
    let mapped = SocketAddr::V4(reach.mapping.as_ref()?.external()?);
    (mapped.ip() == reach.public?.ip() && mapped.port() != 0).then_some(mapped)
}

fn arrives(side: &SidePort, target: SocketAddr, budget: Duration) -> std::io::Result<bool> {
    let mut bind = side.local_addr();
    bind.set_port(0);
    if target.ip().is_loopback() {
        bind.set_ip(target.ip());
    }
    let socket = UdpSocket::bind(bind)?;
    // Only the game socket's STUN inbox sees this tagged datagram.
    // Compare the entire packet including its fresh 96-bit transaction.
    let packet = stun::binding_response(&stun::transaction_id(), target);
    socket.send_to(&packet, target)?;
    let until = Instant::now() + budget;
    let mut buf = [0; 2048];
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        let Some((n, _)) = side.recv_from(&mut buf, left)? else {
            break;
        };
        if buf[..n] == packet {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn local(side: &SidePort) -> bool {
    arrives(
        side,
        local_target(side.local_addr()),
        Duration::from_millis(200),
    )
    .unwrap_or(false)
}

pub(super) fn router(side: &SidePort, reach: &Reach) -> Option<(SocketAddr, bool)> {
    let target = mapped_target(reach)?;
    let arrived = arrives(side, target, Duration::from_millis(500)).unwrap_or(false);
    Some((target, arrived))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_net::identity::ServerCert;
    use mercs_net::transport::{Server, TransportOptions};

    #[test]
    fn game_port_receives_only_its_own_probe_without_a_connection() {
        let server = Server::bind(
            "127.0.0.1:0".parse().unwrap(),
            &ServerCert::generate().unwrap(),
            TransportOptions::default(),
        )
        .unwrap();
        let side = server.side();
        assert!(local(&side));
        let other = UdpSocket::bind("127.0.0.1:0").unwrap();
        other
            .send_to(
                &stun::binding_response(&stun::transaction_id(), side.local_addr()),
                side.local_addr(),
            )
            .unwrap();
        assert!(
            !arrives(
                &side,
                other.local_addr().unwrap(),
                Duration::from_millis(80)
            )
            .unwrap()
        );
        assert!(server.wait(Duration::from_millis(20)).is_none());
        assert!(mapped_target(&Reach::checking()).is_none());
    }

    #[test]
    fn wildcard_and_explicit_binds_keep_their_port_and_family() {
        for (bind, expected) in [
            ("0.0.0.0:1234", "127.0.0.1:1234"),
            ("[::]:1234", "[::1]:1234"),
            ("127.0.0.5:1234", "127.0.0.5:1234"),
        ] {
            assert_eq!(
                local_target(bind.parse().unwrap()),
                expected.parse::<SocketAddr>().unwrap()
            );
        }
    }
}
