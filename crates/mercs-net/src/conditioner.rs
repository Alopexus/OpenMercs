//! The link conditioner: added latency, jitter, loss, reordering and
//! duplication, so every test can run under a bad connection as well as a
//! good one (the plan's phase 3).
//!
//! [`LinkSpec`] is set from a command-line string such as
//! `latency=150ms,jitter=20ms,loss=2%,reorder=1%,duplicate=0.5%`.
//! [`Conditioner`] is the pure queue that applies it to one direction of
//! one socket, with the time passed in, so its tests run in virtual time;
//! `transport::ConditionedSocket` wraps a real socket with one conditioner
//! for what it sends and one for what it receives.
//!
//! **Every figure is per direction.** A socket wrapped with
//! `latency=75ms` adds 75 ms to what it sends and 75 ms to what it
//! receives, so 150 ms to a round trip; `loss=2%` loses 2 % each way.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fmt;
use std::str::FromStr;
use std::time::{Duration, Instant};

/// What a conditioned link does to each packet, per direction.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LinkSpec {
    /// Added to every packet's delivery.
    pub latency: Duration,
    /// Each packet's delay varies uniformly within `latency ± jitter`
    /// (never below zero). Jitter alone keeps packets in order: a packet
    /// is never released before the one sent ahead of it.
    pub jitter: Duration,
    /// Probability a packet is lost, `0..=1`.
    pub loss: f64,
    /// Probability a packet is held back past those sent after it, `0..=1`.
    pub reorder: f64,
    /// How long a reordered packet is held back beyond its delay.
    pub reorder_delay: Duration,
    /// Probability a packet is delivered twice, `0..=1`.
    pub duplicate: f64,
    /// Seed for the conditioner's random stream, so a run repeats.
    pub seed: u64,
}

impl LinkSpec {
    /// No effect at all: the conditioner passes everything straight through.
    pub fn is_clear(&self) -> bool {
        self.latency.is_zero()
            && self.jitter.is_zero()
            && self.loss == 0.0
            && self.reorder == 0.0
            && self.duplicate == 0.0
    }
}

/// A [`LinkSpec`] string that could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecError(pub String);

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "link conditioner: {}", self.0)
    }
}

impl std::error::Error for SpecError {}

fn parse_duration(v: &str) -> Result<Duration, SpecError> {
    let (num, scale) = if let Some(n) = v.strip_suffix("ms") {
        (n, 1e-3)
    } else if let Some(n) = v.strip_suffix("us") {
        (n, 1e-6)
    } else if let Some(n) = v.strip_suffix('s') {
        (n, 1.0)
    } else {
        (v, 1e-3) // a bare number is milliseconds
    };
    let x: f64 = num
        .trim()
        .parse()
        .map_err(|_| SpecError(format!("{v:?} is not a duration")))?;
    if !(x.is_finite() && x >= 0.0) {
        return Err(SpecError(format!("{v:?} is not a duration")));
    }
    Ok(Duration::from_secs_f64(x * scale))
}

fn parse_probability(v: &str) -> Result<f64, SpecError> {
    let (num, scale) = match v.strip_suffix('%') {
        Some(n) => (n, 0.01),
        None => (v, 1.0),
    };
    let x: f64 = num
        .trim()
        .parse()
        .map_err(|_| SpecError(format!("{v:?} is not a probability")))?;
    let p = x * scale;
    if !(0.0..=1.0).contains(&p) {
        return Err(SpecError(format!("{v:?} is outside 0 to 100 %")));
    }
    Ok(p)
}

impl FromStr for LinkSpec {
    type Err = SpecError;

    /// `key=value` pairs separated by commas: `latency`, `jitter`,
    /// `reorder-delay` (durations: `150ms`, `0.2s`, `500us`, a bare number
    /// being milliseconds), `loss`, `reorder`, `duplicate` (`2%` or
    /// `0.02`), `seed` (an integer). An empty string or `none` is a clear
    /// link. A reordered packet is held back `reorder-delay`, by default
    /// twice the jitter or 50 ms, whichever is more (long enough
    /// for the next packet at 30 or 60 a second to overtake it).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut spec = LinkSpec::default();
        let mut reorder_delay = None;
        let s = s.trim();
        if s.is_empty() || s.eq_ignore_ascii_case("none") {
            return Ok(spec);
        }
        for part in s.split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let (k, v) = part
                .split_once('=')
                .ok_or_else(|| SpecError(format!("{part:?} is not key=value")))?;
            match k.trim().to_ascii_lowercase().as_str() {
                "latency" | "delay" => spec.latency = parse_duration(v.trim())?,
                "jitter" => spec.jitter = parse_duration(v.trim())?,
                "loss" | "drop" => spec.loss = parse_probability(v.trim())?,
                "reorder" => spec.reorder = parse_probability(v.trim())?,
                "reorder-delay" | "reorder_delay" => {
                    reorder_delay = Some(parse_duration(v.trim())?)
                }
                "duplicate" | "dup" => spec.duplicate = parse_probability(v.trim())?,
                "seed" => {
                    spec.seed = v
                        .trim()
                        .parse()
                        .map_err(|_| SpecError(format!("seed {v:?} is not an integer")))?
                }
                other => return Err(SpecError(format!("unknown setting {other:?}"))),
            }
        }
        spec.reorder_delay =
            reorder_delay.unwrap_or_else(|| (spec.jitter * 2).max(Duration::from_millis(50)));
        Ok(spec)
    }
}

/// SplitMix64: small, fast and good enough to roll dice for packets.
#[derive(Debug, Clone)]
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn chance(&mut self, p: f64) -> bool {
        p > 0.0 && self.unit() < p
    }
}

struct Held<T> {
    due: Instant,
    /// Order of arrival, to break ties and keep FIFO among equal times.
    order: u64,
    packet: T,
}

impl<T> PartialEq for Held<T> {
    fn eq(&self, other: &Self) -> bool {
        (self.due, self.order) == (other.due, other.order)
    }
}
impl<T> Eq for Held<T> {}
impl<T> PartialOrd for Held<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl<T> Ord for Held<T> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.due, self.order).cmp(&(other.due, other.order))
    }
}

/// What the conditioner has done, for tests and the spike's report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConditionerStats {
    pub offered: u64,
    pub lost: u64,
    pub reordered: u64,
    pub duplicated: u64,
    pub released: u64,
}

/// One direction of a conditioned link: packets go in with the time they
/// were sent and come out when they are due.
pub struct Conditioner<T> {
    spec: LinkSpec,
    dice: Dice,
    queue: BinaryHeap<Reverse<Held<T>>>,
    /// The latest release time of an in-order packet, so jitter never
    /// reorders.
    last_in_order: Option<Instant>,
    order: u64,
    stats: ConditionerStats,
}

impl<T: Clone> Conditioner<T> {
    pub fn new(spec: LinkSpec) -> Self {
        Self {
            spec,
            dice: Dice(spec.seed ^ 0x6d65_7263_732d_6e65),
            queue: BinaryHeap::new(),
            last_in_order: None,
            order: 0,
            stats: ConditionerStats::default(),
        }
    }

    pub fn spec(&self) -> &LinkSpec {
        &self.spec
    }

    pub fn stats(&self) -> ConditionerStats {
        self.stats
    }

    /// Packets waiting.
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    fn delay(&mut self) -> Duration {
        let base = self.spec.latency.as_secs_f64();
        let j = self.spec.jitter.as_secs_f64();
        let d = if j > 0.0 {
            base + j * (2.0 * self.dice.unit() - 1.0)
        } else {
            base
        };
        Duration::from_secs_f64(d.max(0.0))
    }

    fn hold(&mut self, due: Instant, packet: T) {
        self.order += 1;
        self.queue.push(Reverse(Held {
            due,
            order: self.order,
            packet,
        }));
    }

    /// A packet sent at `now`.
    pub fn push(&mut self, now: Instant, packet: T) {
        self.stats.offered += 1;
        if self.dice.chance(self.spec.loss) {
            self.stats.lost += 1;
            return;
        }
        let duplicate = self.dice.chance(self.spec.duplicate);
        let reordered = self.dice.chance(self.spec.reorder);
        let mut due = now + self.delay();
        if reordered {
            // Held back past the packets after it, and outside the
            // in-order chain so they do not wait for it.
            self.stats.reordered += 1;
            due += self.spec.reorder_delay;
        } else {
            if let Some(last) = self.last_in_order {
                due = due.max(last);
            }
            self.last_in_order = Some(due);
        }
        if duplicate {
            self.stats.duplicated += 1;
            let copy_due = now + self.delay();
            let copy_due = copy_due.max(due);
            self.hold(copy_due, packet.clone());
        }
        self.hold(due, packet);
    }

    /// When the next packet is due, if any is held.
    pub fn next_due(&self) -> Option<Instant> {
        self.queue.peek().map(|Reverse(h)| h.due)
    }

    /// The next packet due at or before `now`.
    pub fn pop_due(&mut self, now: Instant) -> Option<T> {
        if self.next_due()? <= now {
            self.stats.released += 1;
            self.queue.pop().map(|Reverse(h)| h.packet)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_parse_from_the_command_line_form() {
        let s: LinkSpec = "latency=150ms,jitter=20ms,loss=2%,reorder=1%"
            .parse()
            .unwrap();
        assert_eq!(s.latency, Duration::from_millis(150));
        assert_eq!(s.jitter, Duration::from_millis(20));
        assert!((s.loss - 0.02).abs() < 1e-12);
        assert!((s.reorder - 0.01).abs() < 1e-12);
        assert_eq!(s.reorder_delay, Duration::from_millis(50));
        let s: LinkSpec = "latency=0.075s, duplicate=0.005, seed=9, reorder-delay=5ms"
            .parse()
            .unwrap();
        assert_eq!(s.latency, Duration::from_millis(75));
        assert!((s.duplicate - 0.005).abs() < 1e-12);
        assert_eq!(s.seed, 9);
        assert_eq!(s.reorder_delay, Duration::from_millis(5));
        assert!("".parse::<LinkSpec>().unwrap().is_clear());
        assert!("none".parse::<LinkSpec>().unwrap().is_clear());
        assert!("latency=fast".parse::<LinkSpec>().is_err());
        assert!("loss=120%".parse::<LinkSpec>().is_err());
        assert!("bandwidth=1mbit".parse::<LinkSpec>().is_err());
        assert!("latency".parse::<LinkSpec>().is_err());
    }

    /// Feed `n` packets at 60 a second in virtual time and collect when
    /// each came out.
    fn run(spec: &str, n: u64) -> (Vec<(u64, Duration)>, ConditionerStats) {
        let spec: LinkSpec = spec.parse().unwrap();
        let mut c = Conditioner::new(spec);
        let t0 = Instant::now();
        let gap = Duration::from_micros(16_667);
        let mut out = Vec::new();
        let mut sent_at = Vec::new();
        let step = Duration::from_micros(500);
        let mut now = t0;
        let mut next = 0u64;
        while next < n || !c.is_empty() {
            while next < n && t0 + gap * next as u32 <= now {
                sent_at.push(now);
                c.push(now, next);
                next += 1;
            }
            while let Some(p) = c.pop_due(now) {
                out.push((p, now - sent_at[p as usize]));
            }
            now += step;
        }
        (out, c.stats())
    }

    #[test]
    fn a_clear_link_delivers_everything_at_once_in_order() {
        let (out, stats) = run("", 1000);
        assert_eq!(out.len(), 1000);
        assert!(
            out.iter()
                .enumerate()
                .all(|(i, &(p, d))| p == i as u64 && d.is_zero())
        );
        assert_eq!(stats.lost + stats.reordered + stats.duplicated, 0);
    }

    #[test]
    fn latency_and_jitter_are_delivered_within_tolerance_in_order() {
        let (out, _) = run("latency=150ms,jitter=20ms", 20_000);
        assert_eq!(out.len(), 20_000);
        // In order: jitter alone never reorders.
        assert!(out.windows(2).all(|w| w[0].0 < w[1].0));
        let ms: Vec<f64> = out.iter().map(|(_, d)| d.as_secs_f64() * 1e3).collect();
        let mean = ms.iter().sum::<f64>() / ms.len() as f64;
        let min = ms.iter().cloned().fold(f64::MAX, f64::min);
        let max = ms.iter().cloned().fold(0.0, f64::max);
        // The in-order clamp lifts the mean a little above 150; the polling
        // step adds up to half a millisecond.
        assert!((150.0..158.0).contains(&mean), "mean {mean}");
        assert!(min >= 130.0, "min {min}");
        assert!(max <= 170.6, "max {max}");
    }

    #[test]
    fn loss_reorder_and_duplication_match_their_rates() {
        let n = 200_000;
        let (out, stats) = run("latency=50ms,loss=2%,reorder=1%,duplicate=0.5%,seed=3", n);
        let rate = |k: u64| k as f64 / n as f64;
        assert!((rate(stats.lost) - 0.02).abs() < 0.002, "{stats:?}");
        // Reorder and duplication roll on the packets that survive loss.
        let kept = (n - stats.lost) as f64;
        assert!(
            (stats.reordered as f64 / kept - 0.01).abs() < 0.0015,
            "{stats:?}"
        );
        assert!(
            (stats.duplicated as f64 / kept - 0.005).abs() < 0.001,
            "{stats:?}"
        );
        assert_eq!(out.len() as u64, n - stats.lost + stats.duplicated);
        // Measured from what was delivered: packets that arrived after a
        // higher-numbered one.
        let mut highest = None;
        let mut late = 0u64;
        let mut seen = std::collections::HashSet::new();
        let mut dupes = 0u64;
        for &(p, _) in &out {
            if !seen.insert(p) {
                dupes += 1;
                continue;
            }
            if highest.is_some_and(|h| p < h) {
                late += 1;
            }
            highest = Some(highest.map_or(p, |h: u64| h.max(p)));
        }
        assert_eq!(dupes, stats.duplicated);
        let late_rate = late as f64 / kept;
        assert!((late_rate - 0.01).abs() < 0.002, "late {late_rate}");
        let lost_rate = 1.0 - seen.len() as f64 / n as f64;
        assert!((lost_rate - 0.02).abs() < 0.002, "lost {lost_rate}");
    }

    #[test]
    fn a_seed_repeats_a_run() {
        let a = run("latency=30ms,jitter=10ms,loss=5%,reorder=2%,seed=7", 5000);
        let b = run("latency=30ms,jitter=10ms,loss=5%,reorder=2%,seed=7", 5000);
        assert_eq!(a.0, b.0);
        let c = run("latency=30ms,jitter=10ms,loss=5%,reorder=2%,seed=8", 5000);
        assert_ne!(a.0, c.0);
    }
}
