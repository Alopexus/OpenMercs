//! Interpolation of others: every actor but the player's own Mech is drawn
//! a little in the past, between two snapshots the client already holds
//! (the plan's *What a client predicts and what it is told*: "interpolated
//! about 100 ms behind").
//!
//! [`Interpolator`] keeps each actor's recent states by snapshot tick and
//! draws them at a **render tick** that runs `delay` behind the stream of
//! snapshots as it arrives. The stream's line is the best (least delayed)
//! arrival of a window, as in [`crate::clock`]; the delay is at least
//! [`InterpConfig::min_delay`] (100 ms) and grows with the arrivals'
//! spread, so that two snapshots' worth of time (one may be lost) plus the
//! jitter is always covered: `max(min_delay, 2 * interval + spread)`. The
//! render clock follows its target without ever running backwards.
//!
//! - **Positions** and velocities are interpolated linearly, **headings and
//!   torso angles the short way round**, the **animation phase**
//!   cyclically; class, flags and visible damage step at the snapshot that
//!   changed them.
//! - **A reseat is not a move** (ADR 0144): a state carrying any of
//!   [`InterpConfig::reseat_flags`] followed by one carrying none of them
//!   (a wreck seated again whole at its start, the client's
//!   `FLAG_DESTROYED`) is drawn as the earlier until the later's tick and
//!   then as the later: nothing in between. Interpolated, the wreck slid
//!   from where it fell to its start over one snapshot's span with the
//!   earlier state's flags, still dead, and whatever rides a wreck rode the
//!   slide.
//! - **A gap** (snapshots late or lost past the delay) is bridged by
//!   extrapolating from the newest state, along its velocity and the
//!   angles' and phase's last rates, for at most
//!   [`InterpConfig::max_extrapolation`]; after that the actor is held
//!   where the extrapolation stopped until data comes.
//! - **An actor that left relevance** (absent from a snapshot after it was
//!   present) stops being drawn when the render tick reaches that snapshot,
//!   and is never extrapolated past it (*its position is not kept warm*).
//!   One that enters is drawn from the render tick of its first snapshot.
//! - **A jump of the server's clock.** The stream's line is the best of a
//!   window, so a stream that falls behind it (the server stalled and
//!   dropped time, or the route's latency grew) would leave the render
//!   clock running ahead of every snapshot that comes, drawing nothing new.
//!   A snapshot newer than any before that arrives behind the render line
//!   (later than the delay covers) is never ignored; when such snapshots
//!   keep coming for [`InterpConfig::jump_confirm`], the stream has jumped:
//!   the window restarts from them and the render clock is set on the new
//!   line, back if need be (the one time it runs backwards; what it drew
//!   past the newest data was held or extrapolated, not data). A stream
//!   that jumps ahead is followed by the render clock's own slewing and
//!   snapping forward.
//! - **Time the server dropped, as it says it.** Each snapshot carries the
//!   ticks its server has dropped in all ([`crate::msg::Snapshot::dropped`],
//!   as [`crate::clock::ServerClock`] reads it). When the count rises the
//!   stream has jumped back by that much: the window restarts from that
//!   snapshot and the render clock is set on its line at once, without
//!   waiting out [`InterpConfig::jump_confirm`]; a snapshot from before the
//!   drop (a lower count), arriving late, is no sample of the line now. The
//!   run of late snapshots above stays for what the server cannot say: a
//!   route whose latency grew.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::f64::consts::TAU;
use std::time::{Duration, Instant};

use crate::clock::{BestOffset, ClockConfig, Slew, TICK};
use crate::delta::{ActorId, ActorState, View};
use crate::msg::Tick;
use crate::quant::{ANIMATION_PHASE, HEADING, POSITION, TORSO_ANGLE, VELOCITY};

/// The interpolator's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterpConfig {
    /// The server's tick.
    pub tick: Duration,
    /// The least the render tick runs behind the stream.
    pub min_delay: Duration,
    /// The most, however bad the jitter.
    pub max_delay: Duration,
    /// The quantile of the arrivals' spread the delay covers.
    pub spread_quantile: f64,
    /// How long past its newest state an actor is extrapolated.
    pub max_extrapolation: Duration,
    /// How long new snapshots must keep arriving behind the render line
    /// (and at least [`JUMP_SAMPLES`] of them) before the stream counts as
    /// having jumped back; a burst of late ones arriving together does not.
    pub jump_confirm: Duration,
    /// The window and slewing of the render clock (`window`, `max_slew`,
    /// `settle`, `snap`; the rest is the input clock's).
    pub clock: ClockConfig,
    /// **The flags whose going is a reseat** (ADR 0144): from a state with
    /// any of them to one with none, the actor is not interpolated but
    /// drawn as the earlier state until the later's tick. The layer that
    /// names the flags says which (`mercs_net` does not); none by default.
    pub reseat_flags: u8,
}

impl Default for InterpConfig {
    fn default() -> Self {
        Self {
            tick: TICK,
            min_delay: Duration::from_millis(100),
            max_delay: Duration::from_millis(300),
            spread_quantile: 0.98,
            max_extrapolation: Duration::from_millis(100),
            jump_confirm: Duration::from_millis(200),
            clock: ClockConfig::default(),
            reseat_flags: 0,
        }
    }
}

/// An actor as drawn: its state dequantised and interpolated.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub class: u16,
    /// World units.
    pub position: [f64; 3],
    /// World units a second.
    pub velocity: [f32; 3],
    /// Radians, `[0, TAU)`.
    pub heading: f32,
    pub torso_yaw: f32,
    pub torso_pitch: f32,
    /// A fraction of the cycle, `[0, 1)`.
    pub phase: f32,
    pub flags: u8,
    pub visible_damage: u16,
}

impl Pose {
    pub fn from_state(s: &ActorState) -> Self {
        Self {
            class: s.class,
            position: s.position.map(|c| POSITION.dequantise(c)),
            velocity: s.velocity.map(|c| VELOCITY.dequantise(u32::from(c)) as f32),
            heading: HEADING.dequantise(u32::from(s.heading)) as f32,
            torso_yaw: TORSO_ANGLE.dequantise(u32::from(s.torso_yaw)) as f32,
            torso_pitch: TORSO_ANGLE.dequantise(u32::from(s.torso_pitch)) as f32,
            phase: ANIMATION_PHASE.dequantise(u32::from(s.phase)) as f32,
            flags: s.flags,
            visible_damage: s.visible_damage,
        }
    }
}

/// The signed shortest step from `a` to `b` around a circle of `period`,
/// in `(-period/2, period/2]`.
pub fn short_way(a: f64, b: f64, period: f64) -> f64 {
    let d = (b - a).rem_euclid(period);
    if d > period / 2.0 { d - period } else { d }
}

fn wrap(v: f64, period: f64) -> f32 {
    v.rem_euclid(period) as f32
}

/// `a` and `b` mixed at `f` (0 is `a`), each field its own way.
pub fn interpolate(a: &Pose, b: &Pose, f: f64) -> Pose {
    interpolate_turning(a, b, f, None)
}

/// [`interpolate`], with the cyclic fields' advance from `a` to `b`
/// expected from their rates before `a` (`turned`: per field, the advance
/// those rates give over the gap). Over a long gap the short way round can
/// be the wrong way (a gait cycling 1.3 times a second covers half a cycle
/// in 400 ms); the expected advance picks the number of whole turns.
fn interpolate_turning(a: &Pose, b: &Pose, f: f64, turned: Option<[f64; 4]>) -> Pose {
    let lerp = |x: f64, y: f64| x + (y - x) * f;
    let turn = |x: f32, y: f32, p: f64, k: usize| {
        let x = f64::from(x);
        let mut d = short_way(x, f64::from(y), p);
        if let Some(e) = turned {
            d += ((e[k] - d) / p).round() * p;
        }
        wrap(x + d * f, p)
    };
    Pose {
        position: [0, 1, 2].map(|i| lerp(a.position[i], b.position[i])),
        velocity: [0, 1, 2]
            .map(|i| lerp(f64::from(a.velocity[i]), f64::from(b.velocity[i])) as f32),
        heading: turn(a.heading, b.heading, TAU, 0),
        torso_yaw: turn(a.torso_yaw, b.torso_yaw, TAU, 1),
        torso_pitch: turn(a.torso_pitch, b.torso_pitch, TAU, 2),
        phase: turn(a.phase, b.phase, 1.0, 3),
        ..*a
    }
}

/// Each cyclic field's rate a second from `before` to `a`, `gap` seconds
/// apart.
fn rates(a: &Pose, before: &Pose, gap: f64) -> [f64; 4] {
    let r = |now: f32, then: f32, p: f64| short_way(f64::from(then), f64::from(now), p) / gap;
    [
        r(a.heading, before.heading, TAU),
        r(a.torso_yaw, before.torso_yaw, TAU),
        r(a.torso_pitch, before.torso_pitch, TAU),
        r(a.phase, before.phase, 1.0),
    ]
}

/// How an actor's pose was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sampled {
    /// Between two snapshots.
    Interpolated,
    /// Past the newest, within the extrapolation limit.
    Extrapolated,
    /// Past the limit: held where the extrapolation stopped.
    Held,
}

/// One actor to draw this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drawn {
    pub id: ActorId,
    pub pose: Pose,
    pub how: Sampled,
}

/// What the interpolator has done, for the client's statistics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InterpStats {
    pub snapshots: u64,
    /// Snapshots received twice, or too old to matter.
    pub ignored: u64,
    pub interpolated: u64,
    pub extrapolated: u64,
    pub held: u64,
    /// Actors forgotten after leaving relevance.
    pub dropped: u64,
    /// Times the stream jumped back and the render clock was set on its
    /// new line.
    pub jumps: u64,
}

/// One actor's states by snapshot tick; `None` where a snapshot did not
/// have it.
type Track = BTreeMap<Tick, Option<ActorState>>;

/// Gaps between snapshot ticks this many are kept for the interval.
const GAPS: usize = 15;

/// The fewest new snapshots arriving behind the render line that make a
/// jump of the stream (with [`InterpConfig::jump_confirm`]).
pub const JUMP_SAMPLES: usize = 3;

/// Other actors, drawn a little in the past.
#[derive(Debug, Clone)]
pub struct Interpolator {
    cfg: InterpConfig,
    rate: f64,
    origin: Option<Instant>,
    arrivals: BestOffset,
    render: Slew,
    delay: f64,
    newest: Option<Tick>,
    /// The ticks the server had dropped in all, as the newest count said.
    dropped: Option<u32>,
    gaps: VecDeque<Tick>,
    /// New snapshots' arrivals (`t`, offset) behind the render line, in a
    /// row: a jump of the stream, once they last.
    behind: Vec<(f64, f64)>,
    snapshots: BTreeSet<Tick>,
    actors: HashMap<ActorId, Track>,
    stats: InterpStats,
}

impl Default for Interpolator {
    fn default() -> Self {
        Self::new(InterpConfig::default())
    }
}

impl Interpolator {
    pub fn new(cfg: InterpConfig) -> Self {
        let rate = 1.0 / cfg.tick.as_secs_f64();
        Self {
            cfg,
            rate,
            origin: None,
            arrivals: BestOffset::new(cfg.clock.window),
            render: Slew::new(rate),
            delay: cfg.min_delay.as_secs_f64(),
            newest: None,
            dropped: None,
            gaps: VecDeque::new(),
            behind: Vec::new(),
            snapshots: BTreeSet::new(),
            actors: HashMap::new(),
            stats: InterpStats::default(),
        }
    }

    pub fn stats(&self) -> InterpStats {
        self.stats
    }

    /// How far the render tick runs behind the stream.
    pub fn delay(&self) -> Duration {
        Duration::from_secs_f64(self.delay)
    }

    /// Actors held (drawn or waiting to be).
    pub fn actors(&self) -> usize {
        self.actors.len()
    }

    fn secs(&self, now: Instant) -> f64 {
        self.origin
            .map_or(0.0, |o| now.saturating_duration_since(o).as_secs_f64())
    }

    /// The tick drawn at `now`; never decreases as `now` advances, but at a
    /// jump of the stream back (counted in [`InterpStats::jumps`]). `None`
    /// before the first snapshot.
    pub fn render_tick(&self, now: Instant) -> Option<f64> {
        self.render
            .started()
            .then(|| self.render.value(self.secs(now)).max(0.0))
    }

    /// The snapshots' interval in ticks: the median gap between ticks that
    /// arrived in order (a lost one makes one gap double, not the median).
    fn interval(&self) -> f64 {
        if self.gaps.is_empty() {
            return 6.0;
        }
        let mut g: Vec<Tick> = self.gaps.iter().copied().collect();
        g.sort_unstable();
        f64::from(g[g.len() / 2])
    }

    /// A snapshot stamped `tick` holding `view` arrived at `now`, its
    /// server having dropped `dropped` ticks in all by then
    /// ([`crate::msg::Snapshot::dropped`]).
    pub fn push(&mut self, now: Instant, tick: Tick, dropped: u32, view: &View) {
        let origin = *self.origin.get_or_insert(now);
        let t = now.saturating_duration_since(origin).as_secs_f64();
        let offset = f64::from(tick) - t * self.rate;
        // A snapshot newer than any is never too old: if the render clock
        // has passed it, the stream has fallen behind the render line.
        let newer = self.newest.is_none_or(|n| tick > n);
        let too_old = !newer
            && self
                .render_tick(now)
                .is_some_and(|r| f64::from(tick) < r - 2.0 * self.interval());
        if self.snapshots.contains(&tick) || too_old {
            self.stats.ignored += 1;
            return;
        }
        self.stats.snapshots += 1;
        // The server says it dropped time: the stream has jumped back, and
        // this snapshot is the first on its new line. One from before the
        // drop is data for its tick, but no sample of the line.
        let said_drop = self.dropped.is_some_and(|d| dropped > d);
        let before_drop = self.dropped.is_some_and(|d| dropped < d);
        if !before_drop {
            self.dropped = Some(dropped);
        }
        if said_drop {
            self.arrivals = BestOffset::new(self.cfg.clock.window);
            self.behind.clear();
            self.render = Slew::new(self.rate);
            self.stats.jumps += 1;
        }
        let behind_line = self.render.started()
            && self
                .arrivals
                .best()
                .is_some_and(|b| offset < b - self.delay * self.rate);
        // A run of new snapshots behind the line is held out of the window
        // (so it cannot widen the delay that would hide it) until it either
        // lasts, a jump, or ends, a burst of late ones, whose arrivals then
        // count as any others.
        let mut jumped = false;
        let late_run = newer && behind_line && !before_drop;
        if late_run {
            self.behind.push((t, offset));
            jumped = self.behind.len() >= JUMP_SAMPLES
                && t - self.behind[0].0 >= self.cfg.jump_confirm.as_secs_f64();
        } else if newer && !before_drop {
            for (s, o) in self.behind.drain(..) {
                self.arrivals.push(s, o);
            }
        }
        if jumped {
            // The stream has jumped back: its window starts again from the
            // arrivals behind the old line, and the render clock is set on
            // the new one below.
            self.arrivals = BestOffset::new(self.cfg.clock.window);
            for &(s, o) in &self.behind {
                self.arrivals.push(s, o);
            }
            self.behind.clear();
            self.render = Slew::new(self.rate);
            self.stats.jumps += 1;
        } else if !late_run && !before_drop {
            self.arrivals.push(t, offset);
        }
        match self.newest {
            Some(n) if tick > n => {
                self.gaps.push_back(tick - n);
                if self.gaps.len() > GAPS {
                    self.gaps.pop_front();
                }
                self.newest = Some(tick);
            }
            Some(_) => {}
            None => self.newest = Some(tick),
        }
        self.snapshots.insert(tick);
        for (&id, state) in view {
            self.actors
                .entry(id)
                .or_default()
                .insert(tick, Some(*state));
        }
        for (id, track) in &mut self.actors {
            if !view.contains_key(id) && track.range(..tick).next().is_some() {
                track.insert(tick, None);
            }
        }
        let spread = self.arrivals.spread(self.cfg.spread_quantile) / self.rate;
        let wanted = 2.0 * self.interval() / self.rate + spread;
        self.delay = wanted.clamp(
            self.cfg.min_delay.as_secs_f64(),
            self.cfg.max_delay.as_secs_f64(),
        );
        let best = self.arrivals.best().unwrap_or(0.0);
        self.render
            .retarget(t, best - self.delay * self.rate, &self.cfg.clock);
    }

    /// Every actor to draw at `now`, in id order, and forget what the
    /// render tick has passed.
    pub fn sample(&mut self, now: Instant) -> Vec<Drawn> {
        let Some(r) = self.render_tick(now) else {
            return Vec::new();
        };
        let max_ext = self.cfg.max_extrapolation.as_secs_f64();
        let interval = self.interval();
        let mut out = Vec::new();
        let mut gone = Vec::new();
        // What the render clock has passed is forgotten, but never what
        // lies within the longest delay of the newest snapshot: if the
        // stream jumps back, the render clock is set there again.
        let reach = self.cfg.max_delay.as_secs_f64() * self.rate + 2.0 * interval;
        let forget_at = r.min(self.newest.map_or(r, |n| f64::from(n) - reach));
        let at = r.floor() as Tick;
        let forget_before = forget_at.max(0.0).floor() as Tick;
        for (&id, track) in &mut self.actors {
            // Forget all but the newest entry at or before that tick.
            if let Some((&a, _)) = track.range(..=forget_before).next_back() {
                let older: Vec<Tick> = track.range(..a).map(|(&k, _)| k).collect();
                // Keep one more for the extrapolation's rates.
                for k in older.iter().rev().skip(1) {
                    track.remove(k);
                }
            }
            let a = track.range(..=at).next_back().map(|(&k, v)| (k, *v));
            let Some((ta, sa)) = a else {
                continue; // not yet in view at the render tick
            };
            let Some(sa) = sa else {
                // Left relevance at or before the render tick.
                if track.range(ta..).all(|(_, v)| v.is_none()) {
                    gone.push(id);
                }
                continue;
            };
            let b = track.range(ta + 1..).next().map(|(&k, v)| (k, *v));
            let pa = Pose::from_state(&sa);
            // The state before `a`, close enough to give rates.
            let rate = track
                .range(..ta)
                .next_back()
                .and_then(|(&k, v)| v.map(|s| (k, s)))
                .filter(|&(k, _)| f64::from(ta - k) <= 3.0 * interval)
                .map(|(k, s)| rates(&pa, &Pose::from_state(&s), f64::from(ta - k) / self.rate));
            let reseat = self.cfg.reseat_flags;
            let drawn = match b {
                // A reseat: the earlier state, held to the later's tick.
                Some((_, Some(sb))) if sa.flags & reseat != 0 && sb.flags & reseat == 0 => Drawn {
                    id,
                    pose: pa,
                    how: Sampled::Interpolated,
                },
                Some((tb, Some(sb))) => {
                    let span = f64::from(tb - ta);
                    let f = (r - f64::from(ta)) / span;
                    let turned = rate
                        .filter(|_| span > 2.0 * interval)
                        .map(|w| w.map(|w| w * span / self.rate));
                    Drawn {
                        id,
                        pose: interpolate_turning(
                            &pa,
                            &Pose::from_state(&sb),
                            f.clamp(0.0, 1.0),
                            turned,
                        ),
                        how: Sampled::Interpolated,
                    }
                }
                // No newer state (or it leaves at the next): run on from
                // the newest.
                _ => {
                    let dt = (r - f64::from(ta)) / self.rate;
                    let held = dt > max_ext;
                    Drawn {
                        id,
                        pose: extrapolate(&pa, rate, dt.min(max_ext)),
                        how: if held {
                            Sampled::Held
                        } else {
                            Sampled::Extrapolated
                        },
                    }
                }
            };
            out.push(drawn);
        }
        for id in gone {
            self.actors.remove(&id);
            self.stats.dropped += 1;
        }
        for d in &out {
            match d.how {
                Sampled::Interpolated => self.stats.interpolated += 1,
                Sampled::Extrapolated => self.stats.extrapolated += 1,
                Sampled::Held => self.stats.held += 1,
            }
        }
        // Snapshot ticks older than anything kept are no longer needed to
        // tell a duplicate.
        let keep = (forget_at - 4.0 * interval).max(0.0) as Tick;
        self.snapshots = self.snapshots.split_off(&keep);
        out.sort_by_key(|d| d.id);
        out
    }
}

/// `a` run on for `dt` seconds: along its velocity, and its angles and
/// phase at `rates` a second (from [`rates`]), if known.
fn extrapolate(a: &Pose, rates: Option<[f64; 4]>, dt: f64) -> Pose {
    let mut p = *a;
    for i in 0..3 {
        p.position[i] += f64::from(a.velocity[i]) * dt;
    }
    if let Some(w) = rates {
        let run = |now: f32, w: f64, period: f64| wrap(f64::from(now) + w * dt, period);
        p.heading = run(a.heading, w[0], TAU);
        p.torso_yaw = run(a.torso_yaw, w[1], TAU);
        p.torso_pitch = run(a.torso_pitch, w[2], TAU);
        p.phase = run(a.phase, w[3], 1.0);
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conditioner::{Conditioner, LinkSpec};
    use crate::quant::quantise_position;

    #[test]
    fn angles_and_phase_take_the_short_way_round() {
        let deg = |d: f64| d.to_radians();
        let a = Pose {
            class: 1,
            position: [0.0; 3],
            velocity: [0.0; 3],
            heading: deg(350.0) as f32,
            torso_yaw: deg(10.0) as f32,
            torso_pitch: deg(355.0) as f32,
            phase: 0.9,
            flags: 1,
            visible_damage: 0,
        };
        let b = Pose {
            heading: deg(10.0) as f32,
            torso_yaw: deg(350.0) as f32,
            torso_pitch: deg(5.0) as f32,
            phase: 0.1,
            flags: 2,
            position: [100.0, -50.0, 8.0],
            ..a
        };
        let m = interpolate(&a, &b, 0.5);
        let near = |x: f32, y: f64, p: f64| short_way(f64::from(x), y, p).abs() < 1e-5;
        assert!(near(m.heading, 0.0, TAU), "{}", m.heading);
        assert!(near(m.torso_yaw, 0.0, TAU), "{}", m.torso_yaw);
        assert!(near(m.torso_pitch, 0.0, TAU));
        assert!(near(m.phase, 0.0, 1.0), "{}", m.phase);
        assert_eq!(m.position, [50.0, -25.0, 4.0]);
        assert_eq!(m.flags, 1, "discrete fields step at the next snapshot");
        let q = interpolate(&a, &b, 0.25);
        assert!(near(q.heading, deg(355.0), TAU));
    }

    // ------------------------------------------------ through the link

    /// What the server knows of an actor at a (fractional) tick.
    #[derive(Clone, Copy)]
    enum Motion {
        /// Circling at `radius` and `speed` (units a second), facing along
        /// the circle (the heading wraps), the torso swinging across zero,
        /// the gait cycling at 1.3 a second.
        Circle {
            radius: f64,
            speed: f64,
        },
        Still,
        /// Walking along x.
        Line {
            speed: f64,
        },
    }

    fn truth(m: Motion, tick: f64) -> Pose {
        let s = tick * TICK.as_secs_f64();
        let swing = 0.4 * (s * 1.7).sin();
        let mut p = Pose {
            class: 3,
            position: [0.0, 0.0, 120.0],
            velocity: [0.0; 3],
            heading: 0.0,
            torso_yaw: wrap(swing, TAU),
            torso_pitch: wrap(0.1 * (s * 0.9).cos(), TAU),
            phase: wrap(s * 1.3, 1.0),
            flags: 0,
            visible_damage: 0,
        };
        match m {
            Motion::Circle { radius, speed } => {
                let w = speed / radius;
                let a = s * w;
                p.position = [radius * a.cos(), radius * a.sin(), 120.0];
                p.velocity = [(-speed * a.sin()) as f32, (speed * a.cos()) as f32, 0.0];
                p.heading = wrap(a + TAU / 4.0, TAU);
            }
            Motion::Still => {
                p.position = [-4000.0, 2500.0, 0.0];
                p.torso_yaw = 0.0;
                p.torso_pitch = 0.0;
                p.phase = 0.0;
            }
            Motion::Line { speed } => {
                p.position = [-20_000.0 + speed * s, 900.0, 40.0];
                p.velocity = [speed as f32, 0.0, 0.0];
                p.heading = 0.0;
            }
        }
        p
    }

    fn state(p: &Pose) -> ActorState {
        let pos = p.position.map(|v| v as f32);
        ActorState {
            class: p.class,
            position: quantise_position(pos),
            velocity: p.velocity.map(|v| VELOCITY.quantise(f64::from(v)) as u16),
            heading: HEADING.quantise(f64::from(p.heading)) as u16,
            torso_yaw: TORSO_ANGLE.quantise(f64::from(p.torso_yaw)) as u16,
            torso_pitch: TORSO_ANGLE.quantise(f64::from(p.torso_pitch)) as u16,
            phase: ANIMATION_PHASE.quantise(f64::from(p.phase)) as u8,
            flags: p.flags,
            visible_damage: p.visible_damage,
        }
    }

    #[derive(Debug, Default)]
    struct Errors {
        position: f64,
        angle: f64,
        phase: f64,
        frames: u64,
        interpolated: u64,
        extrapolated: u64,
        held: u64,
        delay_ms: (f64, f64),
    }

    impl Errors {
        fn add(&mut self, d: &Drawn, want: &Pose) {
            let e = (0..3)
                .map(|i| (d.pose.position[i] - want.position[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            let ang = |x: f32, y: f32| short_way(f64::from(x), f64::from(y), TAU).abs();
            self.position = self.position.max(e);
            self.angle = self
                .angle
                .max(ang(d.pose.heading, want.heading))
                .max(ang(d.pose.torso_yaw, want.torso_yaw))
                .max(ang(d.pose.torso_pitch, want.torso_pitch));
            self.phase = self
                .phase
                .max(short_way(f64::from(d.pose.phase), f64::from(want.phase), 1.0).abs());
        }
    }

    type Actors = Vec<(ActorId, Motion)>;

    /// The server sends a snapshot every sixth tick through a conditioned
    /// link for `secs`; the client draws every millisecond after two
    /// seconds and compares with the truth at the render tick. `present`
    /// says whether an actor is in the snapshot of a tick; `outage` drops
    /// every snapshot sent in a span of seconds.
    fn fly(
        spec: &str,
        seed: u64,
        secs: f64,
        actors: &Actors,
        present: &dyn Fn(ActorId, Tick) -> bool,
        outage: Option<(f64, f64)>,
        check: impl FnMut(f64, &[Drawn], &Interpolator),
    ) -> Errors {
        fly_clocked(
            spec,
            seed,
            secs,
            actors,
            present,
            outage,
            &|t| (t, 0),
            check,
        )
    }

    /// [`fly`], the server's clock reading `server(t).0` seconds at `t`,
    /// having dropped `server(t).1` ticks: it sends every snapshot up to
    /// that reading. The render tick may run
    /// backwards only at a jump the interpolator counts.
    #[allow(clippy::too_many_arguments)]
    fn fly_clocked(
        spec: &str,
        seed: u64,
        secs: f64,
        actors: &Actors,
        present: &dyn Fn(ActorId, Tick) -> bool,
        outage: Option<(f64, f64)>,
        server: &dyn Fn(f64) -> (f64, u32),
        mut check: impl FnMut(f64, &[Drawn], &Interpolator),
    ) -> Errors {
        let mut link: LinkSpec = spec.parse().unwrap();
        link.seed = seed;
        let mut down: Conditioner<(Tick, u32, View)> = Conditioner::new(link);
        let mut interp = Interpolator::default();
        let start = Instant::now();
        let epoch = 777.25;
        let tick_s = TICK.as_secs_f64();
        let tick_at = |t: f64| (t + epoch) / tick_s;
        let mut next = tick_at(0.0).ceil() as Tick;
        let mut errors = Errors {
            delay_ms: (f64::MAX, 0.0),
            ..Default::default()
        };
        let mut prev_r = 0.0f64;
        let mut prev_jumps = 0u64;
        let mut ms = 0u64;
        while (ms as f64) < secs * 1000.0 {
            ms += 1;
            let t = ms as f64 / 1000.0;
            let now = start + Duration::from_millis(ms);
            let (clock, dropped) = server(t);
            while f64::from(next) <= tick_at(clock) {
                let in_outage = outage.is_some_and(|(a, b)| t >= a && t < b);
                if !in_outage {
                    let view: View = actors
                        .iter()
                        .filter(|&&(id, _)| present(id, next))
                        .map(|&(id, m)| (id, state(&truth(m, f64::from(next)))))
                        .collect();
                    down.push(now, (next, dropped, view));
                }
                next += 6;
            }
            while let Some((tick, dropped, view)) = down.pop_due(now) {
                interp.push(now, tick, dropped, &view);
            }
            let drawn = interp.sample(now);
            let Some(r) = interp.render_tick(now) else {
                continue;
            };
            let jumps = interp.stats().jumps;
            assert!(
                r >= prev_r || jumps > prev_jumps,
                "the render tick ran backwards at {t}"
            );
            prev_r = r;
            prev_jumps = jumps;
            if t < 2.0 {
                continue;
            }
            let delay = interp.delay().as_secs_f64() * 1e3;
            errors.delay_ms = (errors.delay_ms.0.min(delay), errors.delay_ms.1.max(delay));
            check(r, &drawn, &interp);
            for d in &drawn {
                errors.frames += 1;
                match d.how {
                    Sampled::Interpolated => errors.interpolated += 1,
                    Sampled::Extrapolated => errors.extrapolated += 1,
                    Sampled::Held => errors.held += 1,
                }
                if d.how == Sampled::Interpolated {
                    let m = actors.iter().find(|a| a.0 == d.id).unwrap().1;
                    errors.add(d, &truth(m, r));
                }
            }
        }
        errors
    }

    fn three() -> Actors {
        vec![
            (
                1,
                Motion::Circle {
                    radius: 3000.0,
                    speed: 1500.0,
                },
            ),
            (2, Motion::Still),
            (3, Motion::Line { speed: 2500.0 }),
        ]
    }

    const BAD: &str = "latency=75ms,jitter=20ms,loss=2%,reorder=1%";

    #[test]
    fn others_are_drawn_smoothly_about_100_ms_behind_through_a_bad_link() {
        for seed in [1, 2, 3] {
            let e = fly(BAD, seed, 20.0, &three(), &|_, _| true, None, |_, d, _| {
                assert_eq!(d.len(), 3, "every actor drawn");
            });
            eprintln!("seed {seed}: {e:?}");
            // Quantisation is a unit a step and half a step of an angle;
            // the chord of a circle's 33 ms is a tenth of a unit.
            assert!(e.position < 2.5, "seed {seed}: {e:?}");
            assert!(e.angle < 0.01, "seed {seed}: {e:?}");
            assert!(e.phase < 0.01, "seed {seed}: {e:?}");
            assert!(
                e.interpolated as f64 >= 0.995 * e.frames as f64,
                "seed {seed}: {e:?}"
            );
            assert!(
                e.delay_ms.0 >= 100.0 && e.delay_ms.1 <= 140.0,
                "seed {seed}: {e:?}"
            );
        }
    }

    #[test]
    fn the_delay_is_100_ms_on_a_clear_link_and_grows_with_jitter() {
        let clear = fly("", 1, 8.0, &three(), &|_, _| true, None, |_, _, _| {});
        eprintln!("clear: {clear:?}");
        assert!((clear.delay_ms.0 - 100.0).abs() < 1e-6 && (clear.delay_ms.1 - 100.0).abs() < 1e-6);
        assert_eq!(clear.interpolated, clear.frames);
        let rough = fly(
            "latency=60ms,jitter=60ms,loss=2%",
            5,
            15.0,
            &three(),
            &|_, _| true,
            None,
            |_, _, _| {},
        );
        eprintln!("rough: {rough:?}");
        assert!(rough.delay_ms.0 > 150.0, "{rough:?}");
        assert!(
            rough.interpolated as f64 >= 0.99 * rough.frames as f64,
            "{rough:?}"
        );
        assert!(rough.position < 2.5 && rough.angle < 0.01, "{rough:?}");
    }

    #[test]
    fn a_gap_is_bridged_by_brief_extrapolation_and_then_held() {
        let actors = vec![(3, Motion::Line { speed: 2500.0 })];
        let mut worst_ext: f64 = 0.0;
        let mut held_at: Option<f64> = None;
        let e = fly(
            "latency=40ms",
            1,
            8.0,
            &actors,
            &|_, _| true,
            Some((4.0, 4.4)),
            |r, d, _| {
                let d = d[0];
                let want = truth(Motion::Line { speed: 2500.0 }, r);
                match d.how {
                    Sampled::Extrapolated => {
                        worst_ext = worst_ext.max((d.pose.position[0] - want.position[0]).abs());
                    }
                    Sampled::Held => {
                        // Held where the extrapolation stopped.
                        let x = d.pose.position[0];
                        assert!(held_at.is_none_or(|h| (h - x).abs() < 1e-9));
                        held_at = Some(x);
                    }
                    Sampled::Interpolated => {}
                }
            },
        );
        eprintln!("{e:?}, worst extrapolated {worst_ext}");
        // 400 ms without data: about 300 of it past the delay, the first
        // 100 extrapolated, the rest held, then back to interpolating.
        assert!((90..=110).contains(&e.extrapolated), "{e:?}");
        assert!((150..=260).contains(&e.held), "{e:?}");
        assert!(
            worst_ext < 3.0,
            "a straight walk extrapolates exactly: {worst_ext}"
        );
        assert!(e.position < 2.5, "{e:?}");
        // Across the 400 ms the gait went 0.52 of a cycle: the long way
        // round, which the rate before the gap tells.
        assert!(e.phase < 0.01, "{e:?}");
    }

    #[test]
    fn an_actor_leaving_relevance_is_dropped_and_one_entering_is_drawn_from_its_first_snapshot() {
        // Snapshot ticks: the first a snapshot without 3, and with 4.
        let tick_s = TICK.as_secs_f64();
        let first = (777.25 / tick_s).ceil() as Tick;
        let at = |secs: f64| first + 6 * ((secs / tick_s) as Tick / 6);
        let (leave, enter) = (at(4.0), at(6.0));
        let present = move |id: ActorId, tick: Tick| match id {
            3 => tick < leave,
            4 => tick >= enter,
            _ => true,
        };
        let mut actors = three();
        actors.push((4, Motion::Still));
        let mut seen_after_leave = 0u64;
        let mut seen_before_enter = 0u64;
        let mut extrapolated_3 = 0u64;
        let mut forgotten = false;
        let e = fly(BAD, 9, 9.0, &actors, &present, None, |r, d, i| {
            // Once the render tick is past 3's leaving, it is forgotten;
            // 4 is held only once its first snapshot has come.
            if r > f64::from(leave) + 12.0 && r < f64::from(enter) - 40.0 {
                assert_eq!(i.actors(), 2);
                forgotten = true;
            }
            for x in d {
                if x.id == 3 && r >= f64::from(leave) {
                    seen_after_leave += 1;
                }
                if x.id == 3 && x.how != Sampled::Interpolated {
                    // Only between its last snapshot and the first without
                    // it, while it is still in relevance.
                    assert!(r < f64::from(leave));
                    extrapolated_3 += 1;
                }
                if x.id == 4 && r < f64::from(enter) {
                    seen_before_enter += 1;
                }
            }
        });
        eprintln!("{e:?}");
        assert!(forgotten);
        assert_eq!(seen_after_leave, 0);
        assert_eq!(seen_before_enter, 0);
        assert!(
            extrapolated_3 <= 40,
            "at most one interval: {extrapolated_3}"
        );
        assert!(e.interpolated as f64 >= 0.995 * e.frames as f64, "{e:?}");
    }

    #[test]
    fn duplicates_are_ignored_and_a_late_snapshot_is_slotted_in() {
        let mut i = Interpolator::default();
        let t0 = Instant::now();
        let view = |x: f64| -> View {
            let mut p = truth(Motion::Still, 0.0);
            p.position[0] = x;
            [(7, state(&p))].into_iter().collect()
        };
        i.push(t0, 1000, 0, &view(0.0));
        i.push(t0 + Duration::from_millis(66), 1012, 0, &view(120.0));
        i.push(t0 + Duration::from_millis(67), 1012, 0, &view(120.0));
        // 1006 arrives after 1012.
        i.push(t0 + Duration::from_millis(70), 1006, 0, &view(10.0));
        assert_eq!(i.stats().ignored, 1);
        assert_eq!(i.stats().snapshots, 3);
        // Draw at tick 1003, halfway to the late one.
        let mut now = t0 + Duration::from_millis(70);
        while i.render_tick(now).unwrap() < 1003.0 {
            now += Duration::from_micros(100);
        }
        let d = i.sample(now);
        let x = d[0].pose.position[0];
        let f = (i.render_tick(now).unwrap() - 1000.0) / 6.0;
        assert!((x - 10.0 * f).abs() < 1.0, "{x} at {f}");
    }

    /// **A reseat is held, not slid** (ADR 0144): a wreck at 0 (flag 8)
    /// seated again whole at 5,500 is drawn at 0 and dead until the
    /// reseat's tick, then at 5,500 and alive; a death (the flag coming) is
    /// interpolated as ever. Without the reseat flags the control slides.
    #[test]
    fn a_reseat_is_drawn_at_its_tick_not_slid_to() {
        let view = |x: f64, flags: u8| -> View {
            let mut p = truth(Motion::Still, 0.0);
            p.position[0] = x;
            p.flags = flags;
            [(7, state(&p))].into_iter().collect()
        };
        let draw = |reseat_flags: u8, first: u8, second: u8| -> Vec<(f64, u8)> {
            let mut i = Interpolator::new(InterpConfig {
                reseat_flags,
                ..InterpConfig::default()
            });
            let t0 = Instant::now();
            i.push(t0, 1000, 0, &view(0.0, first));
            i.push(
                t0 + Duration::from_millis(33),
                1006,
                0,
                &view(5500.0, second),
            );
            i.push(
                t0 + Duration::from_millis(66),
                1012,
                0,
                &view(5500.0, second),
            );
            let mut now = t0 + Duration::from_millis(66);
            let mut drawn = Vec::new();
            loop {
                let r = i.render_tick(now).unwrap();
                if r >= 1008.0 {
                    break;
                }
                if r >= 1000.0 {
                    let d = i.sample(now);
                    drawn.push((d[0].pose.position[0], d[0].pose.flags));
                }
                now += Duration::from_millis(1);
            }
            drawn
        };
        let held = draw(8, 8, 0);
        assert!(held.len() > 20, "{}", held.len());
        for &(x, flags) in &held {
            let at_wreck = x.abs() < 1.0 && flags == 8;
            let seated = (x - 5500.0).abs() < 1.0 && flags == 0;
            assert!(at_wreck || seated, "drawn at {x} with flags {flags}");
        }
        assert!(held.iter().any(|&(x, _)| x.abs() < 1.0));
        assert!(held.iter().any(|&(x, _)| (x - 5500.0).abs() < 1.0));
        // The control: no reseat flags, the wreck slides there still dead.
        let slid = draw(0, 8, 0);
        assert!(
            slid.iter()
                .any(|&(x, flags)| x > 1000.0 && x < 4500.0 && flags == 8),
            "{slid:?}"
        );
        // A death is interpolated as before.
        let died = draw(8, 0, 8);
        assert!(
            died.iter().any(|&(x, _)| x > 1000.0 && x < 4500.0),
            "{died:?}"
        );
    }

    /// The server's clock at `t` when it stalls at `at` for `stall` seconds
    /// and then goes on `jump` seconds off its old line (negative: time
    /// dropped), and the ticks it says it dropped (none when not `told`:
    /// the guess from arrivals alone).
    fn stalled(at: f64, stall: f64, jump: f64, told: bool) -> impl Fn(f64) -> (f64, u32) {
        let dropped = if told {
            (-jump / TICK.as_secs_f64()).round().max(0.0) as u32
        } else {
            0
        };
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

    #[test]
    fn the_render_clock_follows_the_stream_again_after_the_server_drops_time() {
        // The server2 lane's run: the host stalls 1.25 s and drops a second;
        // the stream comes back a second behind the render line. Before the
        // fix every later snapshot was ignored and the picture held. Also a
        // small drop, a long one, and jumps ahead. Each with the drop told
        // in the snapshots (`Snapshot::dropped`) and guessed from arrivals
        // (a count that never rises).
        let cases: [(&str, f64, f64); 6] = [
            ("drops a second", 1.25, -1.0),
            ("drops 150 ms", 0.4, -0.15),
            ("drops 3 s", 3.25, -3.0),
            ("stalls and catches up", 0.6, 0.0),
            ("jumps a second ahead", 0.0, 1.0),
            ("jumps 150 ms ahead", 0.0, 0.15),
        ];
        for (spec, told) in [
            ("", false),
            ("", true),
            ("latency=75ms,jitter=10ms,loss=2%", false),
            ("latency=75ms,jitter=10ms,loss=2%", true),
        ] {
            for (name, stall, jump) in cases {
                let at = 4.0;
                let resume = at + stall;
                let server = stalled(at, stall, jump, told);
                let mut calls = 0u64;
                // The last frame not every actor was interpolated, and the
                // render tick's worst lag behind the truth after it.
                let mut last_bad = resume;
                let mut after = Errors::default();
                let e = fly_clocked(
                    spec,
                    7,
                    resume + 6.0,
                    &three(),
                    &|_, _| true,
                    None,
                    &server,
                    |r, d, _| {
                        let t = 2.0 + calls as f64 / 1000.0;
                        calls += 1;
                        if d.len() != 3 || d.iter().any(|x| x.how != Sampled::Interpolated) {
                            last_bad = t;
                        }
                        if t >= resume + 1.0 {
                            for x in d {
                                after.frames += 1;
                                if x.how == Sampled::Interpolated {
                                    after.interpolated += 1;
                                    let m = three().iter().find(|a| a.0 == x.id).unwrap().1;
                                    after.add(x, &truth(m, r));
                                }
                            }
                        }
                    },
                );
                let label = format!(
                    "{name} on '{spec}', {}",
                    if told { "told" } else { "guessed" }
                );
                eprintln!(
                    "{label}: back {:.3} s after it resumed, {e:?}",
                    last_bad - resume
                );
                // Drawn from data again within half a second of the stream
                // resuming (a lost snapshot on the conditioned link is the
                // delay's to cover); when the server says it dropped time,
                // as soon as its first snapshot after arrives (the guess
                // waits out `jump_confirm`: 0.20 s clear, 0.30 s
                // conditioned, when written).
                assert!(after.interpolated == after.frames, "{label}: {after:?}");
                let within = if told { 0.15 } else { 0.5 };
                assert!(
                    last_bad - resume < within,
                    "{label}: {:.3} s",
                    last_bad - resume
                );
                assert!(
                    after.position < 2.5 && after.angle < 0.01,
                    "{label}: {after:?}"
                );
            }
        }
    }
}
