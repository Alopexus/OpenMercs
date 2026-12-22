//! Time: the client's estimate of the server's tick, how far ahead of it
//! the client runs its own inputs, and the server's rule for an input that
//! arrives late (the plan's *Time*).
//!
//! **The estimate.** A snapshot stamped tick `T` that arrives at local time
//! `t` says the server's clock reads at least `T` plus the one-way delay
//! at `t`. Delay only ever adds, so of the samples `T - t * rate` taken over
//! a window the **largest** is the one least delayed, and the server's tick
//! now is that line plus the smallest one-way delay, taken as half the
//! smallest round trip seen in the window. Jitter, loss and reordering
//! move individual samples down, never the best one up, so they cost the
//! estimate nothing until every sample in the window is slow.
//!
//! **The lead.** The client predicts its own Mech and sends each tick's
//! input stamped with the tick, so an input must reach the server before
//! the server steps that tick: the client runs `rtt / 2 + buffer` ahead of
//! its estimate, the buffer covering the time between two of its input
//! packets (one frame), the round trip's variation
//! ([`ClockConfig::jitter_cover`] times its mean deviation) and a few
//! milliseconds more.
//!
//! **Never backwards.** Both clocks follow their targets by running a
//! little fast or slow ([`ClockConfig::max_slew`]), never by jumping back:
//! a predicted tick, once stepped, stays stepped, and an interpolated
//! frame never rewinds. A clock far *behind* its target jumps forward
//! ([`ClockConfig::snap`]); one far ahead runs slow until it is caught.
//!
//! **The server drops time** (a host more than 250 ms behind its schedule
//! steps on from where it is): its snapshots then arrive on a line behind
//! the window's best, and the window would keep the old line for its whole
//! length, the input clock a second or more ahead of the server until it
//! slewed back. A server merely *late* (behind by less, its steps slow)
//! catches up afterwards, back onto the old line, so the client cannot tell
//! the two apart from arrivals alone: a first version that took a run of
//! late snapshots for a drop set the input clock back under a loaded host
//! that then caught up, and the server repeated a tenth of a pilot's ticks.
//! So **the server says it**: each snapshot carries the ticks it has
//! dropped in all ([`crate::msg::Snapshot::dropped`]), and when that count
//! rises the window starts again from the snapshot and both clocks are set
//! on the new line, back if need be, the one time they run backwards
//! ([`ServerClock::jumps`]); a snapshot from before the drop, arriving late,
//! is not a sample of the new line and is left out. The input clock set
//! back means the ticks the client already stamped are ahead of it: the
//! client stamps nothing new until the clock passes them, its own Mech
//! holding for the time the server lost (which every other player saw it
//! lose), and the server steps the inputs it holds meanwhile.
//!
//! **A late input** ([`InputQueue`]): when the server steps a tick whose
//! input has not arrived, it repeats the pilot's last input, as the
//! original's held keys would, with the one-shot presses cleared (an edge
//! repeated is a second press). The input that arrives afterwards is
//! discarded, but a one-shot press in it is carried to the next tick
//! stepped, so a press is late, never lost.
//!
//! Times are [`Instant`]s, so the tests run the whole loop in virtual time
//! through the link conditioner.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use crate::msg::{InputPacket, InputState, Tick};

/// One simulation tick: 5,494 µs, about 182.0167 a second. Mirrors
/// `mercs_app::SIMULATION_STEP_MICROSECONDS`, which this crate may not
/// depend on.
pub const TICK: Duration = Duration::from_micros(5_494);

/// How long after a drop the clocks are set on the line at each sample
/// ([`ServerClock::observe_snapshot`]).
pub const REANCHOR_SETTLE: Duration = Duration::from_millis(300);

/// The clock's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockConfig {
    /// The server's tick.
    pub tick: Duration,
    /// How long a snapshot's or round trip's sample counts toward the
    /// best of the window.
    pub window: Duration,
    /// How often the client samples and sends its input (its frame): an
    /// input sampled at one frame must still be in time for every tick
    /// the server steps before the next.
    pub send_interval: Duration,
    /// Added to half the round trip in the lead.
    pub buffer: Duration,
    /// The lead also covers this many times the round trip's mean
    /// deviation.
    pub jitter_cover: f64,
    /// The most a clock runs fast or slow while it converges, as a
    /// fraction of real time.
    pub max_slew: f64,
    /// An error is corrected over about this long, within `max_slew`.
    pub settle: Duration,
    /// A clock this far behind its target jumps forward to it.
    pub snap: Duration,
}

impl Default for ClockConfig {
    fn default() -> Self {
        Self {
            tick: TICK,
            window: Duration::from_secs(3),
            send_interval: Duration::from_micros(16_667),
            buffer: Duration::from_millis(8),
            jitter_cover: 2.0,
            max_slew: 0.1,
            settle: Duration::from_millis(500),
            snap: Duration::from_millis(250),
        }
    }
}

// ---------------------------------------------------------------- lines

/// Samples of `tick - t * rate` over a window, and the best (largest) of
/// them: the least delayed.
#[derive(Debug, Clone, Default)]
pub(crate) struct BestOffset {
    window: f64,
    samples: VecDeque<(f64, f64)>,
}

impl BestOffset {
    pub(crate) fn new(window: Duration) -> Self {
        Self {
            window: window.as_secs_f64(),
            samples: VecDeque::new(),
        }
    }

    pub(crate) fn push(&mut self, t: f64, sample: f64) {
        self.samples.push_back((t, sample));
        while self.samples.len() > 1
            && self
                .samples
                .front()
                .is_some_and(|&(s, _)| s < t - self.window)
        {
            self.samples.pop_front();
        }
    }

    pub(crate) fn best(&self) -> Option<f64> {
        self.samples.iter().map(|&(_, s)| s).reduce(f64::max)
    }

    /// How far below the best the `q` quantile of the window's samples
    /// lies: the delay spread, in the samples' units.
    pub(crate) fn spread(&self, q: f64) -> f64 {
        let Some(best) = self.best() else {
            return 0.0;
        };
        let mut d: Vec<f64> = self.samples.iter().map(|&(_, s)| best - s).collect();
        d.sort_by(f64::total_cmp);
        d[((d.len() - 1) as f64 * q.clamp(0.0, 1.0)).round() as usize]
    }
}

/// A clock in ticks that follows a target line `offset + t * rate` without
/// ever running backwards: it runs up to `max_slew` fast or slow toward
/// the line and then on it, and jumps only forward, when far behind.
#[derive(Debug, Clone, Default)]
pub(crate) struct Slew {
    started: bool,
    rate: f64,
    t: f64,
    value: f64,
    speed: f64,
    target: f64,
}

impl Slew {
    pub(crate) fn new(rate: f64) -> Self {
        Self {
            rate,
            speed: 1.0,
            ..Default::default()
        }
    }

    pub(crate) fn started(&self) -> bool {
        self.started
    }

    /// The clock's reading at `t` (not before the last retarget).
    pub(crate) fn value(&self, t: f64) -> f64 {
        let dt = (t - self.t).max(0.0);
        let free = self.value + dt * self.rate * self.speed;
        let line = self.target + t.max(self.t) * self.rate;
        if self.speed > 1.0 {
            free.min(line)
        } else if self.speed < 1.0 {
            free.max(line)
        } else {
            free
        }
    }

    /// Follow the line `target + t * rate` from `t` on.
    pub(crate) fn retarget(&mut self, t: f64, target: f64, cfg: &ClockConfig) {
        if !self.started {
            *self = Self {
                started: true,
                rate: self.rate,
                t,
                value: target + t * self.rate,
                speed: 1.0,
                target,
            };
            return;
        }
        let t = t.max(self.t);
        let now = self.value(t);
        self.t = t;
        self.value = now;
        self.target = target;
        let error = target + t * self.rate - now;
        if error > cfg.snap.as_secs_f64() * self.rate {
            self.value += error;
            self.speed = 1.0;
        } else {
            let correction = error / (cfg.settle.as_secs_f64() * self.rate);
            self.speed = 1.0 + correction.clamp(-cfg.max_slew, cfg.max_slew);
        }
    }
}

// ---------------------------------------------------------------- client

/// The client's estimate of the server's tick, and the tick it runs its
/// own inputs at.
#[derive(Debug, Clone)]
pub struct ServerClock {
    cfg: ClockConfig,
    rate: f64,
    origin: Option<Instant>,
    arrivals: BestOffset,
    rtts: VecDeque<(f64, f64)>,
    srtt: Option<f64>,
    rttvar: f64,
    server: Slew,
    input: Slew,
    newest: Option<Tick>,
    /// The ticks the server had dropped, as its newest snapshot said.
    dropped: Option<u32>,
    /// When the clocks were last re-anchored at a drop.
    reanchored: Option<f64>,
    jumps: u64,
}

impl Default for ServerClock {
    fn default() -> Self {
        Self::new(ClockConfig::default())
    }
}

impl ServerClock {
    pub fn new(cfg: ClockConfig) -> Self {
        let rate = 1.0 / cfg.tick.as_secs_f64();
        Self {
            cfg,
            rate,
            origin: None,
            arrivals: BestOffset::new(cfg.window),
            rtts: VecDeque::new(),
            srtt: None,
            rttvar: 0.0,
            server: Slew::new(rate),
            input: Slew::new(rate),
            newest: None,
            dropped: None,
            reanchored: None,
            jumps: 0,
        }
    }

    pub fn config(&self) -> &ClockConfig {
        &self.cfg
    }

    fn secs(&mut self, now: Instant) -> f64 {
        let origin = *self.origin.get_or_insert(now);
        now.saturating_duration_since(origin).as_secs_f64()
    }

    fn secs_of(&self, now: Instant) -> f64 {
        self.origin
            .map_or(0.0, |o| now.saturating_duration_since(o).as_secs_f64())
    }

    /// A round trip measured at `now` (the transport's, or an echo's).
    pub fn observe_rtt(&mut self, now: Instant, rtt: Duration) {
        let t = self.secs(now);
        let r = rtt.as_secs_f64();
        self.rtts.push_back((t, r));
        while self.rtts.len() > 1
            && self
                .rtts
                .front()
                .is_some_and(|&(s, _)| s < t - self.cfg.window.as_secs_f64())
        {
            self.rtts.pop_front();
        }
        // RFC 6298's smoothing.
        match self.srtt {
            None => {
                self.srtt = Some(r);
                self.rttvar = r / 2.0;
            }
            Some(s) => {
                self.rttvar = 0.75 * self.rttvar + 0.25 * (s - r).abs();
                self.srtt = Some(0.875 * s + 0.125 * r);
            }
        }
        self.retarget(t);
    }

    /// A snapshot stamped `tick` arrived at `now`, the server having
    /// dropped `dropped` ticks in all by then. Snapshots arriving out of
    /// order or twice are fine: each is one sample. A count higher than
    /// any before is a drop: the window starts again from this snapshot and
    /// both clocks are set on its line; a count lower than one already seen
    /// is a snapshot from before a drop, and no sample of the line now.
    pub fn observe_snapshot(&mut self, now: Instant, tick: Tick, dropped: u32) {
        let t = self.secs(now);
        match self.dropped {
            Some(d) if dropped < d => return,
            Some(d) if dropped > d => {
                self.arrivals = BestOffset::new(self.cfg.window);
                self.server = Slew::new(self.rate);
                self.input = Slew::new(self.rate);
                self.reanchored = Some(t);
                self.jumps += 1;
            }
            _ => {}
        }
        self.dropped = Some(dropped);
        self.arrivals.push(t, tick as f64 - t * self.rate);
        self.newest = Some(self.newest.map_or(tick, |n| n.max(tick)));
        self.retarget(t);
    }

    /// **Times the server's clock jumped back** and both clocks were set on
    /// its new line (the only times they run backwards).
    pub fn jumps(&self) -> u64 {
        self.jumps
    }

    fn retarget(&mut self, t: f64) {
        let Some(best) = self.arrivals.best() else {
            return;
        };
        // For a while after a drop, the clocks are set on the line at each
        // sample, as at the start: the first snapshots after it may be the
        // late end of a stall (a burst the server stepped to catch up before
        // it gave up), and the best of the new window only rises.
        if self
            .reanchored
            .is_some_and(|r| t - r < REANCHOR_SETTLE.as_secs_f64())
        {
            self.server = Slew::new(self.rate);
            self.input = Slew::new(self.rate);
        }
        let target = best + self.one_way() * self.rate;
        self.server.retarget(t, target, &self.cfg);
        let lead = self.lead().as_secs_f64() * self.rate;
        self.input.retarget(t, target + lead, &self.cfg);
    }

    /// Half the smallest round trip in the window (0 before any).
    fn one_way(&self) -> f64 {
        self.rtts
            .iter()
            .map(|&(_, r)| r)
            .reduce(f64::min)
            .map_or(0.0, |r| r / 2.0)
    }

    /// Whether a snapshot has arrived, so the readings mean something.
    pub fn is_synced(&self) -> bool {
        self.server.started()
    }

    /// The newest snapshot tick seen.
    pub fn newest_snapshot(&self) -> Option<Tick> {
        self.newest
    }

    /// The smoothed round trip, once one is measured.
    pub fn rtt(&self) -> Option<Duration> {
        self.srtt.map(Duration::from_secs_f64)
    }

    /// The round trip's mean deviation.
    pub fn rtt_deviation(&self) -> Duration {
        Duration::from_secs_f64(self.rttvar)
    }

    /// How far ahead of the server the client runs its inputs: half the
    /// round trip, one send interval, the jitter cover and the buffer.
    pub fn lead(&self) -> Duration {
        let half = self.srtt.unwrap_or(0.0) / 2.0;
        Duration::from_secs_f64(
            half + self.cfg.send_interval.as_secs_f64()
                + self.cfg.jitter_cover * self.rttvar
                + self.cfg.buffer.as_secs_f64(),
        )
    }

    /// The estimate of the server's tick at `now`, fractional; never
    /// decreases as `now` advances but at a jump ([`Self::jumps`]). Zero
    /// before the first snapshot.
    pub fn server_tick(&self, now: Instant) -> f64 {
        if !self.server.started() {
            return 0.0;
        }
        self.server.value(self.secs_of(now)).max(0.0)
    }

    /// The tick the client's own Mech is predicted at, and its input
    /// stamped with, at `now`: the server's tick plus the lead. Never
    /// decreases as `now` advances but at a jump ([`Self::jumps`]), after
    /// which a client stamps nothing until it passes what it stamped.
    pub fn input_tick(&self, now: Instant) -> f64 {
        if !self.input.started() {
            return 0.0;
        }
        self.input.value(self.secs_of(now)).max(0.0)
    }

    /// [`Self::input_tick`]'s whole tick: the newest tick whose input is
    /// sampled at `now`.
    pub fn input_tick_floor(&self, now: Instant) -> Tick {
        self.input_tick(now).floor() as Tick
    }
}

// ---------------------------------------------------------------- server

/// What [`InputQueue`] has seen, for the server's statistics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InputStats {
    /// Ticks stepped with the pilot's own input.
    pub on_time: u64,
    /// Ticks stepped with the last input repeated (the input was late or
    /// lost).
    pub repeated: u64,
    /// Inputs that arrived for a tick already stepped and were discarded
    /// (not counting copies of inputs already stepped).
    pub late: u64,
    /// One-shot presses carried from a late input to the next tick.
    pub carried_presses: u64,
    /// Inputs too far ahead of the server to be held.
    pub too_far: u64,
    /// How many ticks ahead of the server's next step the newest input of
    /// the last packet arrived (negative: behind).
    pub last_margin: i64,
}

/// One tick's input as the server steps it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Taken {
    pub input: InputState,
    /// The input did not arrive in time; this is the last one repeated.
    pub repeated: bool,
    /// How far behind this input its pilot saw the others, ticks: the
    /// [`InputPacket::view_lag`] of the packet that brought it, or the last
    /// one's for a repeated tick (ADR 0135). `None` before any.
    pub view_lag: Option<u16>,
}

/// The one-shot presses of an input (`ActionState`'s edges).
fn presses(i: &InputState) -> InputState {
    InputState {
        fire_all: i.fire_all,
        next_weapon_group: i.next_weapon_group,
        toggle_group_fire: i.toggle_group_fire,
        assign_weapon_group: i.assign_weapon_group,
        feet_to_torso: i.feet_to_torso,
        group_grid: i.group_grid,
        toggle_masc: i.toggle_masc,
        ..InputState::default()
    }
}

fn has_press(i: &InputState) -> bool {
    i.fire_all
        || i.next_weapon_group
        || i.toggle_group_fire
        || i.assign_weapon_group.is_some()
        || i.feet_to_torso
        || i.group_grid != 0
        || i.toggle_masc
}

/// `i` without its one-shot presses: what a held key repeats.
fn held(i: &InputState) -> InputState {
    InputState {
        fire_all: false,
        next_weapon_group: false,
        toggle_group_fire: false,
        assign_weapon_group: None,
        feet_to_torso: false,
        group_grid: 0,
        toggle_masc: false,
        ..*i
    }
}

/// Add `p`'s presses to `i` where `i` has none of its own.
fn with_presses(mut i: InputState, p: &InputState) -> InputState {
    i.fire_all |= p.fire_all;
    i.next_weapon_group |= p.next_weapon_group;
    i.toggle_group_fire |= p.toggle_group_fire;
    i.feet_to_torso |= p.feet_to_torso;
    // The grid's presses (item 29), each its own bit.
    i.group_grid |= p.group_grid;
    i.toggle_masc |= p.toggle_masc;
    if i.assign_weapon_group.is_none() {
        i.assign_weapon_group = p.assign_weapon_group;
    }
    i
}

/// One pilot's inputs on the server: held by tick until stepped, the last
/// one repeated for a tick whose input is late.
#[derive(Debug, Clone)]
pub struct InputQueue {
    pending: BTreeMap<Tick, (InputState, Option<u16>)>,
    /// The view lag of the last input taken, which a repeated tick keeps.
    last_view_lag: Option<u16>,
    /// The next tick to be stepped; inputs for earlier ticks are late.
    next: Tick,
    last: InputState,
    /// Recently stepped ticks that were repeated, so their late input's
    /// presses can be carried.
    repeated: BTreeSet<Tick>,
    carry: Option<InputState>,
    /// Inputs further ahead than this are refused.
    max_ahead: Tick,
    stats: InputStats,
}

impl InputQueue {
    /// A queue whose first step is `first_tick`. Inputs up to `max_ahead`
    /// ticks past the next step are held.
    pub fn new(first_tick: Tick, max_ahead: Tick) -> Self {
        Self {
            pending: BTreeMap::new(),
            last_view_lag: None,
            next: first_tick,
            last: InputState::default(),
            repeated: BTreeSet::new(),
            carry: None,
            max_ahead,
            stats: InputStats::default(),
        }
    }

    pub fn stats(&self) -> InputStats {
        self.stats
    }

    /// The next tick [`Self::take`] expects.
    pub fn next_tick(&self) -> Tick {
        self.next
    }

    /// The newest tick whose input is held, or else the last tick stepped:
    /// what the server acknowledges, so the client stops resending inputs
    /// it no longer needs.
    pub fn newest_received(&self) -> Option<Tick> {
        self.pending
            .keys()
            .next_back()
            .copied()
            .or_else(|| self.next.checked_sub(1))
    }

    /// Take in a client's packet.
    pub fn receive(&mut self, packet: &InputPacket) {
        if packet.inputs.is_empty() {
            return;
        }
        self.stats.last_margin = packet.newest_tick as i64 - self.next as i64;
        for (i, input) in packet.inputs.iter().enumerate() {
            let tick = packet.tick_of(i);
            if tick < self.next {
                // Already stepped. A copy of an input that was stepped is
                // nothing; one whose tick was repeated is late.
                if self.repeated.remove(&tick) {
                    self.stats.late += 1;
                    if has_press(input) {
                        self.stats.carried_presses += 1;
                        let p = presses(input);
                        self.carry = Some(match self.carry {
                            Some(c) => with_presses(c, &p),
                            None => p,
                        });
                    }
                }
            } else if tick - self.next > self.max_ahead {
                self.stats.too_far += 1;
            } else {
                self.pending
                    .entry(tick)
                    .or_insert((*input, packet.view_lag));
            }
        }
    }

    /// The input to step `tick` with. Ticks are taken in order; a skipped
    /// tick counts as repeated.
    pub fn take(&mut self, tick: Tick) -> Taken {
        while self.next < tick {
            // A tick the caller skipped: the same rule.
            let _ = self.take(self.next);
        }
        let (input, repeated) = match self.pending.remove(&tick) {
            Some((i, view_lag)) => {
                self.stats.on_time += 1;
                if view_lag.is_some() {
                    self.last_view_lag = view_lag;
                }
                (i, false)
            }
            None => {
                self.stats.repeated += 1;
                self.repeated.insert(tick);
                (held(&self.last), true)
            }
        };
        let input = match self.carry.take() {
            Some(p) => with_presses(input, &p),
            None => input,
        };
        self.last = input;
        self.next = tick + 1;
        // Anything held for an earlier tick is now late; forget repeats
        // too old for any packet to still carry.
        self.pending = self.pending.split_off(&self.next);
        let keep = self
            .next
            .saturating_sub(crate::msg::MAX_INPUTS_PER_PACKET as Tick);
        self.repeated = self.repeated.split_off(&keep);
        Taken {
            input,
            repeated,
            view_lag: self.last_view_lag,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conditioner::{Conditioner, LinkSpec};

    fn input(throttle: f32) -> InputState {
        InputState {
            throttle,
            ..Default::default()
        }
    }

    /// **Each input keeps the view lag its packet said** (ADR 0135), and a
    /// repeated tick the last one's.
    #[test]
    fn an_input_keeps_its_packets_view_lag() {
        let mut q = InputQueue::new(100, 364);
        q.receive(&InputPacket {
            view_lag: Some(25),
            ..packet(101, vec![input(0.5), input(0.5)])
        });
        q.receive(&InputPacket {
            view_lag: Some(27),
            ..packet(102, vec![input(0.5), input(0.5)])
        });
        assert_eq!(q.take(100).view_lag, Some(25));
        assert_eq!(q.take(101).view_lag, Some(25), "the first packet's");
        assert_eq!(q.take(102).view_lag, Some(27));
        let t = q.take(103);
        assert!(t.repeated);
        assert_eq!(t.view_lag, Some(27), "the last one's");
    }

    fn packet(newest: Tick, inputs: Vec<InputState>) -> InputPacket {
        InputPacket {
            snapshot_ack: None,
            newest_tick: newest,
            inputs,
            view_lag: None,
        }
    }

    #[test]
    fn a_slewing_clock_never_runs_backwards_and_snaps_only_forward() {
        let cfg = ClockConfig::default();
        let rate = 1.0 / cfg.tick.as_secs_f64();
        let mut s = Slew::new(rate);
        s.retarget(0.0, 1000.0, &cfg);
        assert!((s.value(0.0) - 1000.0).abs() < 1e-9);
        // The target falls 30 ticks behind: the clock runs slow, not back.
        s.retarget(1.0, 970.0, &cfg);
        let mut prev = s.value(1.0);
        let mut t = 1.0;
        while t < 4.0 {
            t += 0.001;
            let v = s.value(t);
            assert!(v >= prev, "backwards at {t}: {prev} -> {v}");
            prev = v;
        }
        assert!(
            (s.value(4.0) - (970.0 + 4.0 * rate)).abs() < 1e-6,
            "on the line"
        );
        // Far ahead of the clock: it jumps forward.
        s.retarget(4.0, 970.0 + 0.5 * rate, &cfg);
        assert!((s.value(4.0) - (970.0 + 4.5 * rate)).abs() < 1e-6);
    }

    /// **The alignment's press is a one-shot like the weapon block's**
    /// (item 21): a tick stepped on a repeated input does not press it
    /// again, and a press that arrives late is carried to the next tick
    /// stepped, so one press on the client is one alignment on the server.
    #[test]
    fn the_alignment_press_is_not_repeated_and_a_late_one_is_carried() {
        let mut q = InputQueue::new(100, 400);
        let mut a = input(1.0);
        a.feet_to_torso = true;
        q.receive(&packet(100, vec![a]));
        let t = q.take(100);
        assert!(!t.repeated && t.input.feet_to_torso);
        // 101 has not come: the lever repeats, the press does not.
        let t = q.take(101);
        assert!(t.repeated && t.input.throttle == 1.0);
        assert!(!t.input.feet_to_torso, "one press is one alignment");
        // 101 arrives late carrying a press of its own.
        let mut late = input(1.0);
        late.feet_to_torso = true;
        q.receive(&packet(101, vec![a, late]));
        let t = q.take(102);
        assert!(t.input.feet_to_torso, "the late press is carried");
        let t = q.take(103);
        assert!(!t.input.feet_to_torso, "and carried once");
    }

    /// **The MASC's press is a one-shot** (`RULE` 147): a repeated input
    /// does not flip it back, and a late press is carried once, so one press
    /// on the client is one on the server.
    #[test]
    fn the_masc_press_is_not_repeated_and_a_late_one_is_carried() {
        let mut q = InputQueue::new(100, 400);
        let mut a = input(1.0);
        a.toggle_masc = true;
        q.receive(&packet(100, vec![a]));
        assert!(q.take(100).input.toggle_masc);
        let t = q.take(101);
        assert!(t.repeated && !t.input.toggle_masc, "one press is one");
        let mut late = input(1.0);
        late.toggle_masc = true;
        q.receive(&packet(101, vec![a, late]));
        assert!(q.take(102).input.toggle_masc, "carried");
        assert!(!q.take(103).input.toggle_masc, "once");
    }

    /// **The grid's presses are one-shots** (item 29, `RULE` 142): a
    /// repeated input does not press the cursor again, and a late press is
    /// carried once, so one press on the client is one step on the server.
    #[test]
    fn the_grid_presses_are_not_repeated_and_a_late_one_is_carried() {
        let mut q = InputQueue::new(100, 400);
        let mut a = input(1.0);
        a.group_grid = 0b1_0010;
        q.receive(&packet(100, vec![a]));
        let t = q.take(100);
        assert_eq!(t.input.group_grid, 0b1_0010);
        let t = q.take(101);
        assert!(t.repeated);
        assert_eq!(t.input.group_grid, 0, "one press is one step");
        let mut late = input(1.0);
        late.group_grid = 0b0_1000;
        q.receive(&packet(101, vec![a, late]));
        assert_eq!(q.take(102).input.group_grid, 0b0_1000, "carried");
        assert_eq!(q.take(103).input.group_grid, 0, "once");
    }

    #[test]
    fn a_late_input_repeats_the_last_with_its_presses_cleared() {
        let mut q = InputQueue::new(100, 400);
        let mut a = input(1.0);
        a.fire = true;
        a.next_weapon_group = true;
        q.receive(&packet(100, vec![a]));
        let t = q.take(100);
        assert!(!t.repeated);
        assert_eq!(t.input, a);
        // Tick 101's input has not come: the held keys repeat, the press
        // does not.
        let t = q.take(101);
        assert!(t.repeated);
        assert!(t.input.fire && t.input.throttle == 1.0);
        assert!(!t.input.next_weapon_group);
        // It arrives late, with a press of its own: carried to tick 102.
        let mut late = input(0.5);
        late.toggle_group_fire = true;
        q.receive(&packet(101, vec![a, late]));
        let t = q.take(102);
        assert!(t.repeated, "102's input has not come either");
        assert!(t.input.toggle_group_fire, "the late press is carried");
        assert!(!t.input.feet_to_torso);
        assert!(!t.input.next_weapon_group);
        let s = q.stats();
        assert_eq!(
            (s.on_time, s.repeated, s.late, s.carried_presses),
            (1, 2, 1, 1)
        );
        // Copies of an input already stepped count for nothing.
        q.receive(&packet(100, vec![a]));
        assert_eq!(q.stats().late, 1);
    }

    #[test]
    fn inputs_too_far_ahead_are_refused_and_skipped_ticks_repeat() {
        let mut q = InputQueue::new(0, 10);
        q.receive(&packet(50, vec![input(1.0)]));
        assert_eq!(q.stats().too_far, 1);
        q.receive(&packet(5, vec![input(0.25)]));
        let t = q.take(5);
        assert!(!t.repeated);
        assert_eq!(q.stats().repeated, 5, "ticks 0 to 4 repeated");
        assert_eq!(q.newest_received(), Some(5));
    }

    // ------------------------------------------------ the loop, virtually

    /// A link that can change mid-run: new packets go to the newest
    /// conditioner, and every one drains.
    struct Link<T: Clone> {
        dirs: Vec<Conditioner<T>>,
    }

    impl<T: Clone> Link<T> {
        fn new(spec: &str, seed: u64) -> Self {
            let mut s: LinkSpec = spec.parse().unwrap();
            s.seed = seed;
            Self {
                dirs: vec![Conditioner::new(s)],
            }
        }

        fn change(&mut self, spec: &str, seed: u64) {
            let mut s: LinkSpec = spec.parse().unwrap();
            s.seed = seed;
            self.dirs.push(Conditioner::new(s));
        }

        fn push(&mut self, now: Instant, p: T) {
            self.dirs.last_mut().unwrap().push(now, p);
        }

        fn pop(&mut self, now: Instant) -> Option<T> {
            self.dirs.iter_mut().find_map(|c| c.pop_due(now))
        }
    }

    #[derive(Clone)]
    enum Down {
        Snapshot {
            tick: Tick,
            input_ack: Option<Tick>,
            dropped: u32,
        },
        Pong(Instant),
    }

    #[derive(Clone)]
    enum Up {
        Input(InputPacket),
        Ping(Instant),
    }

    #[derive(Default, Debug)]
    struct Outcome {
        /// |estimate - server tick| over each phase after it settles,
        /// ticks.
        worst_error: Vec<f64>,
        /// Ticks the server repeated after each phase settled, and ticks
        /// stepped.
        repeated: Vec<(u64, u64)>,
        /// How far ahead the inputs arrived on average, ms, per phase.
        mean_margin_ms: Vec<f64>,
        leads_ms: Vec<f64>,
        /// Each millisecond once synced: the time, the estimate's error in
        /// ticks, and how far the newest input stamped ran ahead of the
        /// server's tick beyond the lead, in ms.
        samples: Vec<(f64, f64, f64)>,
        jumps: u64,
    }

    /// Run the client and server for `phases` (a link spec per direction
    /// and how long), 1 ms a step: snapshots at 30 Hz, inputs at 60, a
    /// round-trip echo at 10 Hz (QUIC's acknowledgements give the
    /// transport's). Asserts both clocks never run backwards.
    fn fly(phases: &[(&str, f64)], seed: u64) -> Outcome {
        fly_with(phases, seed, ClockConfig::default(), &|t| (t, 0))
    }

    /// [`fly`] under `cfg`, the server's clock reading `server(t).0`
    /// seconds at real time `t`, having dropped `server(t).1` ticks (a
    /// stall and a drop: see [`stalled`]). Both clocks may run backwards
    /// only at a jump the clock counts.
    fn fly_with(
        phases: &[(&str, f64)],
        seed: u64,
        cfg: ClockConfig,
        server: &dyn Fn(f64) -> (f64, u32),
    ) -> Outcome {
        let tick_s = cfg.tick.as_secs_f64();
        let start = Instant::now();
        // The server started long before the client, at an unknown time.
        let server_epoch = 1234.567;
        let true_tick = |t: f64| (server(t).0 + server_epoch) / tick_s;

        let mut up: Link<Up> = Link::new(phases[0].0, seed);
        let mut down: Link<Down> = Link::new(phases[0].0, seed ^ 0x55);
        let mut clock = ServerClock::new(cfg);
        let first = true_tick(0.0).floor() as Tick;
        let mut queue = InputQueue::new(first, 2 * 182);
        let mut stepped = first; // next tick the server steps
        let mut next_snapshot = first;
        let mut unacked: VecDeque<(Tick, InputState)> = VecDeque::new();
        let mut sampled: Option<Tick> = None;
        let mut last_frame = -1.0f64;
        let mut last_ping = -1.0f64;
        let (mut prev_est, mut prev_input) = (0.0f64, 0.0f64);
        let mut prev_jumps = 0;
        let mut jumped_at = f64::NEG_INFINITY;

        let mut out = Outcome::default();
        let mut phase_start = 0.0;
        let mut ms = 0u64;
        for (k, &(spec, secs)) in phases.iter().enumerate() {
            if k > 0 {
                up.change(spec, seed + k as u64);
                down.change(spec, (seed + k as u64) ^ 0x55);
            }
            let settle_at = phase_start + 5.0;
            let mut worst: f64 = 0.0;
            let stats0 = queue.stats();
            let mut margins = (0.0, 0u64);
            let end = phase_start + secs;
            let mut stats_settled = None;
            while (ms as f64) / 1000.0 < end {
                ms += 1;
                let t = ms as f64 / 1000.0;
                let now = start + Duration::from_millis(ms);
                if t >= settle_at && stats_settled.is_none() {
                    stats_settled = Some(queue.stats());
                }
                // The server steps every tick due, snapshots every sixth.
                while (stepped as f64) <= true_tick(t) {
                    let _ = queue.take(stepped);
                    if stepped >= next_snapshot {
                        down.push(
                            now,
                            Down::Snapshot {
                                tick: stepped,
                                input_ack: queue.newest_received(),
                                dropped: server(t).1,
                            },
                        );
                        next_snapshot = stepped + 6;
                    }
                    stepped += 1;
                }
                while let Some(p) = up.pop(now) {
                    match p {
                        Up::Input(p) => {
                            if t >= settle_at {
                                // Arrival lead of the newest input, in ms.
                                let lead = (p.newest_tick as f64 - true_tick(t)) * tick_s;
                                margins.0 += lead * 1e3;
                                margins.1 += 1;
                            }
                            queue.receive(&p);
                        }
                        Up::Ping(sent) => down.push(now, Down::Pong(sent)),
                    }
                }
                while let Some(p) = down.pop(now) {
                    match p {
                        Down::Snapshot {
                            tick,
                            input_ack,
                            dropped,
                        } => {
                            clock.observe_snapshot(now, tick, dropped);
                            if let Some(a) = input_ack {
                                while unacked.front().is_some_and(|&(t, _)| t <= a) {
                                    unacked.pop_front();
                                }
                            }
                        }
                        Down::Pong(sent) => clock.observe_rtt(now, now - sent),
                    }
                }
                if t - last_ping >= 0.1 {
                    last_ping = t;
                    up.push(now, Up::Ping(now));
                }
                if t - last_frame >= 1.0 / 60.0 && clock.is_synced() {
                    last_frame = t;
                    let target = clock.input_tick_floor(now);
                    let from = sampled.map_or(target, |s| s + 1);
                    for tk in from..=target {
                        unacked.push_back((tk, input(1.0)));
                    }
                    if from <= target {
                        sampled = Some(target);
                    }
                    if let Some(&(newest, _)) = unacked.back() {
                        let inputs = unacked.iter().map(|&(_, i)| i).collect();
                        up.push(now, Up::Input(packet(newest, inputs)));
                    }
                }
                if clock.is_synced() {
                    let est = clock.server_tick(now);
                    let inp = clock.input_tick(now);
                    if clock.jumps() > prev_jumps {
                        jumped_at = t;
                    }
                    prev_jumps = clock.jumps();
                    // Backwards only at a jump, and while it settles.
                    let jumped = t - jumped_at <= REANCHOR_SETTLE.as_secs_f64() + 0.001;
                    assert!(est >= prev_est || jumped, "estimate ran backwards at {t}");
                    assert!(
                        inp >= prev_input || jumped,
                        "input clock ran backwards at {t}"
                    );
                    prev_est = est;
                    prev_input = inp;
                    if let Some(newest) = sampled {
                        let ahead = (f64::from(newest) - true_tick(t)) * tick_s * 1e3
                            - clock.lead().as_secs_f64() * 1e3;
                        out.samples.push((t, est - true_tick(t), ahead));
                    }
                    if t >= settle_at {
                        worst = worst.max((est - true_tick(t)).abs());
                    }
                }
            }
            let s1 = queue.stats();
            let s0 = stats_settled.unwrap_or(stats0);
            out.worst_error.push(worst);
            out.repeated.push((
                s1.repeated - s0.repeated,
                (s1.on_time + s1.repeated) - (s0.on_time + s0.repeated),
            ));
            out.mean_margin_ms.push(margins.0 / margins.1.max(1) as f64);
            out.leads_ms.push(clock.lead().as_secs_f64() * 1e3);
            phase_start = end;
        }
        out.jumps = clock.jumps();
        out
    }

    /// A server clock that runs with real time until `at`, stops for
    /// `stall` seconds, and then goes on `jump` seconds off its old line
    /// (negative: it dropped that much time, and says so).
    fn stalled(at: f64, stall: f64, jump: f64) -> impl Fn(f64) -> (f64, u32) {
        let dropped = (-jump / TICK.as_secs_f64()).round().max(0.0) as u32;
        move |t| {
            if t < at {
                (t, 0)
            } else if t < at + stall {
                (at, 0)
            } else {
                (t + jump, dropped)
            }
        }
    }

    /// A server that falls `lag` seconds behind over a second from `at`
    /// (its steps slow) and catches up over the next, dropping nothing.
    fn lagged(at: f64, lag: f64) -> impl Fn(f64) -> (f64, u32) {
        move |t| {
            let d = t - at;
            let time = if d < 0.0 {
                t
            } else if d < 1.0 {
                at + d * (1.0 - lag)
            } else if d < 2.0 {
                at + (1.0 - lag) + (d - 1.0) * (1.0 + lag)
            } else {
                t
            };
            (time, 0)
        }
    }

    /// **After the server drops time, the input clock follows it at once**
    /// (the `server3` lane's finding: it stayed on the old line for the
    /// window's 3 s and then slewed back at 10 %, the inputs up to a second
    /// ahead). The server stalls and drops 300 ms, a second (the R2's
    /// 1.25 s stall) and 3 s, and says so, clear and on the bad link: the
    /// clock jumps once, the estimate is within 4 ticks of the server's
    /// within 0.6 s of the stream resuming, the newest input stamped is back
    /// within 30 ms of the lead once the server has stepped the inputs it
    /// held (the drop's length, at most), and no tick is repeated. A server
    /// late by 240 ms that catches up, dropping nothing (a loaded host), is
    /// no jump, and no tick is repeated. The control, the drop unsaid: the
    /// input runs more than half a second ahead three seconds after the
    /// stream resumed.
    #[test]
    fn after_the_server_drops_time_the_input_clock_follows_at_once() {
        let at = 12.0;
        let cases = [(0.4, -0.3), (1.25, -1.0), (3.2, -3.0)];
        for link in ["", BAD] {
            for (stall, jump) in cases {
                let resume = at + stall;
                let dropped = -jump;
                let o = fly_with(
                    &[(link, 25.0)],
                    3,
                    ClockConfig::default(),
                    &stalled(at, stall, jump),
                );
                let worst_after = |from: f64, k: usize| {
                    o.samples
                        .iter()
                        .filter(|s| s.0 >= from)
                        .map(|s| if k == 1 { s.1.abs() } else { s.2 })
                        .fold(0.0f64, f64::max)
                };
                let est_err = worst_after(resume + 0.6, 1);
                let settled_at = o
                    .samples
                    .iter()
                    .filter(|s| s.0 >= resume)
                    .rev()
                    .take_while(|s| s.2 <= 30.0)
                    .last()
                    .map_or(f64::NAN, |s| s.0 - resume);
                let (rep, total) = o.repeated[0];
                eprintln!(
                    "'{link}' drop {dropped} s: {} jump(s), estimate within {est_err:.2} ticks from 0.6 s, input back on its lead {settled_at:.2} s after the stream resumed, {rep} of {total} repeated",
                    o.jumps
                );
                assert_eq!(o.jumps, 1, "'{link}' drop {dropped}");
                assert!(est_err <= 4.0, "'{link}' drop {dropped}: {est_err}");
                assert!(
                    settled_at <= dropped + 0.6,
                    "'{link}' drop {dropped}: {settled_at} s"
                );
                assert!(
                    (rep as f64) < total as f64 * 0.002,
                    "'{link}' drop {dropped}: {rep} of {total} repeated"
                );
            }
        }
        // A late server that catches up: no jump.
        for link in ["", BAD] {
            let o = fly_with(
                &[(link, 25.0)],
                3,
                ClockConfig::default(),
                &lagged(at, 0.24),
            );
            let (rep, total) = o.repeated[0];
            eprintln!(
                "'{link}' late 240 ms, caught up: {} jump(s), {rep} of {total} repeated",
                o.jumps
            );
            assert_eq!(o.jumps, 0, "'{link}' late");
            assert!(
                (rep as f64) < total as f64 * 0.002,
                "'{link}' late: {rep} of {total}"
            );
        }
        // The control: the drop unsaid, the old window.
        let unsaid = stalled(at, 1.25, -1.0);
        let o = fly_with(&[("", 25.0)], 3, ClockConfig::default(), &|t| {
            (unsaid(t).0, 0)
        });
        let ahead = o
            .samples
            .iter()
            .find(|s| s.0 >= at + 1.25 + 3.0)
            .map_or(0.0, |s| s.2);
        eprintln!("control, drop 1 s unsaid: input {ahead:.0} ms past its lead 3 s after");
        assert_eq!(o.jumps, 0);
        assert!(ahead > 500.0, "the control: {ahead} ms");
    }

    const BAD: &str = "latency=75ms,jitter=20ms,loss=2%,reorder=1%";

    #[test]
    fn the_estimate_holds_the_server_tick_on_a_clear_link() {
        let o = fly(&[("", 10.0)], 1);
        eprintln!("{o:?}");
        assert!(o.worst_error[0] <= 1.0, "{o:?}");
        assert_eq!(o.repeated[0].0, 0, "{o:?}");
    }

    #[test]
    fn under_a_bad_link_the_estimate_holds_and_inputs_arrive_in_time() {
        // 150 ms round trip (75 each way), 20 ms jitter, 2 % loss and 1 %
        // reordering each way: the plan's bad link.
        for seed in [1, 2, 3, 4] {
            let o = fly(&[(BAD, 30.0)], seed);
            eprintln!("seed {seed}: {o:?}");
            assert!(o.worst_error[0] <= 4.0, "seed {seed}: {o:?}");
            let (rep, total) = o.repeated[0];
            assert!(
                (rep as f64) < total as f64 * 0.002,
                "seed {seed}: {rep} of {total} ticks repeated: {o:?}"
            );
            // Early, but not by much more than a frame and the jitter
            // ask (measured: 54 to 57 ms).
            assert!(
                o.mean_margin_ms[0] > 0.0 && o.mean_margin_ms[0] < 75.0,
                "seed {seed}: {o:?}"
            );
        }
    }

    #[test]
    fn a_route_that_slows_and_speeds_up_is_followed_without_running_backwards() {
        let o = fly(
            &[
                (BAD, 15.0),
                ("latency=150ms,jitter=30ms,loss=2%,reorder=1%", 15.0),
                ("latency=20ms,jitter=5ms,loss=2%,reorder=1%", 15.0),
            ],
            7,
        );
        eprintln!("{o:?}");
        for (k, e) in o.worst_error.iter().enumerate() {
            assert!(*e <= 5.0, "phase {k}: {o:?}");
        }
        for (k, &(rep, total)) in o.repeated.iter().enumerate() {
            assert!((rep as f64) < total as f64 * 0.005, "phase {k}: {o:?}");
        }
    }
}
