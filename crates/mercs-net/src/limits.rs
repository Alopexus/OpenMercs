//! **What a stranger's client may send a server** (the multiplayer gaps'
//! group 9, ADR 0143): how many connections at once, from one address and
//! in all, how often one address may connect, how large a reliable frame
//! may be, and how many datagrams and frames a second one connection may
//! send; with what the server does on a breach.
//!
//! The transport ([`crate::transport::Server`]) holds a [`Gate`] for the
//! connections and a [`Bucket`] per connection for its rates:
//!
//! - **Too many connections** (in all, or from one address at once): the
//!   new one is refused at QUIC's door (`CONNECTION_REFUSED`), before its
//!   handshake costs the server anything more.
//! - **Too many joins from one address** within a minute (a hello flood):
//!   refused, and that address **held off** for [`Limits::hold_off`].
//! - **A datagram over the rate**: dropped (input rides again in the next
//!   packet); past [`Limits::datagram_flood`] dropped, the connection is
//!   closed and its address held off.
//! - **A reliable frame over the rate or over [`Limits::max_frame_in`]**:
//!   the connection is closed (no client of ours sends either) and its
//!   address held off.
//!
//! The defaults let a whole fleet of bots join from one machine (sixteen
//! pilots, a rejoin, watchers) and bound what anyone else can make the
//! server hold.

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The limits a server keeps. [`Limits::default`] is a public server's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    /// Connections at once, in all (those still in QUIC's handshake count).
    pub max_connections: usize,
    /// Connections at once from one address.
    pub max_per_address: usize,
    /// Connections begun from one address within a minute; one more and
    /// the address is held off.
    pub joins_per_minute: usize,
    /// How long an address that broke a limit is refused.
    pub hold_off: Duration,
    /// The largest reliable frame a client may send, in bytes.
    pub max_frame_in: usize,
    /// Datagrams a second one connection may send (a burst of a second's
    /// worth); the rest are dropped.
    pub datagrams_per_second: f64,
    /// Datagrams dropped on one connection past which it is closed.
    pub datagram_flood: u64,
    /// Reliable frames a second one connection may send (a burst of two
    /// seconds' worth); one more closes it.
    pub frames_per_second: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            // Sixteen places (pilots and watchers) and as many again in
            // their handshakes or refused, with room.
            max_connections: 48,
            // A LAN party's bots from one machine: sixteen pilots and
            // watchers.
            max_per_address: 24,
            joins_per_minute: 60,
            hold_off: Duration::from_secs(60),
            // The largest a client sends is a ready naming every package
            // (64 of them, a name and a hash each): about 11 KB.
            max_frame_in: 32 * 1024,
            // A client sends one input packet a frame: 2,000 frames a
            // second is past any display.
            datagrams_per_second: 2_000.0,
            datagram_flood: 20_000,
            // A hello, a ready, an order a key press.
            frames_per_second: 60.0,
        }
    }
}

/// Why a connection was refused or closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Breach {
    /// [`Limits::max_connections`] reached.
    Full,
    /// [`Limits::max_per_address`] reached by its address.
    Address,
    /// [`Limits::joins_per_minute`] passed: the address is held off.
    Joins,
    /// The address is held off.
    Held,
    /// A datagram flood past [`Limits::datagram_flood`].
    Datagrams,
    /// A reliable frame over [`Limits::frames_per_second`].
    Frames,
    /// A reliable frame over [`Limits::max_frame_in`].
    FrameSize,
}

impl Breach {
    /// What the server tells the client as it closes (QUIC's close reason).
    #[must_use]
    pub fn reason(self) -> &'static str {
        match self {
            Self::Full => "the server has too many connections",
            Self::Address => "too many connections from your address",
            Self::Joins | Self::Held => "too many connections from your address; wait a minute",
            Self::Datagrams => "too many packets",
            Self::Frames => "too many messages",
            Self::FrameSize => "a message too large",
        }
    }
}

#[derive(Debug, Default)]
struct AddressState {
    live: usize,
    joins: VecDeque<Instant>,
    held_until: Option<Instant>,
}

/// **The server's door**: who may connect now.
#[derive(Debug)]
pub struct Gate {
    limits: Limits,
    live: usize,
    addresses: HashMap<IpAddr, AddressState>,
}

impl Gate {
    #[must_use]
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            live: 0,
            addresses: HashMap::new(),
        }
    }

    #[must_use]
    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// Connections open now.
    #[must_use]
    pub fn live(&self) -> usize {
        self.live
    }

    /// **May `ip` connect at `now`?** On `Ok` the connection is counted
    /// until [`Self::release`].
    pub fn admit(&mut self, ip: IpAddr, now: Instant) -> Result<(), Breach> {
        let minute = Duration::from_secs(60);
        // Forget the addresses that have nothing open, nothing recent and
        // no hold: the map stays the size of the last minute's callers.
        if self.addresses.len() > 256 {
            self.addresses.retain(|_, a| {
                a.live > 0
                    || a.held_until.is_some_and(|t| t > now)
                    || a.joins
                        .back()
                        .is_some_and(|&t| now.duration_since(t) < minute)
            });
        }
        let limits = self.limits;
        let full = self.live >= limits.max_connections;
        let a = self.addresses.entry(ip).or_default();
        if a.held_until.is_some_and(|t| t > now) {
            return Err(Breach::Held);
        }
        a.held_until = None;
        while a
            .joins
            .front()
            .is_some_and(|&t| now.duration_since(t) >= minute)
        {
            a.joins.pop_front();
        }
        a.joins.push_back(now);
        if a.joins.len() > limits.joins_per_minute {
            a.held_until = Some(now + limits.hold_off);
            a.joins.clear();
            return Err(Breach::Joins);
        }
        if full {
            return Err(Breach::Full);
        }
        if a.live >= limits.max_per_address {
            return Err(Breach::Address);
        }
        a.live += 1;
        self.live += 1;
        Ok(())
    }

    /// A connection [`Self::admit`] counted has ended.
    pub fn release(&mut self, ip: IpAddr) {
        if let Some(a) = self.addresses.get_mut(&ip) {
            a.live = a.live.saturating_sub(1);
        }
        self.live = self.live.saturating_sub(1);
    }

    /// Refuse `ip` for [`Limits::hold_off`] from `now`.
    pub fn hold_off(&mut self, ip: IpAddr, now: Instant) {
        self.addresses.entry(ip).or_default().held_until = Some(now + self.limits.hold_off);
    }

    /// Whether `ip` is held off at `now`.
    #[must_use]
    pub fn held(&self, ip: IpAddr, now: Instant) -> bool {
        self.addresses
            .get(&ip)
            .and_then(|a| a.held_until)
            .is_some_and(|t| t > now)
    }
}

/// **A rate**: `rate` a second, at most `burst` at once.
#[derive(Debug, Clone, Copy)]
pub struct Bucket {
    rate: f64,
    burst: f64,
    tokens: f64,
    last: Instant,
}

impl Bucket {
    #[must_use]
    pub fn new(rate: f64, burst: f64, now: Instant) -> Self {
        Self {
            rate,
            burst,
            tokens: burst,
            last: now,
        }
    }

    /// Take one at `now`, if the rate allows it.
    pub fn take(&mut self, now: Instant) -> bool {
        let dt = now.saturating_duration_since(self.last).as_secs_f64();
        self.last = now;
        self.tokens = (self.tokens + dt * self.rate).min(self.burst);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

/// **What the limits did**, counted since the server started.
#[derive(Debug, Default)]
pub struct LimitCounters {
    pub refused: AtomicU64,
    pub held_off: AtomicU64,
    pub datagrams_dropped: AtomicU64,
    pub closed: AtomicU64,
}

/// [`LimitCounters`] read at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LimitStats {
    /// Connections refused at the door (full, too many from an address,
    /// held off).
    pub refused: u64,
    /// Addresses held off (a join flood, a closed flooder).
    pub held_off: u64,
    /// Datagrams dropped over a connection's rate.
    pub datagrams_dropped: u64,
    /// Connections closed for a flood or an oversized frame.
    pub closed: u64,
}

impl LimitCounters {
    #[must_use]
    pub fn snapshot(&self) -> LimitStats {
        LimitStats {
            refused: self.refused.load(Ordering::Relaxed),
            held_off: self.held_off.load(Ordering::Relaxed),
            datagrams_dropped: self.datagrams_dropped.load(Ordering::Relaxed),
            closed: self.closed.load(Ordering::Relaxed),
        }
    }

    pub fn count(counter: &AtomicU64) {
        counter.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn ip(n: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(10, 0, 0, n))
    }

    #[test]
    fn the_door_counts_connections_in_all_and_from_each_address() {
        let mut gate = Gate::new(Limits {
            max_connections: 3,
            max_per_address: 2,
            ..Limits::default()
        });
        let now = Instant::now();
        assert_eq!(gate.admit(ip(1), now), Ok(()));
        assert_eq!(gate.admit(ip(1), now), Ok(()));
        assert_eq!(gate.admit(ip(1), now), Err(Breach::Address));
        assert_eq!(gate.admit(ip(2), now), Ok(()));
        assert_eq!(gate.admit(ip(3), now), Err(Breach::Full));
        gate.release(ip(1));
        assert_eq!(gate.live(), 2);
        assert_eq!(gate.admit(ip(3), now), Ok(()));
    }

    #[test]
    fn a_join_flood_holds_its_address_off_and_no_other() {
        let mut gate = Gate::new(Limits {
            joins_per_minute: 5,
            hold_off: Duration::from_secs(30),
            ..Limits::default()
        });
        let t0 = Instant::now();
        for _ in 0..5 {
            assert_eq!(gate.admit(ip(1), t0), Ok(()));
            gate.release(ip(1));
        }
        assert_eq!(gate.admit(ip(1), t0), Err(Breach::Joins));
        assert_eq!(gate.admit(ip(1), t0), Err(Breach::Held));
        assert_eq!(gate.admit(ip(2), t0), Ok(()));
        let later = t0 + Duration::from_secs(31);
        assert!(!gate.held(ip(1), later));
        assert_eq!(gate.admit(ip(1), later), Ok(()));
    }

    #[test]
    fn joins_a_minute_apart_are_never_a_flood() {
        let mut gate = Gate::new(Limits {
            joins_per_minute: 2,
            ..Limits::default()
        });
        let t0 = Instant::now();
        for i in 0..10 {
            let t = t0 + Duration::from_secs(31 * i);
            assert_eq!(gate.admit(ip(1), t), Ok(()), "join {i}");
            gate.release(ip(1));
        }
    }

    #[test]
    fn a_bucket_allows_its_burst_then_its_rate() {
        let t0 = Instant::now();
        let mut b = Bucket::new(10.0, 5.0, t0);
        assert_eq!((0..8).filter(|_| b.take(t0)).count(), 5);
        // A second later: ten more, capped at the burst of five.
        let t1 = t0 + Duration::from_secs(1);
        assert_eq!((0..8).filter(|_| b.take(t1)).count(), 5);
        // A tenth of a second: one.
        let t2 = t1 + Duration::from_millis(100);
        assert_eq!((0..8).filter(|_| b.take(t2)).count(), 1);
    }
}
