//! **The particles' resolution** (ADR 0145, the `plumes-dynamic` lane,
//! round five): the plumes drawn at full resolution, at half
//! ([`super::plumes::Half`]), or **Dynamic**, at half only while the frame
//! cannot hold the display and the plumes are heavy. The owner, 2026-11-04:
//! "Could we have it dynamically fall back to the particles' half-resolution
//! path if the system is struggling to maintain 60fps? Could also exist as a
//! graphics setting (Full, Half, Dynamic)."
//!
//! **What it judges by.** The GPU's own time for the whole frame, the
//! timers' span less the gaps in which the GPU waited for the CPU
//! ([`super::gpu_timer::Timed::busy`]), never the frame's interval, which
//! vertical sync holds at the display's period whether the GPU is short of
//! it or not. The timers write at the edges of the frame's submissions only
//! for it ([`super::gpu_timer::Level::Submissions`]): a mark inside the
//! frame's render pass would be lost where the half path breaks it, which
//! is why [`super::Hardware::plumes_at_half`] refuses the half path while
//! the timers mark inside passes. Where no timer runs (a self-test or a
//! review without the profile's, a device with no timestamps), Dynamic
//! draws at full resolution throughout, so their frames are the ones they
//! drew before.
//!
//! **When it switches** ([`Dynamic::decide`]; every threshold is a
//! constant here and in the ADR):
//! - to half when, over the last [`OVER_FOR`] at full, at least
//!   [`OVER_SHARE`] of the timed frames (and [`MIN_FRAMES`] of them) took the
//!   GPU longer than the budget, and the plumes are heavy ([`HEAVY_PUFFS`]
//!   puffs drawn, the frames' median), and [`HOLD_FULL`] has passed since it
//!   last came back to full;
//! - back to full when, over the last [`FIT_FOR`] at half, at least
//!   [`FIT_SHARE`] of the timed frames' estimated full cost fits within
//!   [`FIT_MARGIN`] of the budget, or every one of them drew under half of
//!   [`HEAVY_PUFFS`], and [`HOLD_HALF`] has passed since it went to half.
//!
//! The estimated full cost of a frame drawn at half is its time with the
//! plumes' passes scaled up: `busy + (RATIO - 1) * plumes`, the half passes'
//! own time timed apart ([`super::gpu_timer::Part::WorldPlumes`]), with
//! [`RATIO`] 4, the most the full pass can cost against the half passes (a
//! quarter of the pixels, the same corners). The 960's staged fight measures
//! about 2.3, so the estimate errs high and Dynamic stays at half longer
//! than it need: an estimate that erred low would bring it back to a full
//! resolution that cannot hold the budget, and it would go to half again,
//! the flicker the holds are there to stop. A ratio measured from the frames
//! either side of a switch was tried and dropped: the fight's plumes grow
//! across the switch, and the 960 measured 1.00.
//!
//! **The budget** is the display's period, but never under 60 fps's
//! ([`BUDGET_60`]): a 144 Hz display's half path is not asked to hold 144.
//! `MERCS_PLUMES_BUDGET_MS` over it, for a test.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

/// The lever, which wins over the page: `off` (or `0`, `full`), `on` (or
/// `1`, `half`), `dynamic`.
pub const LEVER: &str = "MERCS_PLUMES_HALF";
/// The budget's lever, in milliseconds.
pub const BUDGET_LEVER: &str = "MERCS_PLUMES_BUDGET_MS";
/// Every timed frame's sample printed, for a threshold's evidence.
pub const TRACE_LEVER: &str = "MERCS_PLUMES_DYNAMIC_TRACE";
/// The heavy plumes' puffs over [`HEAVY_PUFFS`], for a threshold's evidence.
pub const HEAVY_LEVER: &str = "MERCS_PLUMES_HEAVY";

/// 60 fps's period, the least budget, milliseconds.
pub const BUDGET_60: f64 = 1000.0 / 60.0;
/// How long the frames at full must be over the budget.
pub const OVER_FOR: Duration = Duration::from_millis(500);
/// The share of them that must be over.
pub const OVER_SHARE: f64 = 0.75;
/// The fewest timed frames either window judges by.
pub const MIN_FRAMES: usize = 6;
/// **Heavy plumes**: the puffs drawn in a frame (a single billboard each,
/// [`super::plumes`]'s `PUFFS` for the rest), the frames' median.
pub const HEAVY_PUFFS: u32 = 20_000;
/// How long the frames at half must fit.
pub const FIT_FOR: Duration = Duration::from_secs(3);
/// The share of them whose estimated full cost must fit.
pub const FIT_SHARE: f64 = 0.9;
/// The margin: the estimated full cost within this share of the budget.
pub const FIT_MARGIN: f64 = 0.85;
/// The least time at full before it goes to half again.
pub const HOLD_FULL: Duration = Duration::from_secs(2);
/// The least time at half before it comes back to full.
pub const HOLD_HALF: Duration = Duration::from_secs(5);
/// The full pass's cost over the half passes', at most: its pixels' four
/// times.
pub const RATIO: f64 = 4.0;

/// The particles' resolution: the page's three choices and the lever's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Full,
    Half,
    Dynamic,
}

/// **The default** with no file and no lever: Dynamic (the owner's
/// three-way setting, 2026-11-04). **On Android too** (his word, 2026-11-30
/// evening, on the stills and the phone's figures): for a day it was Full
/// there, while the half path ended and resumed the world's pass, which on
/// his phone's tile-based GPU cost more than a quarter of the plumes' pixels
/// saved. Drawn after the pass ([`HalfForm::After`], Android's form) it
/// pays wherever the rule says heavy: a staged heavy fight in the window ran
/// 41 frames a second against 36 at full, one switch each way, and his
/// recorded flight (3 to 9 thousand puffs) stays at full.
pub const DEFAULT: Resolution = Resolution::Dynamic;

impl Resolution {
    /// The lever's words; `None` for any other.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "off" | "0" | "full" => Some(Self::Full),
            "on" | "1" | "half" => Some(Self::Half),
            "dynamic" | "auto" => Some(Self::Dynamic),
            _ => None,
        }
    }

    /// The word the lever and the log spell it with.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Half => "half",
            Self::Dynamic => "dynamic",
        }
    }

    const fn code(self) -> u8 {
        match self {
            Self::Full => 1,
            Self::Half => 2,
            Self::Dynamic => 3,
        }
    }

    const fn of_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Full),
            2 => Some(Self::Half),
            3 => Some(Self::Dynamic),
            _ => None,
        }
    }
}

/// **`MERCS_PLUMES_HALF_FORM=after|split`** (the Mali lane, 2026-11-30):
/// where the half-resolution plumes are drawn. `split` (the default) ends
/// the world's pass at a view's plumes, draws them and lays them over the
/// frame, and begins the pass again where it left off, so everything drawn
/// after them (the water, the stage's own draws, the cockpit and its glass)
/// lands over them as at full resolution. `after` (**Android's default**)
/// lets the world's pass run to its end and draws them then, against its
/// finished depth: the pass is never broken.
///
/// On a tile-based GPU a pass ended and begun again stores the whole frame
/// and its depth and loads them back: on the owner's phone the split form
/// lost 4 frames a second with hardly a plume on screen (52.6 against
/// 56.7) and one in a fight. **`after` changes the order a little**: the
/// plumes are laid over what the pass drew after them wherever the depth
/// lets them through (the canopy's faint reflection, a beam in front of the
/// smoke); the cockpit's opaque parts hide them by their depth as before.
pub const FORM_LEVER: &str = "MERCS_PLUMES_HALF_FORM";

/// The forms of [`FORM_LEVER`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HalfForm {
    Split,
    After,
}

/// [`FORM_LEVER`]'s form, read once.
#[must_use]
pub fn half_form() -> HalfForm {
    static READ: std::sync::OnceLock<HalfForm> = std::sync::OnceLock::new();
    *READ.get_or_init(|| half_form_of(std::env::var(FORM_LEVER).ok().as_deref()))
}

/// The lever's word; unset or any other, the platform's.
#[must_use]
pub fn half_form_of(word: Option<&str>) -> HalfForm {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("after") => HalfForm::After,
        Some("split") => HalfForm::Split,
        _ if cfg!(target_os = "android") => HalfForm::After,
        _ => HalfForm::Split,
    }
}

/// This machine's choice (the Graphics page), 0 before it is handed over.
static MACHINE: AtomicU8 = AtomicU8::new(0);

/// **The page's choice**, handed over by `graphics_settings` at an
/// interactive start and at each change: it takes effect at the next frame.
pub fn set_machine(resolution: Resolution) {
    MACHINE.store(resolution.code(), Ordering::Relaxed);
}

/// The lever's choice, read once; a word it does not know is full
/// resolution, as before the setting, and said so once.
#[must_use]
pub fn lever() -> Option<Resolution> {
    static READ: std::sync::OnceLock<Option<Resolution>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let word = std::env::var(LEVER).ok()?;
        let parsed = Resolution::parse(&word);
        if parsed.is_none() {
            eprintln!(
                "plumes: {LEVER}={word} is none of off, on, dynamic; drawn at full resolution"
            );
        }
        Some(parsed.unwrap_or(Resolution::Full))
    })
}

/// **The particles' resolution in force**: the lever's, else the page's,
/// else [`DEFAULT`].
#[must_use]
pub fn resolution() -> Resolution {
    resolution_of(lever(), MACHINE.load(Ordering::Relaxed))
}

fn resolution_of(lever: Option<Resolution>, machine: u8) -> Resolution {
    lever
        .or_else(|| Resolution::of_code(machine))
        .unwrap_or(DEFAULT)
}

/// Whether the levers or the page may ask for Dynamic, before there is a
/// device: the window's timers are then made for it.
#[must_use]
pub fn may_be_dynamic() -> bool {
    match lever() {
        Some(Resolution::Full | Resolution::Half) => false,
        Some(Resolution::Dynamic) => true,
        // The page's choice is not known yet, and its default is Dynamic.
        None => matches!(DEFAULT, Resolution::Dynamic),
    }
}

/// **The budget**, milliseconds: the lever's, else the display's period at
/// `hertz` and never under 60 fps's.
#[must_use]
pub fn budget(hertz: Option<f64>) -> f64 {
    if let Some(ms) = std::env::var(BUDGET_LEVER)
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|ms| *ms > 0.0)
    {
        return ms;
    }
    budget_of(hertz)
}

/// **The heavy plumes' puffs**: the lever's, else [`HEAVY_PUFFS`].
#[must_use]
pub fn heavy() -> u32 {
    std::env::var(HEAVY_LEVER)
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|puffs| *puffs > 0)
        .unwrap_or(HEAVY_PUFFS)
}

fn budget_of(hertz: Option<f64>) -> f64 {
    hertz
        .filter(|hz| *hz > 1.0)
        .map_or(BUDGET_60, |hz| (1000.0 / hz).max(BUDGET_60))
}

/// Whether every sample is printed ([`TRACE_LEVER`]).
#[must_use]
pub fn tracing() -> bool {
    static READ: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *READ.get_or_init(|| std::env::var(TRACE_LEVER).is_ok_and(|v| v.trim() == "1"))
}

/// One timed frame: when it was drawn, the GPU's time for it and for its
/// plumes' half passes (0 at full, where they are not timed apart), how it
/// was drawn, and its puffs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub at: Duration,
    pub busy: f64,
    pub plumes: f64,
    pub half: bool,
    pub puffs: u32,
}

/// **A switch**, for its line in the log.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Switch {
    pub at: Duration,
    pub to_half: bool,
    /// The window's frames and how many met the rule.
    pub frames: usize,
    pub met: usize,
    /// The window's mean GPU time, and at half its mean estimated full cost.
    pub busy: f64,
    pub estimated: f64,
    /// The window's median puffs.
    pub puffs: u32,
    pub budget: f64,
    /// The puffs the plumes are heavy from.
    pub heavy: u32,
    /// Back to full because the plumes are light, not because it fits.
    pub light: bool,
}

impl Switch {
    /// The log's line.
    #[must_use]
    pub fn line(&self) -> String {
        if self.to_half {
            format!(
                "plumes: dynamic to HALF at {:.2} s: the GPU's frame {:.2} ms (mean of {} frames in {:.1} s, {} of them over the {:.2} ms budget), {} puffs a frame (heavy from {})",
                self.at.as_secs_f64(),
                self.busy,
                self.frames,
                OVER_FOR.as_secs_f64(),
                self.met,
                self.budget,
                self.puffs,
                self.heavy,
            )
        } else {
            format!(
                "plumes: dynamic to FULL at {:.2} s: the GPU's frame {:.2} ms at half, full estimated {:.2} ms (ratio {RATIO}; mean of {} frames in {:.1} s, {} of them within {:.2} ms){}, {} puffs a frame",
                self.at.as_secs_f64(),
                self.busy,
                self.estimated,
                self.frames,
                FIT_FOR.as_secs_f64(),
                self.met,
                self.budget * FIT_MARGIN,
                if self.light { "; the plumes light" } else { "" },
                self.puffs,
            )
        }
    }
}

/// **Dynamic's state**: how it draws now, since when, the recent samples
/// within the hold.
#[derive(Debug, Clone)]
pub struct Dynamic {
    budget: f64,
    heavy: u32,
    half: bool,
    switched: Option<Duration>,
    samples: VecDeque<Sample>,
}

impl Dynamic {
    #[must_use]
    pub fn new(budget: f64) -> Self {
        Self {
            budget,
            heavy: HEAVY_PUFFS,
            half: false,
            switched: None,
            samples: VecDeque::new(),
        }
    }

    /// The same with the plumes heavy from `puffs` ([`heavy`]).
    #[must_use]
    pub const fn heavy_from(mut self, puffs: u32) -> Self {
        self.heavy = puffs;
        self
    }

    /// Whether it draws at half now.
    #[must_use]
    pub const fn half(&self) -> bool {
        self.half
    }

    /// A frame's estimated cost at full resolution.
    #[must_use]
    pub fn estimated(&self, sample: &Sample) -> f64 {
        if sample.half {
            sample.busy + (RATIO - 1.0) * sample.plumes
        } else {
            sample.busy
        }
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

    /// The samples drawn as it draws now, since its last switch, within
    /// `window` of `now`.
    fn window(&self, now: Duration, window: Duration) -> Vec<Sample> {
        let since = self.switched.unwrap_or(Duration::ZERO);
        self.samples
            .iter()
            .filter(|s| s.half == self.half && s.at >= since && now.saturating_sub(s.at) <= window)
            .copied()
            .collect()
    }

    /// **Whether to switch at `now`**, by the rules of the module; the
    /// switch made and handed back for its line.
    pub fn decide(&mut self, now: Duration) -> Option<Switch> {
        let held = self
            .switched
            .map_or(Duration::MAX, |at| now.saturating_sub(at));
        if self.half {
            if held < HOLD_HALF {
                return None;
            }
            let window = self.window(now, FIT_FOR);
            if window.len() < MIN_FRAMES {
                return None;
            }
            let fit = self.budget * FIT_MARGIN;
            let met = window.iter().filter(|s| self.estimated(s) <= fit).count();
            let light = window.iter().all(|s| s.puffs < self.heavy / 2);
            if (met as f64) < FIT_SHARE * window.len() as f64 && !light {
                return None;
            }
            let switch = Switch {
                at: now,
                to_half: false,
                frames: window.len(),
                met,
                busy: mean(window.iter().map(|s| s.busy)),
                estimated: mean(window.iter().map(|s| self.estimated(s))),
                puffs: median(window.iter().map(|s| s.puffs)),
                budget: self.budget,
                heavy: self.heavy,
                light,
            };
            self.half = false;
            self.switched = Some(now);
            Some(switch)
        } else {
            if self.switched.is_some() && held < HOLD_FULL {
                return None;
            }
            let window = self.window(now, OVER_FOR);
            if window.len() < MIN_FRAMES {
                return None;
            }
            let met = window.iter().filter(|s| s.busy > self.budget).count();
            let puffs = median(window.iter().map(|s| s.puffs));
            if (met as f64) < OVER_SHARE * window.len() as f64 || puffs < self.heavy {
                return None;
            }
            let busy = mean(window.iter().map(|s| s.busy));
            self.half = true;
            self.switched = Some(now);
            Some(Switch {
                at: now,
                to_half: true,
                frames: window.len(),
                met,
                busy,
                estimated: busy,
                puffs,
                budget: self.budget,
                heavy: self.heavy,
                light: false,
            })
        }
    }
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, count) = values.fold((0.0, 0u32), |(s, n), v| (s + v, n + 1));
    if count == 0 {
        0.0
    } else {
        sum / f64::from(count)
    }
}

fn median(values: impl Iterator<Item = u32>) -> u32 {
    let mut v: Vec<u32> = values.collect();
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The half form is the platform's unless the lever says**
    /// ([`FORM_LEVER`]): split, and after the pass on Android; and every
    /// platform's default is Dynamic, the page's choice taken as it is.
    #[test]
    fn the_half_form_is_the_platforms_unless_the_lever_says() {
        let android = cfg!(target_os = "android");
        assert_eq!(half_form_of(Some(" After ")), HalfForm::After);
        assert_eq!(half_form_of(Some("split")), HalfForm::Split);
        for word in [None, Some(""), Some("on")] {
            assert_eq!(half_form_of(word) == HalfForm::After, android, "{word:?}");
        }
        assert_eq!(DEFAULT, Resolution::Dynamic);
        assert_eq!(
            resolution_of(None, Resolution::Dynamic.code()),
            Resolution::Dynamic,
            "the page's Dynamic stands"
        );
        assert_eq!(
            resolution_of(None, Resolution::Full.code()),
            Resolution::Full,
            "the page's Full stands"
        );
        assert_eq!(
            resolution_of(None, Resolution::Half.code()),
            Resolution::Half,
            "the page's Half stands"
        );
        assert_eq!(
            resolution_of(Some(Resolution::Dynamic), Resolution::Full.code()),
            Resolution::Dynamic,
            "the lever is taken as it is"
        );
    }

    fn at(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// Frames every `step` ms from `from` to `to`, each `busy` ms of GPU
    /// (at half, `plumes` of it the half passes), deciding after each.
    fn run(
        dynamic: &mut Dynamic,
        from: u64,
        to: u64,
        step: u64,
        busy: f64,
        plumes: f64,
        puffs: u32,
    ) -> Vec<Switch> {
        let mut switches = Vec::new();
        let mut t = from;
        while t < to {
            let half = dynamic.half();
            dynamic.observe(Sample {
                at: at(t),
                busy,
                plumes: if half { plumes } else { 0.0 },
                half,
                puffs,
            });
            switches.extend(dynamic.decide(at(t)));
            t += step;
        }
        switches
    }

    #[test]
    fn the_lever_reads_its_words_and_wins_over_the_page() {
        assert_eq!(Resolution::parse(" OFF "), Some(Resolution::Full));
        assert_eq!(Resolution::parse("1"), Some(Resolution::Half));
        assert_eq!(Resolution::parse("half"), Some(Resolution::Half));
        assert_eq!(Resolution::parse("Dynamic"), Some(Resolution::Dynamic));
        assert_eq!(Resolution::parse("sometimes"), None);
        assert_eq!(resolution_of(None, 0), Resolution::Dynamic);
        assert_eq!(
            resolution_of(None, Resolution::Half.code()),
            Resolution::Half
        );
        assert_eq!(
            resolution_of(Some(Resolution::Full), Resolution::Half.code()),
            Resolution::Full
        );
        for r in [Resolution::Full, Resolution::Half, Resolution::Dynamic] {
            assert_eq!(Resolution::of_code(r.code()), Some(r));
            assert_eq!(Resolution::parse(r.word()), Some(r));
        }
    }

    #[test]
    fn the_budget_is_the_displays_period_never_under_sixty() {
        assert!((budget_of(None) - BUDGET_60).abs() < 1e-9);
        assert!((budget_of(Some(144.0)) - BUDGET_60).abs() < 1e-9);
        assert!((budget_of(Some(50.0)) - 20.0).abs() < 1e-9);
    }

    /// **A heavy fight on a slow GPU**: half after half a second over the
    /// budget, held at half while the estimated full cost does not fit, and
    /// back to full once it fits for three seconds, no sooner than five
    /// seconds after the switch.
    #[test]
    fn a_heavy_fight_goes_to_half_and_comes_back_when_it_fits() {
        let mut d = Dynamic::new(BUDGET_60);
        // 48 ms frames: the 960's heavy fight.
        let switches = run(&mut d, 0, 288, 48, 48.0, 5.0, 60_000);
        assert_eq!(switches.len(), 1);
        assert!(switches[0].to_half);
        // Six frames fill the window: the sixth, at 240 ms.
        assert_eq!(switches[0].at, at(240));
        // At half the frames take 40 ms, the half passes 5 of them: full
        // estimated 55, no fit.
        let switches = run(&mut d, 288, 20_000, 40, 40.0, 5.0, 60_000);
        assert!(switches.is_empty(), "{switches:?}");
        // The fight dies down: 9 ms at half, 1 ms of it the plumes, full
        // estimated 12, within 14.2: nine in ten of the last three
        // seconds' frames fit 2.35 s in.
        let switches = run(&mut d, 20_000, 30_000, 16, 9.0, 1.0, 30_000);
        assert_eq!(switches.len(), 1, "{switches:?}");
        assert!(!switches[0].to_half && !switches[0].light);
        assert!(switches[0].at >= at(22_300) && switches[0].at <= at(22_420));
        assert!(!d.half());
    }

    /// **An ordinary flight on a slow GPU**: over the budget but the plumes
    /// light, so it never leaves full.
    #[test]
    fn light_plumes_never_go_to_half_however_slow_the_frame() {
        let mut d = Dynamic::new(BUDGET_60);
        assert!(run(&mut d, 0, 60_000, 21, 21.3, 0.0, 2_000).is_empty());
        assert!(!d.half());
    }

    /// **A fast GPU in a heavy fight** holds the budget and never switches.
    #[test]
    fn a_frame_within_the_budget_never_switches() {
        let mut d = Dynamic::new(BUDGET_60);
        assert!(run(&mut d, 0, 60_000, 16, 6.0, 0.0, 80_000).is_empty());
    }

    /// **No flicker**: frames that alternate either side of the budget
    /// never meet the three quarters; and a frame over the budget at half
    /// whose plumes die away comes back to full only after the hold.
    #[test]
    fn it_holds_each_way_and_does_not_flicker() {
        let mut d = Dynamic::new(BUDGET_60);
        let mut switches = Vec::new();
        for n in 0..2_000u64 {
            let busy = if n % 2 == 0 { 20.0 } else { 14.0 };
            d.observe(Sample {
                at: at(n * 16),
                busy,
                plumes: 0.0,
                half: false,
                puffs: 60_000,
            });
            switches.extend(d.decide(at(n * 16)));
        }
        assert!(switches.is_empty());
        let mut d = Dynamic::new(BUDGET_60);
        let to_half = run(&mut d, 0, 600, 30, 30.0, 4.0, 60_000);
        assert_eq!(to_half.len(), 1);
        let half_at = to_half[0].at;
        // Light at once, but over the budget: back only after the hold.
        let back = run(&mut d, 600, 6_000, 30, 30.0, 0.1, 1_000);
        assert_eq!(back.len(), 1);
        assert!(back[0].light);
        assert!(back[0].at - half_at >= HOLD_HALF);
        // Heavy again at once: half again only after the hold at full.
        let again = run(&mut d, 6_000, 12_000, 30, 30.0, 4.0, 60_000);
        assert_eq!(again.len(), 1);
        assert!(again[0].at - back[0].at >= HOLD_FULL);
    }
}
