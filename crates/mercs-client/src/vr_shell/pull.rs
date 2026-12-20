//! **A trigger pull holds the laser's point** (ADR 0311). Squeezing a
//! tracked hand's trigger turns the hand: the aim dips a degree or two as
//! the finger closes and comes back as it opens. Until 2026-12-20 the point
//! was held only from the press (at 0.65 of the travel), by which time most
//! of the dip had happened, so a pull aimed at a small control pressed
//! below it. Now the point is held from the last frame the trigger rested
//! until it opens again: the press and the release land where the hand
//! aimed before it squeezed. A deliberate turn beyond [`Tuning::hold_degrees`]
//! lets the point go (a drag), and it catches up with the aim over
//! [`Tuning::catch_up`] rather than jumping. Each number is a lever, read
//! once, for tuning in the headset without a build.
use egui::{Pos2, Vec2};
use std::sync::OnceLock;

/// The travel that presses: high, so a finger resting on the trigger or
/// half-squeezing it presses nothing (as before, since 1.0).
pub const PRESS: f32 = 0.65;
/// The travel below which a press releases and the trigger re-arms: well
/// below [`PRESS`], so a finger trembling near either threshold cannot press
/// twice or keep a press it let go (as before, since 1.0).
pub const RELEASE: f32 = 0.35;
/// The travel at which a pull begins. The point is held where it was on
/// the last frame below it, before the finger moved the hand. Low, so
/// little of the dip comes before it; above a resting finger's reading.
pub const PULL: f32 = 0.1;
/// Degrees the aim may turn from the pull's spot before the point lets go
/// and follows it (a drag). The modelled squeeze dips up to 2.5 degrees
/// with a tremor of up to 0.3 on top; three degrees is about 46 points at
/// the panel.
pub const HOLD_DEGREES: f32 = 3.0;
/// Seconds a pull may wait between its start and its press (or after its
/// release, for a quick second pull at the same spot) before the point
/// follows the aim again: a finger resting part-way on the trigger.
pub const PULL_SECONDS: f32 = 0.5;
/// The time constant, seconds, over which a let-go point catches up with
/// the aim: two thirds of the gap in this time, nearly all in three times it.
pub const CATCH_UP: f32 = 0.08;

pub const PRESS_LEVER: &str = "MERCS_VR_POINTER_PRESS";
pub const RELEASE_LEVER: &str = "MERCS_VR_POINTER_RELEASE";
pub const PULL_LEVER: &str = "MERCS_VR_POINTER_PULL";
pub const HOLD_LEVER: &str = "MERCS_VR_POINTER_HOLD_DEG";
pub const PULL_SECONDS_LEVER: &str = "MERCS_VR_POINTER_PULL_SECONDS";
pub const CATCH_UP_LEVER: &str = "MERCS_VR_POINTER_CATCH_UP";

/// The numbers a pull runs on: the defaults above, or the levers'.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub press: f32,
    pub release: f32,
    pub pull: f32,
    pub hold_degrees: f32,
    pub pull_seconds: f32,
    pub catch_up: f32,
}

impl Tuning {
    pub const DEFAULT: Self = Self {
        press: PRESS,
        release: RELEASE,
        pull: PULL,
        hold_degrees: HOLD_DEGREES,
        pull_seconds: PULL_SECONDS,
        catch_up: CATCH_UP,
    };

    /// The levers as `read` gives them. A lever that is not a number in its
    /// range keeps the default and says so; a set that breaks the order
    /// `release < press` and `pull <= press` keeps the default thresholds.
    pub fn from_levers(read: impl Fn(&str) -> Option<String>) -> (Self, Vec<String>) {
        let mut tuning = Self::DEFAULT;
        let mut notes = Vec::new();
        let mut take = |name: &str, slot: &mut f32, range: std::ops::RangeInclusive<f32>| {
            let Some(text) = read(name) else { return };
            match text.trim().parse::<f32>() {
                Ok(v) if range.contains(&v) => *slot = v,
                _ => notes.push(format!(
                    "{name}={text} is not a number in {range:?}; {} stands",
                    *slot
                )),
            }
        };
        take(PRESS_LEVER, &mut tuning.press, 0.05..=1.);
        take(RELEASE_LEVER, &mut tuning.release, 0.0..=0.95);
        take(PULL_LEVER, &mut tuning.pull, 0.0..=1.);
        take(HOLD_LEVER, &mut tuning.hold_degrees, 0.0..=45.);
        take(PULL_SECONDS_LEVER, &mut tuning.pull_seconds, 0.0..=5.);
        take(CATCH_UP_LEVER, &mut tuning.catch_up, 0.0..=2.);
        if !(tuning.release < tuning.press && tuning.pull <= tuning.press) {
            notes.push(format!(
                "release {} < press {} and pull {} <= press do not hold; the default thresholds stand",
                tuning.release, tuning.press, tuning.pull
            ));
            tuning.press = PRESS;
            tuning.release = RELEASE;
            tuning.pull = PULL;
        }
        (tuning, notes)
    }

    /// The levers of this process, read once; a line on the log names
    /// them when any is set.
    pub fn current() -> Self {
        static ONCE: OnceLock<Tuning> = OnceLock::new();
        *ONCE.get_or_init(|| {
            let (tuning, notes) = Self::from_levers(|name| std::env::var(name).ok());
            for note in notes {
                eprintln!("vr pointer: {note}");
            }
            if tuning != Self::DEFAULT {
                eprintln!("vr pointer: {tuning:?}");
            }
            tuning
        })
    }
}

impl Default for Tuning {
    fn default() -> Self {
        Self::current()
    }
}

/// A point on the panel (points) and its spot in the panel's unit square.
pub type Spot = (Pos2, [f32; 2]);

/// One hand's pull.
#[derive(Clone, Copy, Default, Debug)]
pub struct Hold {
    /// The point shown on the last frame the trigger rested.
    rest: Option<Spot>,
    /// The point a pull holds.
    held: Option<Spot>,
    /// Seconds the hold has waited unpressed.
    age: f32,
    /// A hold let go before its press: none again until the trigger rests.
    spent: bool,
    /// The shown point's distance from the aim's, after a hold lets go.
    lag: Vec2,
}

impl Hold {
    /// One frame of one hand. `live` is where the aim meets the panel;
    /// `degrees` the angle from the aim to a spot; `travel` the trigger's;
    /// `down` whether it is pressed after this frame and `press` whether it
    /// pressed on it. The point to show, press and release at.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        tuning: &Tuning,
        live: Option<Spot>,
        degrees: impl Fn([f32; 2]) -> f32,
        travel: f32,
        down: bool,
        press: bool,
        dt: f32,
    ) -> Option<Pos2> {
        let Some((point, spot)) = live else {
            *self = Self::default();
            return None;
        };
        let shown = point + self.lag;
        if !down && travel < tuning.pull {
            self.spent = false;
            self.rest = Some((shown, spot));
            // The frame the trigger opens past the pull at once (a snap of
            // the finger) still releases on the held point.
            if let Some((p, _)) = self.held.take() {
                return Some(p);
            }
        } else if self.held.is_none() && (press || (!down && !self.spent)) {
            let near = |(_, s): &Spot| degrees(*s) <= tuning.hold_degrees;
            self.held = Some(
                self.rest
                    .take()
                    .filter(|r| !self.spent && near(r))
                    .unwrap_or((shown, spot)),
            );
            self.lag = Vec2::ZERO;
            self.age = 0.;
        }
        if let Some((p, s)) = self.held {
            if press {
                self.age = 0.;
            } else if !down {
                self.age += dt;
            }
            if degrees(s) > tuning.hold_degrees || (!down && self.age > tuning.pull_seconds) {
                self.held = None;
                self.lag = p - point;
                self.spent |= !down;
            }
        }
        if let Some((p, _)) = self.held {
            return Some(p);
        }
        self.lag *= if tuning.catch_up > 0. {
            (-dt / tuning.catch_up).exp()
        } else {
            0.
        };
        if self.lag.length() < 0.5 {
            self.lag = Vec2::ZERO;
        }
        Some(point + self.lag)
    }
}
