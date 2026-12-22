//! **A render scale that follows the GPU** (the Mali lane's second session,
//! 2026-11-30; `MERCS_RENDER_SCALE_DYNAMIC`): the scene drawn at the render
//! scale the frame asks for while the GPU holds its budget, and a step
//! smaller, down to a floor, while it cannot; back up a step once the frame
//! would fit again. The particles' Dynamic resolution's idea
//! ([`super::plumes_dynamic`]) put to the whole scene: a fight that cannot
//! hold the display is drawn a little softer rather than slower, and a
//! quiet flight at the scale it was asked for.
//!
//! **What it judges by** is what Dynamic judges by: the GPU's own time for
//! the frame, its busy time by the timers at the frame's submissions'
//! edges, never the frame's interval. Where no timer runs it stays at the
//! scale asked for.
//!
//! **When it steps** ([`Rule::decide`]):
//! - down a [`STEP`], never under the floor, when over the last
//!   [`OVER_FOR`] at this scale at least [`OVER_SHARE`] of the timed frames
//!   (and [`MIN_FRAMES`] of them) took the GPU longer than the budget, and
//!   [`HOLD_DOWN`] has passed since it last stepped;
//! - up a step, never over the scale asked for, when over the last
//!   [`FIT_FOR`] at this scale at least [`FIT_SHARE`] of the timed frames'
//!   estimated cost a step up fits within [`FIT_MARGIN`] of the budget, and
//!   [`HOLD_UP`] has passed since it last stepped.
//!
//! A frame's estimated cost a step up is its time with [`PIXEL_SHARE`] of
//! it scaled by the pixels' ratio: the scene's passes follow their pixels,
//! the shadow maps, the vertex work and the frame's tail do not, and the
//! scale-up is a pass of its own. On the owner's phone a third of the
//! frame follows them (his recorded flight: 12.5 ms at 90 % against 13.3
//! at the whole, 16.2 at 80 % against 19.3 in the fight); the share is set
//! above that, so it stays a step down a little longer than it need rather
//! than step up into a scale that cannot hold and come straight back.
//!
//! **Nothing in a flight's first [`START_GRACE`]**: its first second's
//! frames run long while the maps settle, and stepped it down for the whole
//! quiet flight after.
//!
//! **Android's default, at a floor of [`DEFAULT_FLOOR`]** (the owner's word
//! on the stills and the phone's figures, 2026-11-30): his recorded flight's
//! fight ran 62.7 frames a second against 47.7 (58.7 against 47.9 at the cap
//! of 60), resting at 70 %, its quiet seconds at the whole as before; a
//! staged heavy fight 55 against 42, reaching 67 %. **Windows' and Linux's
//! too** (the owner's word, 2026-12-23): on a GTX 960 at 1920 x 1080 the
//! staged heavy fight's GPU time fell from 35.0 ms to 22.6, and the frames
//! over 16.7 ms in a city flight from 13 % to 4 %; a card that holds the
//! budget draws at the scale asked for. macOS keeps it off.
//!
//! **The Display tab's *Dynamic scale*** (the Mali lane's third session;
//! the owner's wording, 2026-12-01) chooses the floor or OFF at once
//! ([`set_machine`]), under the render scale it never draws above;
//! [`LEVER`] over it.

use std::collections::VecDeque;
use std::time::Duration;

/// The lever: the floor, percent (`80`, or `80%`), or `off`; unset, the
/// platform's ([`DEFAULT_FLOOR`], none on macOS).
pub const LEVER: &str = "MERCS_RENDER_SCALE_DYNAMIC";
/// The floor with the lever unset, percent: Android's, and Windows' and
/// Linux's since 2026-12-23. None on macOS.
pub const DEFAULT_FLOOR: u8 = 67;
/// Every timed frame's sample printed, for a threshold's evidence.
pub const TRACE_LEVER: &str = "MERCS_RENDER_SCALE_DYNAMIC_TRACE";

/// A step, percent of each side.
pub const STEP: u8 = 10;
/// How long the frames at a scale must be over the budget.
pub const OVER_FOR: Duration = Duration::from_millis(500);
/// The share of them that must be over.
pub const OVER_SHARE: f64 = 0.75;
/// The fewest timed frames either window judges by.
pub const MIN_FRAMES: usize = 6;
/// How long the frames at a scale must fit a step up.
pub const FIT_FOR: Duration = Duration::from_secs(3);
/// The share of them whose estimated cost a step up must fit.
pub const FIT_SHARE: f64 = 0.9;
/// The margin: that estimated cost within this share of the budget.
pub const FIT_MARGIN: f64 = 0.85;
/// The least time at a scale before it steps down again.
pub const HOLD_DOWN: Duration = Duration::from_secs(1);
/// The least time at a scale before it steps up.
pub const HOLD_UP: Duration = Duration::from_secs(4);
/// The share of a frame's GPU time taken to follow its pixels, at most.
pub const PIXEL_SHARE: f64 = 0.45;
/// How long from its first frame before it steps at all.
pub const START_GRACE: Duration = Duration::from_secs(3);

/// The lever's floor: a percent inside the render scale's range and under
/// the whole; `off` or anything else, none; unset, the platform's.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn floor_of(word: Option<&str>) -> Option<u8> {
    let (least, _) = super::scene_scale::RANGE;
    let Some(word) = word else {
        return (!cfg!(target_os = "macos")).then_some(DEFAULT_FLOOR);
    };
    word.trim()
        .trim_end_matches('%')
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v >= f32::from(least) && *v < 100.0)
        .map(|v| v.round() as u8)
}

/// **The page's floor** (the Display tab's *Dynamic scale*, the Mali lane's
/// third session), handed over by `graphics_settings` at an interactive
/// start and at each change: 0 before it is, [`MACHINE_OFF`] for OFF, else
/// the floor. It takes effect at the next frame.
static MACHINE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
const MACHINE_OFF: u8 = 1;

/// The page's floor, `None` for OFF.
pub fn set_machine(floor: Option<u8>) {
    MACHINE.store(
        floor.map_or(MACHINE_OFF, |f| f.max(MACHINE_OFF + 1)),
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// [`LEVER`]'s word, read once: `None` unset, else its floor or none.
fn lever() -> Option<Option<u8>> {
    static READ: std::sync::OnceLock<Option<Option<u8>>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| std::env::var(LEVER).ok().map(|w| floor_of(Some(&w))))
}

/// **The floor in force**: [`LEVER`]'s, else the page's, else the
/// platform's ([`floor_of`] unset).
#[must_use]
pub fn floor() -> Option<u8> {
    floor_in_force(lever(), MACHINE.load(std::sync::atomic::Ordering::Relaxed))
}

fn floor_in_force(lever: Option<Option<u8>>, machine: u8) -> Option<u8> {
    let (least, _) = super::scene_scale::RANGE;
    match (lever, machine) {
        (Some(floor), _) => floor,
        (None, 0) => floor_of(None),
        (None, MACHINE_OFF) => None,
        (None, floor) => (floor >= least && floor < 100).then_some(floor),
    }
}

/// Whether every sample is printed ([`TRACE_LEVER`]).
#[must_use]
pub fn tracing() -> bool {
    static READ: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *READ.get_or_init(|| std::env::var(TRACE_LEVER).is_ok_and(|v| v.trim() == "1"))
}

/// One timed frame: when it was drawn, the GPU's time for it, the scale it
/// was drawn at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub at: Duration,
    pub busy: f64,
    pub percent: u8,
}

/// **A step**, for its line in the log.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Change {
    pub at: Duration,
    pub from: u8,
    pub to: u8,
    /// The window's frames and how many met the rule.
    pub frames: usize,
    pub met: usize,
    /// The window's mean GPU time, and going up its mean estimated cost a
    /// step up.
    pub busy: f64,
    pub estimated: f64,
    pub budget: f64,
}

impl Change {
    /// The log's line.
    #[must_use]
    pub fn line(&self) -> String {
        if self.to < self.from {
            format!(
                "render scale: dynamic down to {}% at {:.2} s: the GPU's frame {:.2} ms at {}% (mean of {} frames in {:.1} s, {} of them over the {:.2} ms budget)",
                self.to,
                self.at.as_secs_f64(),
                self.busy,
                self.from,
                self.frames,
                OVER_FOR.as_secs_f64(),
                self.met,
                self.budget,
            )
        } else {
            format!(
                "render scale: dynamic up to {}% at {:.2} s: the GPU's frame {:.2} ms at {}%, estimated {:.2} ms a step up (mean of {} frames in {:.1} s, {} of them within {:.2} ms)",
                self.to,
                self.at.as_secs_f64(),
                self.busy,
                self.from,
                self.estimated,
                self.frames,
                FIT_FOR.as_secs_f64(),
                self.met,
                self.budget * FIT_MARGIN,
            )
        }
    }
}

/// **A frame's estimated cost at `to` percent**, drawn at `from` in
/// `busy` ms: [`PIXEL_SHARE`] of it scaled by the pixels' ratio.
#[must_use]
pub fn estimated(busy: f64, from: u8, to: u8) -> f64 {
    let ratio = (f64::from(to) / f64::from(from.max(1))).powi(2);
    busy * (1.0 + PIXEL_SHARE * (ratio - 1.0))
}

/// **The scales the rule steps through**, `top` first and `floor` last: a
/// [`STEP`] at a time, the same ones down and up, so that what is drawn at a
/// scale can be made once and kept.
#[must_use]
pub fn rungs(top: u8, floor: u8) -> Vec<u8> {
    let mut rungs = vec![top.max(floor)];
    while let Some(&last) = rungs.last()
        && last > floor
    {
        rungs.push(last.saturating_sub(STEP).max(floor));
    }
    rungs
}

/// **The rule's state**: the scale it draws at now, since when, the recent
/// samples.
#[derive(Debug, Clone)]
pub struct Rule {
    budget: f64,
    floor: u8,
    percent: u8,
    switched: Option<Duration>,
    samples: VecDeque<Sample>,
}

impl Rule {
    /// The rule for a frame budget of `budget` ms and a `floor`, starting
    /// at `top`, the scale asked for.
    #[must_use]
    pub fn new(budget: f64, floor: u8, top: u8) -> Self {
        Self {
            budget,
            floor,
            percent: top.max(floor),
            switched: None,
            samples: VecDeque::new(),
        }
    }

    /// The scale it draws at now.
    #[must_use]
    pub const fn percent(&self) -> u8 {
        self.percent
    }

    /// A timed frame, in the order they were drawn.
    pub fn observe(&mut self, sample: Sample) {
        self.samples.push_back(sample);
        let keep = FIT_FOR.max(OVER_FOR) + Duration::from_secs(1);
        while self
            .samples
            .front()
            .is_some_and(|s| sample.at.saturating_sub(s.at) > keep)
        {
            self.samples.pop_front();
        }
    }

    /// The samples drawn at the scale in force, since its last step, within
    /// `window` of `now`.
    fn window(&self, now: Duration, window: Duration) -> Vec<Sample> {
        let since = self.switched.unwrap_or(Duration::ZERO);
        self.samples
            .iter()
            .filter(|s| {
                s.percent == self.percent && s.at >= since && now.saturating_sub(s.at) <= window
            })
            .copied()
            .collect()
    }

    /// **Whether to step at `now`**, the frame asking for `top` percent:
    /// the step made and handed back for its line. A `top` under the scale
    /// in force (the page's scale lowered) is taken at once.
    #[allow(clippy::cast_precision_loss)]
    pub fn decide(&mut self, now: Duration, top: u8) -> Option<Change> {
        let top = top.max(self.floor);
        if self.percent > top {
            self.percent = top;
            self.switched = Some(now);
            return None;
        }
        if now < START_GRACE {
            return None;
        }
        let held = self
            .switched
            .map_or(Duration::MAX, |at| now.saturating_sub(at));
        let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len().max(1) as f64;
        // Down: the frames at this scale are over the budget.
        if self.percent > self.floor && held >= HOLD_DOWN {
            let window = self.window(now, OVER_FOR);
            let met = window.iter().filter(|s| s.busy > self.budget).count();
            if window.len() >= MIN_FRAMES && (met as f64) >= OVER_SHARE * window.len() as f64 {
                let busy = mean(&window.iter().map(|s| s.busy).collect::<Vec<_>>());
                let from = self.percent;
                self.percent = from.saturating_sub(STEP).max(self.floor);
                self.switched = Some(now);
                return Some(Change {
                    at: now,
                    from,
                    to: self.percent,
                    frames: window.len(),
                    met,
                    busy,
                    estimated: busy,
                    budget: self.budget,
                });
            }
        }
        // Up: a step up would fit.
        if self.percent < top && held >= HOLD_UP {
            let to = rungs(top, self.floor)
                .into_iter()
                .rev()
                .find(|rung| *rung > self.percent)
                .unwrap_or(top);
            let window = self.window(now, FIT_FOR);
            let fit = self.budget * FIT_MARGIN;
            let costs: Vec<f64> = window
                .iter()
                .map(|s| estimated(s.busy, s.percent, to))
                .collect();
            let met = costs.iter().filter(|c| **c <= fit).count();
            if window.len() >= MIN_FRAMES && (met as f64) >= FIT_SHARE * window.len() as f64 {
                let from = self.percent;
                self.percent = to;
                self.switched = Some(now);
                return Some(Change {
                    at: now,
                    from,
                    to,
                    frames: window.len(),
                    met,
                    busy: mean(&window.iter().map(|s| s.busy).collect::<Vec<_>>()),
                    estimated: mean(&costs),
                    budget: self.budget,
                });
            }
        }
        None
    }
}

/// **The rule on a device**: made at the first frame that asks, with the
/// frames drawn and not yet timed.
#[derive(Default)]
pub(super) struct Held {
    pub rule: Option<Rule>,
    pub started: Option<std::time::Instant>,
    /// The timer's frame decided last.
    pub decided: Option<u64>,
    /// The frames drawn and not yet timed: the timer's number, when, the
    /// scale.
    pub drawn: VecDeque<(u64, Duration, u8)>,
    /// Said once where no timer runs.
    pub said: bool,
    /// The scene's size at each scale the rule can choose, the frame's
    /// among them; empty while it is off (`scene_scale::Kept`).
    pub sizes: Vec<(u32, u32)>,
}

/// The frames held while their times come back.
const DRAWN_HELD: usize = 64;

impl super::Hardware {
    /// **The render scale for the frame begun** ([`LEVER`]): `top`, the
    /// scale the frame asks for, or the rule's step under it. Asked once a
    /// frame, before [`super::Hardware::open_scaled_scene`]. Without the
    /// lever, or with no timer to judge by, `top`.
    pub fn dynamic_render_scale(&mut self, top: u8) -> u8 {
        let timer = &self.gpu.timer;
        let held = &mut self.scale_dynamic;
        let Some(floor) = floor().filter(|floor| *floor < top) else {
            // Off (the page's OFF at once), or a scale asked for at the
            // floor: the times fed are let go, and the rule starts again
            // when it is next wanted.
            let was_on = held.rule.take().is_some();
            if was_on {
                held.drawn.clear();
                held.decided = None;
            }
            drop(timer.take_fed_scale());
            if was_on {
                self.keep_scales(&[]);
            }
            return top;
        };
        // Another floor on the page: the rule starts again at `top`.
        if held.rule.as_ref().is_some_and(|rule| rule.floor != floor) {
            held.rule = None;
            held.drawn.clear();
            held.decided = None;
        }
        let Some(frame) = timer.timed_frame() else {
            if held.rule.is_none() && !held.said {
                held.said = true;
                println!(
                    "render scale: dynamic, with no GPU timer to judge by here: drawn at {top}%"
                );
            }
            return held
                .rule
                .as_ref()
                .map_or(top, |rule| rule.percent().min(top));
        };
        if held.decided == Some(frame) {
            return held.rule.as_ref().map_or(top, Rule::percent);
        }
        // Everything the rule can step to, made before the flight's first
        // frame is shown, and again where the frame's size or the page's
        // scale changes.
        let percents = rungs(top, floor);
        let frame_size = (self.width, self.height);
        if held.sizes.first() != Some(&super::scene_scale::scaled(frame_size, percents[0]))
            || held.sizes.len() != percents.len()
        {
            self.keep_scales(&percents);
        }
        let timer = &self.gpu.timer;
        let held = &mut self.scale_dynamic;
        let hertz = self.plumes.hertz();
        let rule = held.rule.get_or_insert_with(|| {
            timer.feed_scale();
            let budget = super::plumes_dynamic::budget(hertz);
            println!(
                "render scale: dynamic: a step of {STEP}% down, to {floor}% at the least, while the GPU's frame is over {budget:.2} ms ({LEVER})"
            );
            Rule::new(budget, floor, top)
        });
        let now = held
            .started
            .get_or_insert_with(std::time::Instant::now)
            .elapsed();
        for fed in timer.take_fed_scale() {
            while let Some(&(number, at, percent)) = held.drawn.front() {
                if number > fed.frame {
                    break;
                }
                held.drawn.pop_front();
                if number < fed.frame {
                    continue;
                }
                if tracing() {
                    println!(
                        "render scale dynamic: frame {number} at {:.3} s {percent}% busy {:.3} ms",
                        at.as_secs_f64(),
                        fed.busy
                    );
                }
                rule.observe(Sample {
                    at,
                    busy: fed.busy,
                    percent,
                });
                break;
            }
        }
        if let Some(change) = rule.decide(now, top) {
            println!("{} (frame {frame})", change.line());
        }
        held.decided = Some(frame);
        let percent = rule.percent();
        held.drawn.push_back((frame, now, percent));
        while held.drawn.len() > DRAWN_HELD {
            held.drawn.pop_front();
        }
        percent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// Frames every `step` ms from `from` to `to`, each `busy` ms of GPU at
    /// the scale in force, deciding after each for a frame asking `top`.
    fn run(rule: &mut Rule, from: u64, to: u64, step: u64, busy: f64, top: u8) -> Vec<Change> {
        let mut changes = Vec::new();
        let mut t = from;
        while t < to {
            rule.observe(Sample {
                at: at(t),
                busy,
                percent: rule.percent(),
            });
            changes.extend(rule.decide(at(t), top));
            t += step;
        }
        changes
    }

    #[test]
    fn the_lever_gives_a_floor_or_none() {
        // Unset, the platform's: none on macOS, the default elsewhere.
        assert_eq!(
            floor_of(None),
            (!cfg!(target_os = "macos")).then_some(DEFAULT_FLOOR)
        );
        assert_eq!(floor_of(Some("off")), None);
        assert_eq!(floor_of(Some("80")), Some(80));
        assert_eq!(floor_of(Some(" 67% ")), Some(67));
        // Not a floor: the whole, more than it, or under the range.
        assert_eq!(floor_of(Some("100")), None);
        assert_eq!(floor_of(Some("120")), None);
        assert_eq!(floor_of(Some("10")), None);
    }

    /// The lever over the page, the page over the platform's floor.
    #[test]
    fn the_lever_then_the_page_then_the_platform() {
        let platform = (!cfg!(target_os = "macos")).then_some(DEFAULT_FLOOR);
        // Nothing handed over: the platform's.
        assert_eq!(floor_in_force(None, 0), platform);
        // The page's OFF and its floors.
        assert_eq!(floor_in_force(None, MACHINE_OFF), None);
        assert_eq!(floor_in_force(None, 80), Some(80));
        assert_eq!(floor_in_force(None, 50), Some(50));
        // A floor outside the range is none.
        assert_eq!(floor_in_force(None, 100), None);
        assert_eq!(floor_in_force(None, 20), None);
        // The lever decides, set or off, whatever the page says.
        assert_eq!(floor_in_force(Some(Some(90)), 67), Some(90));
        assert_eq!(floor_in_force(Some(None), 67), None);
        assert_eq!(floor_in_force(Some(Some(80)), MACHINE_OFF), Some(80));
    }

    #[test]
    fn a_step_up_is_estimated_by_the_pixels_share() {
        // From 80 to 90 percent the pixels are 1.266 times as many.
        let cost = estimated(10.0, 80, 90);
        assert!((cost - 10.0 * (1.0 + PIXEL_SHARE * (1.265_625 - 1.0))).abs() < 1e-9);
        assert!((estimated(10.0, 90, 90) - 10.0).abs() < 1e-12);
    }

    /// Over the budget it steps down, once a hold, and stops at the floor.
    #[test]
    fn over_the_budget_it_steps_down_to_the_floor() {
        let mut rule = Rule::new(16.67, 80, 100);
        let changes = run(&mut rule, 0, 9_000, 20, 22.0, 100);
        assert_eq!(
            changes.iter().map(|c| (c.from, c.to)).collect::<Vec<_>>(),
            vec![(100, 90), (90, 80)]
        );
        // The first once the start's grace is over; the second a hold on.
        assert!(changes[0].at >= START_GRACE && changes[0].at <= START_GRACE + at(100));
        assert!(changes[1].at.saturating_sub(changes[0].at) >= HOLD_DOWN);
        assert_eq!(rule.percent(), 80);
    }

    /// A flight's first seconds, however slow, step nothing.
    #[test]
    fn nothing_steps_in_the_starts_grace() {
        let mut rule = Rule::new(16.67, 80, 100);
        assert!(run(&mut rule, 0, 2_900, 20, 40.0, 100).is_empty());
        assert_eq!(rule.percent(), 100);
        // And frames that fit after it leave it where it was asked.
        assert!(run(&mut rule, 2_900, 8_000, 16, 13.3, 100).is_empty());
    }

    /// Within the budget it stays where the frame asks.
    #[test]
    fn within_the_budget_it_stays() {
        let mut rule = Rule::new(16.67, 80, 100);
        assert!(run(&mut rule, 0, 10_000, 16, 14.0, 100).is_empty());
        assert_eq!(rule.percent(), 100);
    }

    /// A step down, it comes back up only once a step up would fit with
    /// room, and after its hold.
    #[test]
    fn it_steps_up_when_a_step_up_fits() {
        let mut rule = Rule::new(16.67, 80, 100);
        run(&mut rule, 0, 6_000, 20, 22.0, 100);
        assert_eq!(rule.percent(), 80);
        // 15 ms at 80%: 16.8 ms a step up, over the margin's 14.17.
        assert!(run(&mut rule, 6_000, 15_000, 16, 15.0, 100).is_empty());
        // 11 ms at 80%: 12.3 ms a step up.
        let changes = run(&mut rule, 15_000, 19_000, 16, 11.0, 100);
        assert_eq!((changes[0].from, changes[0].to), (80, 90));
        // At 90% those frames would be 13 ms: 14.4 ms at the whole, no.
        assert!(run(&mut rule, 19_000, 29_000, 16, 13.0, 100).is_empty());
        // 11 ms at 90%: 12.2 ms at the whole.
        let changes = run(&mut rule, 29_000, 34_000, 16, 11.0, 100);
        assert_eq!((changes[0].from, changes[0].to), (90, 100));
        assert!(run(&mut rule, 34_000, 39_000, 16, 12.5, 100).is_empty());
    }

    /// **It climbs the rungs it came down**, so no size is drawn that was
    /// not made with the rest: 67 goes to 70, not 77.
    #[test]
    fn it_steps_up_by_the_rungs_it_came_down() {
        assert_eq!(rungs(100, 67), vec![100, 90, 80, 70, 67]);
        assert_eq!(rungs(85, 67), vec![85, 75, 67]);
        assert_eq!(rungs(67, 67), vec![67]);
        let mut rule = Rule::new(16.67, 67, 100);
        let down = run(&mut rule, 0, 9_000, 20, 30.0, 100);
        assert_eq!(
            down.iter().map(|c| c.to).collect::<Vec<_>>(),
            vec![90, 80, 70, 67]
        );
        let up = run(&mut rule, 9_000, 40_000, 16, 5.0, 100);
        assert_eq!(
            up.iter().map(|c| c.to).collect::<Vec<_>>(),
            vec![70, 80, 90, 100]
        );
    }

    /// The scale the frame asks for is its ceiling, taken at once.
    #[test]
    fn the_asked_scale_is_the_ceiling() {
        let mut rule = Rule::new(16.67, 70, 100);
        assert!(rule.decide(at(0), 80).is_none());
        assert_eq!(rule.percent(), 80);
        let changes = run(&mut rule, 0, 5_000, 20, 22.0, 80);
        assert_eq!((changes[0].from, changes[0].to), (80, 70));
        // And never over it going up.
        let changes = run(&mut rule, 5_000, 14_000, 16, 8.0, 75);
        assert_eq!(changes.last().map(|c| c.to), Some(75));
    }
}
