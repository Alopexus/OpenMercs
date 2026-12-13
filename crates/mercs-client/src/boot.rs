//! **The cockpit coming alive** (the Enhanced HUD's E9, part 1): where every
//! HUD element, display and lamp stands at a moment of the reactor's
//! start-up. The choreography is the third design board's
//! (`docs/design/brief-startup-shutdown.md`; the board's `boot-draw.js`,
//! kept locally in `imports/startup-shutdown/`), ported whole, with one
//! change: its three voice beats were placeholders, and here they are the
//! words' onsets in the game's own line (`SNDS` 607 at 11,025 Hz, measured
//! 2026-09-30).
//!
//! - **"Reactor"**, 0.06 to 1.34 s: the heat and speed gauges, the HUD's
//!   heat and speed boxes, the brackets, the compass (the board's times, which
//!   already sat inside the word).
//! - **"Sensors"**, from 1.70 s: the radar console, the target and damage
//!   displays, the lance and the scratchpad (the board's times, 0.2 s later).
//! - **"and Weapons"**, "and" at 3.20 s and "Weapons" 3.94 to 4.64 s: the
//!   weapons table opens at 3.0 and its rows follow one at a time every
//!   0.25 s from 3.2 s, each weapon lamp arming with its row (the board's
//!   every 0.3 s from 3.0; closer, so a chassis's eighth weapon is in by
//!   4.95 s, before the hold; a Catapult's six by 4.45).
//!
//! All staging is done by 5.0 s; the rest of the start-up, 1.0 to 3.0 s
//! since the game draws its length at random (6.0 to 8.0 s), is **the
//! hold**: every display and element up but the crosshair, the brackets
//! still filling at the ticks elapsed over the start-up's length, so they
//! close on the tick the reactor runs, whatever its length. "on-line" plays
//! through it (5.14 to 6.46 s). A **warm** start, the restart after a heat
//! shutdown, is the same length and staging with no lamp test and no
//! self-test pages, so a live warning is never hidden.
//!
//! **The shutdown** (E9, part 2; the board's `shut()`) is the same parts
//! closing in 0.8 s: the crosshair and fire groups gone at once, the weapon
//! rows dropping from the foot 50 ms apart, the compass, lance and panels
//! closing like tubes, the brackets draining from the top, the displays
//! closing in turn over 0.6 s. The HEAT box closes with KPH, SHUTDOWN steady
//! over it and, for a heat shutdown, the hold's seconds under it, so **the
//! whole HUD is offline by 0.85 s** (the owner, 2026-10-01; the board kept
//! the HEAT box lit); every lamp dark but the game's SHUTDOWN, POWER and
//! HEAT; the keys' glow sinking to 15%.
//!
//! **The mode switch** (E9, part 3; the board's `sw()`) takes 0.30 s with
//! nothing travelling: the elements the new mode puts elsewhere close to a
//! line in the first 0.15 s, those it brings open in the next; the dash's
//! pages wipe, the old erased from the top and the new drawn in after it;
//! the other displays go from one mode's dimming to the other's.
//!
//! **The Mech destroyed** (E9, part 4; the board's `dest()`): every ink
//! red in 80 ms, the HUD tearing sideways and CRITICAL DAMAGE boxed at the
//! centre, the displays flickering and closing, the lamps dying with POWER
//! last at 1.6 s; the camera holds in the cockpit until [`DEATH_HOLD_SECONDS`]
//! and then leaves, as the original's does at once.
//!
//! Presentation only: nothing here is read back, and every time is from the
//! tick the reactor's power word reached starting, or shutdown, or the
//! tick the mode switched, or the Mech was destroyed.

/// The mission clock's rate.
pub const TICKS_PER_SECOND: f32 = 181.0;

/// **How long the running tick's pulse lasts**: the centre group turning
/// white to green with the beeps.
pub const PULSE_SECONDS: f32 = 0.35;

/// A display's tube: a point, a line, then its rectangle.
const OPEN: f32 = 0.25;
/// A display's self-test page, a cold start only.
const SELF_TEST: f32 = 0.45;
/// A display's page wiping in, top to bottom.
const REVEAL: f32 = 0.3;

/// **The seven displays**, as the board names and times them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    HeatGauge,
    SpeedGauge,
    /// The dash's centre: the console, the radar.
    DashCentre,
    /// The dash's left: the target.
    DashLeft,
    /// The dash's right: the own Mech's damage.
    DashRight,
    /// The centre stack: the lance.
    Stack,
    /// The keypad's scratchpad.
    Pad,
}

impl Screen {
    pub const ALL: [Screen; 7] = [
        Screen::HeatGauge,
        Screen::SpeedGauge,
        Screen::DashCentre,
        Screen::DashLeft,
        Screen::DashRight,
        Screen::Stack,
        Screen::Pad,
    ];

    /// When it opens, seconds after power-on.
    fn opens_at(self) -> f32 {
        match self {
            Screen::HeatGauge => 0.6,
            Screen::SpeedGauge => 0.75,
            Screen::DashCentre => 1.7,
            Screen::DashLeft => 1.85,
            Screen::DashRight => 2.0,
            Screen::Stack => 2.2,
            Screen::Pad => 2.35,
        }
    }

    /// Its self-test page's name: its number and what it shows.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Screen::DashLeft => "DSP 1  ·  TARGET",
            Screen::DashCentre => "DSP 2  ·  CONSOLE",
            Screen::DashRight => "DSP 3  ·  DAMAGE",
            Screen::Stack => "DSP 4  ·  LANCE",
            Screen::Pad => "DSP 5  ·  SCRATCHPAD",
            Screen::SpeedGauge => "DSP 6  ·  SPEED",
            Screen::HeatGauge => "DSP 7  ·  HEAT",
        }
    }

    /// When it closes, seconds after the shutdown: the dash's displays
    /// first, the heat gauge last.
    fn closes_at(self) -> f32 {
        match self {
            Screen::DashLeft => 0.0,
            Screen::DashCentre => 0.05,
            Screen::DashRight => 0.1,
            Screen::Stack => 0.15,
            Screen::Pad => 0.2,
            Screen::SpeedGauge => 0.25,
            Screen::HeatGauge => 0.3,
        }
    }

    fn index(self) -> usize {
        Screen::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
}

/// `0` before `start`, `1` after `start + span`, linear between.
#[must_use]
pub fn ramp(t: f32, start: f32, span: f32) -> f32 {
    if span <= 0.0 {
        return if t >= start { 1.0 } else { 0.0 };
    }
    ((t - start) / span).clamp(0.0, 1.0)
}

/// **One display at a moment of the start-up.**
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Display {
    /// Not yet on: black, the backlight off.
    pub dark: bool,
    /// Its tube, 0 to 1.
    pub open: f32,
    /// Its self-test page's progress, 0 to 1, while it shows.
    pub self_test: Option<f32>,
    /// How far down its page has wiped in, 0 to 1.
    pub reveal: f32,
    /// How far up from its foot the 3D model has scanned in, 0 to 1.
    pub scan: f32,
    /// How far the radar has grown from its centre, 0 to 1.
    pub grow: f32,
    /// **Its inks turned red**, 0 to 1 (the Mech destroyed).
    pub red: f32,
    /// Flickered off this moment (the Mech destroyed): black.
    pub flicker: bool,
}

/// **The HUD at a moment of the start-up**: each element's tube, 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hud {
    pub compass: f32,
    pub lance: f32,
    pub weapons: f32,
    /// The target panel, the own panel and the console, where Quiet puts
    /// them on the HUD; in Active they are on the dash's displays.
    pub target: f32,
    pub own: f32,
    pub console: f32,
    /// The radar growing from its centre.
    pub grow: f32,
    /// The brackets drawn in, as unlit outlines.
    pub brackets: f32,
    /// **The brackets' fill**: the ticks elapsed over the start-up's length.
    pub fill: f32,
    pub kph: f32,
    pub heat: f32,
    /// How many of the weapons table's rows are in.
    pub rows: usize,
    /// How many have dropped from its foot (the shutdown).
    pub rows_gone: usize,
    /// The reactor runs: the crosshair, the fire group, the range are in.
    pub running: bool,
    /// START-UP where the crosshair will be.
    pub start_label: bool,
    /// The running tick's pulse, 1 to 0: white over the centre group.
    pub pulse: f32,
    /// **Shut down**: SHUTDOWN over the HEAT box.
    pub shutdown: bool,
    /// A heat shutdown's hold, the seconds left under the HEAT box; `None`
    /// for the pilot's own shutdown, which holds until the key.
    pub hold: Option<f32>,
    /// **The Mech destroyed** (part 4): the reds, the tearing and CRITICAL
    /// DAMAGE; `None` otherwise.
    pub failure: Option<Failure>,
}

/// **How many lamps the test sweeps**: the eight weapon lamps, the four
/// order lamps, the eight annunciators.
pub const SWEPT: usize = 20;

/// **The lamps at a moment of the start-up.**
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamps {
    /// The lamp test's brightness for each lamp in the sweep's order (the
    /// weapon lamps, the order lamps, then the annunciators as the board
    /// reads them: SHUTDOWN, JUMP JETS, MISSILE LOCK, CRITICAL, AMMO, MASC,
    /// POWER, HEAT); `0` for a lamp the test is not holding.
    pub test: [f32; SWEPT],
    /// The lamps left to the game's own light, in the same order: SHUTDOWN
    /// and HEAT in a shutdown (POWER always is).
    pub own: [bool; SWEPT],
    /// **Every lamp red at these levels, POWER among them** (the Mech
    /// destroyed), in the same order; `None` otherwise.
    pub red: Option<[f32; SWEPT]>,
    /// How many weapon lamps have armed, each with its row.
    pub armed: usize,
    /// Their brightness: 40% held until the reactor runs, then full.
    pub arm_level: f32,
    /// The glow of the keys round the dash's displays, 0 to 1.
    pub keys: f32,
}

/// **Everything at a moment of the start-up.**
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boot {
    /// Seconds since power-on.
    pub t: f32,
    pub hud: Hud,
    pub screens: [Display; 7],
    pub lamps: Lamps,
    /// Fades where the full version flashes (the Graphics tab's less
    /// flashing).
    pub less_flashing: bool,
    /// **A mode switch under way** (part 3); `None` in a start-up or a
    /// shutdown.
    pub switch: Option<Switch>,
}

impl Boot {
    /// A display's state.
    #[must_use]
    pub fn screen(&self, screen: Screen) -> Display {
        self.screens[screen.index()]
    }
}

/// When a weapon row comes in: with "and Weapons".
fn row_at(i: usize) -> f32 {
    3.2 + 0.25 * i as f32
}

/// **The start-up at `t` seconds after power-on**, of a start-up `length`
/// seconds long, in the Quiet cockpit or not, with less flashing or not, a
/// warm restart or a cold start.
#[must_use]
pub fn start_up(t: f32, length: f32, quiet: bool, less_flashing: bool, warm: bool) -> Boot {
    let running = t >= length;
    let self_test = if warm { 0.0 } else { SELF_TEST };
    let screens = Screen::ALL.map(|screen| {
        let tl = t - screen.opens_at();
        if tl < 0.0 && !running {
            return Display {
                dark: true,
                open: 0.0,
                self_test: None,
                reveal: 0.0,
                scan: 0.0,
                grow: 0.0,
                red: 0.0,
                flicker: false,
            };
        }
        let testing = self_test > 0.0 && tl >= OPEN && tl < OPEN + self_test;
        Display {
            dark: false,
            open: if running { 1.0 } else { ramp(tl, 0.0, OPEN) },
            self_test: (testing && !running).then(|| (tl - OPEN) / self_test),
            reveal: if running {
                1.0
            } else {
                ramp(tl, OPEN + self_test, REVEAL)
            },
            scan: match screen {
                Screen::DashLeft => ramp(t, 2.9, 0.6),
                Screen::DashRight => ramp(t, 3.05, 0.6),
                _ => 1.0,
            },
            grow: match screen {
                Screen::DashCentre => ramp(t, 2.7, 1.0),
                _ => 1.0,
            },
            red: 0.0,
            flicker: false,
        }
    });
    let rows = (0..8).filter(|i| t >= row_at(*i)).count();
    let hud = Hud {
        compass: ramp(t, 1.1, 0.5),
        lance: ramp(t, 2.2, 0.4),
        weapons: ramp(t, 3.0, 0.3),
        target: if quiet { ramp(t, 1.85, 0.5) } else { 1.0 },
        own: if quiet { ramp(t, 2.0, 0.5) } else { 1.0 },
        console: if quiet { ramp(t, 1.7, 0.4) } else { 1.0 },
        grow: ramp(t, 2.7, 1.0),
        brackets: ramp(t, 1.0, 0.3),
        fill: if length > 0.0 {
            (t / length).clamp(0.0, 1.0)
        } else {
            1.0
        },
        kph: ramp(t, 1.25, 0.25),
        // With KPH (the owner, 2026-10-01): the board opened it 0.25 s
        // earlier, and kept it lit through a restart, as its shutdown did.
        heat: ramp(t, 1.25, 0.25),
        rows: if running { usize::MAX } else { rows },
        rows_gone: 0,
        running,
        start_label: t >= 1.3 && !running,
        pulse: if running && !less_flashing {
            1.0 - ramp(t, length, PULSE_SECONDS)
        } else {
            0.0
        },
        shutdown: false,
        hold: None,
        failure: None,
    };
    let test = std::array::from_fn(|i| {
        if warm {
            return 0.0;
        }
        let on = 0.3 + 0.04 * i as f32;
        if less_flashing {
            ramp(t, on, 0.2) * (1.0 - ramp(t, 1.7, 0.3))
        } else if t >= on && t < 1.7 {
            1.0
        } else {
            0.0
        }
    });
    let keys = if warm {
        0.15 + 0.85 * ramp(t, 0.0, 0.5)
    } else {
        ramp(t, 0.2, 1.0)
    };
    Boot {
        t,
        hud,
        screens,
        lamps: Lamps {
            test,
            own: [false; SWEPT],
            red: None,
            armed: if running { usize::MAX } else { rows },
            arm_level: if running { 1.0 } else { 0.4 },
            keys,
        },
        less_flashing,
        switch: None,
    }
}

/// The lamps a shutdown leaves to the game, in the sweep's order: SHUTDOWN
/// and HEAT.
const SHUTDOWN_LAMP: usize = 12;
const HEAT_LAMP: usize = 19;

/// **The keys' glow when shut down**, the board's: sunk to 15%, as a warm
/// restart starts from.
const KEYS_SHUT: f32 = 0.15;

/// **The shutdown at `t` seconds after it**, `hold` the seconds a heat
/// shutdown has left before the restart can come (`None` for the pilot's
/// own), with less flashing or not. Its parts close as the start-up opened
/// them, backwards, all dark by 0.85 s; an element closes
/// in either cockpit mode, wherever it is drawn.
#[must_use]
pub fn shut_down(t: f32, hold: Option<f32>, less_flashing: bool) -> Boot {
    let close = |at: f32| 1.0 - ramp(t, at, 0.3);
    let screens = Screen::ALL.map(|screen| {
        let open = close(screen.closes_at());
        Display {
            dark: open <= 0.0,
            open,
            self_test: None,
            reveal: 1.0,
            scan: 1.0,
            grow: 1.0,
            red: 0.0,
            flicker: false,
        }
    });
    let hud = Hud {
        compass: close(0.1),
        lance: close(0.15),
        weapons: 1.0 - ramp(t, 0.3, 0.15),
        target: close(0.05),
        own: close(0.1),
        console: close(0.15),
        grow: 1.0,
        brackets: 1.0 - ramp(t, 0.8, 0.05),
        fill: 1.0 - ramp(t, 0.0, 0.8),
        kph: 1.0 - ramp(t, 0.2, 0.2),
        // With KPH, SHUTDOWN and HOLD going with it (the owner, 2026-10-01).
        heat: 1.0 - ramp(t, 0.2, 0.2),
        rows: usize::MAX,
        // A hair over, so a row goes on its own 50 ms and not a float short.
        rows_gone: (t.max(0.0) / 0.05 + 1e-3) as usize,
        running: false,
        start_label: false,
        pulse: 0.0,
        shutdown: true,
        hold,
        failure: None,
    };
    let mut own = [false; SWEPT];
    own[SHUTDOWN_LAMP] = true;
    own[HEAT_LAMP] = true;
    Boot {
        t,
        hud,
        screens,
        lamps: Lamps {
            test: [0.0; SWEPT],
            own,
            red: None,
            armed: 0,
            arm_level: 0.0,
            keys: 1.0 - (1.0 - KEYS_SHUT) * ramp(t, 0.0, 0.8),
        },
        less_flashing,
        switch: None,
    }
}

/// **How long the mode switch takes**, the board's: two halves of 0.15 s.
pub const SWITCH_SECONDS: f32 = 0.3;
const SWITCH_HALF: f32 = SWITCH_SECONDS / 2.0;

/// **The mode switch at a moment**, from the tick the mode switched.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Switch {
    /// Seconds since the switch.
    pub t: f32,
    /// What the new mode puts elsewhere, 1 to 0 over the first half.
    pub leaving: f32,
    /// What it brings, 0 to 1 over the second half.
    pub arriving: f32,
    /// How far down the old page is erased, over the first half.
    pub wipe_out: f32,
    /// How far down the new page is drawn in, over the second.
    pub wipe_in: f32,
    /// The share of the way from the old mode's dimming to the new's, over
    /// the whole switch.
    pub dim: f32,
}

impl Switch {
    /// The first half, while the old mode's placement stands.
    #[must_use]
    pub fn leaving_half(&self) -> bool {
        self.t < SWITCH_HALF
    }
}

/// **The mode switch at `t` seconds after it**, with less flashing or not;
/// `changed` says which elements the new mode places elsewhere (the HUD's
/// compass, lance, weapons table, target and own panels and console, as
/// [`Hud`] names them), each closing or opening by the half. Everything
/// else as running.
#[must_use]
pub fn switching(t: f32, changed: impl Fn(Part) -> bool, less_flashing: bool) -> Boot {
    let switch = Switch {
        t,
        leaving: 1.0 - ramp(t, 0.0, SWITCH_HALF),
        arriving: ramp(t, SWITCH_HALF, SWITCH_HALF),
        wipe_out: ramp(t, 0.0, SWITCH_HALF),
        wipe_in: ramp(t, SWITCH_HALF, SWITCH_HALF),
        dim: ramp(t, 0.0, SWITCH_SECONDS),
    };
    let tube = if switch.leaving_half() {
        switch.leaving
    } else {
        switch.arriving
    };
    let open = |part| if changed(part) { tube } else { 1.0 };
    let whole = Display {
        dark: false,
        open: 1.0,
        self_test: None,
        reveal: 1.0,
        scan: 1.0,
        grow: 1.0,
        red: 0.0,
        flicker: false,
    };
    Boot {
        t,
        hud: Hud {
            compass: open(Part::Compass),
            lance: open(Part::Lance),
            weapons: open(Part::Weapons),
            target: open(Part::Target),
            own: open(Part::Own),
            console: open(Part::Console),
            grow: 1.0,
            brackets: 1.0,
            fill: 1.0,
            kph: 1.0,
            heat: 1.0,
            rows: usize::MAX,
            rows_gone: 0,
            running: true,
            start_label: false,
            pulse: 0.0,
            shutdown: false,
            hold: None,
            failure: None,
        },
        screens: [whole; 7],
        lamps: Lamps {
            test: [0.0; SWEPT],
            own: [false; SWEPT],
            red: None,
            armed: usize::MAX,
            arm_level: 1.0,
            keys: 1.0,
        },
        less_flashing,
        switch: Some(switch),
    }
}

/// **How long the cockpit holds at the Mech's destruction** before the
/// camera leaves it (the owner, 2026-09-30: an Enhanced departure; the
/// original leaves on the very frame). The failure is played out by then.
pub const DEATH_HOLD_SECONDS: f32 = 1.8;

/// **The board's hash**, its every random pick: a number in `0..1` from
/// `n`, the same every time.
fn hash(n: f64) -> f64 {
    let x = (n * 127.1 + 311.7).sin() * 43_758.545_3;
    x - x.floor()
}

/// **What ended the Mech**, which picks the failure box's words (the
/// owner's, 2026-10-01; the original has no such box): CRITICAL DAMAGE for a
/// Mech destroyed; EJECTING throughout for the pilot's own eject; and for
/// an ejection the damage forced (an ammunition explosion's auto-eject),
/// CRITICAL DAMAGE for [`AUTO_EJECT_DAMAGE_SECONDS`], then EJECTING.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Death {
    #[default]
    Destroyed,
    Ejected,
    AutoEjected,
}

/// How long an auto-ejection shows CRITICAL DAMAGE before EJECTING.
pub const AUTO_EJECT_DAMAGE_SECONDS: f32 = 1.0;

impl Death {
    /// The box's words `t` seconds after.
    #[must_use]
    pub fn words(self, t: f32) -> &'static str {
        match self {
            Self::Ejected => "EJECTING",
            Self::AutoEjected if t >= AUTO_EJECT_DAMAGE_SECONDS => "EJECTING",
            Self::Destroyed | Self::AutoEjected => "CRITICAL DAMAGE",
        }
    }
}

/// **The HUD's failure at a moment** (part 4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Failure {
    /// How far every ink has turned red, 0 to 1.
    pub red: f32,
    /// How far an element may jump sideways, in the 1080-line frame's
    /// pixels, easing to nothing at 1.0 s; 0 with less flashing.
    pub tear: f32,
    /// The tearing's frame, twenty a second.
    pub tear_frame: u32,
    /// CRITICAL DAMAGE's box, 0 to 1: blinking at 4 Hz from 0.15 s, steady
    /// from 1.0 s (fading in with less flashing), gone as the camera leaves.
    pub critical: f32,
    /// **The box's words**, by [`Death`]: CRITICAL DAMAGE, or EJECTING.
    pub words: &'static str,
    /// The camera has left the cockpit: the HUD draws nothing.
    pub gone: bool,
}

impl Failure {
    /// **How far element `i` jumps sideways this frame**, the board's: most
    /// frames some elements hold and the rest jump by up to the tearing's
    /// reach either way.
    #[must_use]
    pub fn offset(&self, i: usize) -> f32 {
        if self.tear <= 0.0 {
            return 0.0;
        }
        let (frame, i) = (f64::from(self.tear_frame), i as f64);
        if hash(frame * 3.0 + i) > 0.45 {
            ((hash(frame * 13.0 + i) - 0.5) * 2.0) as f32 * self.tear
        } else {
            0.0
        }
    }
}

/// **The Mech destroyed, `t` seconds after**, with less flashing or not.
/// The board's `dest()`: the crosshair and fire groups gone at 0.6 s, the
/// elements closing in turn from 0.6 to 1.3 s; the displays flickering off
/// and on until 0.6 s, then closing in turn by 1.2 s; the weapon lamps red
/// and dying one by one, CRITICAL blinking and POWER red until 1.6 s; the
/// keys stuttering out by 1.2 s.
#[must_use]
pub fn destroyed(t: f32, less_flashing: bool, death: Death) -> Boot {
    let t = t.max(0.0);
    let close = |at: f32| 1.0 - ramp(t, at, 0.3);
    let red = if less_flashing {
        ramp(t, 0.0, 0.3)
    } else {
        ramp(t, 0.0, 0.08)
    };
    let critical = if t >= DEATH_HOLD_SECONDS {
        0.0
    } else if less_flashing {
        ramp(t, 0.15, 0.3)
    } else if t >= 0.15 && (t >= 1.0 || ((t - 0.15) * 8.0).floor() as i32 % 2 == 0) {
        1.0
    } else {
        0.0
    };
    let screens = Screen::ALL.map(|screen| {
        let open = close(0.6 + screen.closes_at());
        let i = board_order(screen) as f64;
        Display {
            dark: open <= 0.0,
            open,
            self_test: None,
            reveal: 1.0,
            scan: 1.0,
            grow: 1.0,
            red,
            flicker: !less_flashing
                && t < 0.6
                && hash(f64::from((t * 12.0).floor()) * 7.0 + i) < 0.4,
        }
    });
    let mut lamps = [0.0; SWEPT];
    for (i, lamp) in lamps.iter_mut().enumerate().take(8) {
        let dies = 0.1 + 0.7 * hash(i as f64 + 3.0) as f32;
        *lamp = if t < dies { 1.0 } else { 0.0 };
    }
    if t < 1.6 {
        let lit = less_flashing || (t * 8.0).floor() as i32 % 2 == 0;
        lamps[CRITICAL_LAMP] = if lit { 1.0 } else { 0.0 };
        lamps[POWER_LAMP] = 1.0;
    }
    let keys = if less_flashing {
        1.0 - ramp(t, 0.0, 1.2)
    } else if t < 1.2 && hash(f64::from((t * 15.0).floor()) + 5.0) > 0.35 {
        1.0 - t / 1.2
    } else {
        0.0
    };
    Boot {
        t,
        hud: Hud {
            compass: close(0.8),
            lance: close(0.7),
            weapons: close(0.6),
            target: close(0.65),
            own: close(0.75),
            console: close(0.85),
            grow: 1.0,
            brackets: close(1.0),
            fill: 1.0,
            kph: close(0.9),
            heat: close(0.95),
            rows: usize::MAX,
            rows_gone: 0,
            running: t < 0.6,
            start_label: false,
            pulse: 0.0,
            shutdown: false,
            hold: None,
            failure: Some(Failure {
                red,
                tear: if less_flashing || t >= 1.0 {
                    0.0
                } else {
                    (1.0 - t) * 36.0
                },
                tear_frame: (t * 20.0) as u32,
                critical,
                words: death.words(t),
                gone: t >= DEATH_HOLD_SECONDS,
            }),
        },
        screens,
        lamps: Lamps {
            test: [0.0; SWEPT],
            own: [false; SWEPT],
            red: Some(lamps),
            armed: 0,
            arm_level: 0.0,
            keys,
        },
        less_flashing,
        switch: None,
    }
}

/// CRITICAL and POWER in the sweep's order.
const CRITICAL_LAMP: usize = 15;
const POWER_LAMP: usize = 18;

/// A display's place in the board's own list (`IDS`), which its random
/// picks go by.
fn board_order(screen: Screen) -> usize {
    match screen {
        Screen::HeatGauge => 0,
        Screen::SpeedGauge => 1,
        Screen::DashCentre => 2,
        Screen::DashLeft => 3,
        Screen::DashRight => 4,
        Screen::Stack => 5,
        Screen::Pad => 6,
    }
}

/// **The HUD's parts a mode switch can move**, as [`Hud`] names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Compass,
    Lance,
    Weapons,
    Target,
    Own,
    Console,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **All staging is done by 5.0 s, and the hold closes on running**:
    /// at 5.0 s every display is live and every element in but the
    /// crosshair; the brackets close on the running tick of a 6.0 s start
    /// and of an 8.0 s one, and not before.
    #[test]
    fn staging_ends_at_five_and_the_hold_closes_on_running() {
        for length in [6.0, 8.0] {
            let at_five = start_up(5.0, length, false, false, false);
            for screen in Screen::ALL {
                let d = at_five.screen(screen);
                assert!(!d.dark && d.open == 1.0 && d.reveal == 1.0, "{screen:?}");
                assert_eq!(d.self_test, None);
            }
            assert!(!at_five.hud.running && at_five.hud.start_label);
            assert_eq!(at_five.hud.rows, 8, "all eight lamps' rows by the hold");
            assert!(
                start_up(length - 0.01, length, false, false, false)
                    .hud
                    .fill
                    < 1.0
            );
            let run = start_up(length, length, false, false, false);
            assert!(run.hud.running && run.hud.fill == 1.0 && run.hud.pulse == 1.0);
            assert_eq!(run.lamps.arm_level, 1.0);
        }
    }

    /// **A warm restart has no lamp test and no self-test page**, the same
    /// staging otherwise; less flashing takes the pulse away and fades the
    /// lamp test in.
    #[test]
    fn a_warm_restart_and_less_flashing() {
        let warm = start_up(1.0, 7.0, false, false, true);
        assert!(warm.lamps.test.iter().all(|k| *k == 0.0));
        let testing = start_up(1.0, 7.0, false, false, false);
        assert!(testing.lamps.test.contains(&1.0));
        let heat = |warm| start_up(0.85, 7.0, false, false, warm).screen(Screen::HeatGauge);
        assert!(heat(false).self_test.is_some());
        // The HEAT box opens with KPH, warm or cold.
        for warm in [false, true] {
            for t in [0.0, 1.1, 1.3, 1.5] {
                let hud = start_up(t, 7.0, false, false, warm).hud;
                assert_eq!(hud.heat, hud.kph, "{t} {warm}");
            }
        }
        assert_eq!(heat(true).self_test, None);
        let gentle = start_up(0.31, 7.0, false, true, false);
        assert!(gentle.lamps.test[0] > 0.0 && gentle.lamps.test[0] < 1.0);
        assert_eq!(start_up(7.0, 7.0, false, true, false).hud.pulse, 0.0);
    }

    /// **The weapon rows come in with "and Weapons"**, one every 0.25 s
    /// from 3.2 s, each lamp arming at 40% with its row.
    #[test]
    fn the_weapon_rows_follow_the_word() {
        assert_eq!(start_up(3.19, 6.0, false, false, false).hud.rows, 0);
        assert_eq!(start_up(3.2, 6.0, false, false, false).hud.rows, 1);
        let late = start_up(4.45, 6.0, false, false, false);
        assert_eq!(late.hud.rows, 6);
        assert_eq!((late.lamps.armed, late.lamps.arm_level), (6, 0.4));
    }

    /// **The shutdown takes the whole HUD**, the HEAT box with KPH: at once the
    /// crosshair is gone and SHUTDOWN is up; the target display closes
    /// first and the heat gauge last; the rows drop from the foot 50 ms
    /// apart; the keys sink to 15%; SHUTDOWN and HEAT are left to the game.
    #[test]
    fn the_shutdown_takes_the_whole_hud() {
        let at_once = shut_down(0.0, Some(4.0), false);
        assert!(!at_once.hud.running && at_once.hud.shutdown);
        assert_eq!((at_once.hud.fill, at_once.hud.rows_gone), (1.0, 0));
        assert_eq!(shut_down(0.1, None, false).hud.rows_gone, 2);
        let d = |t, s| shut_down(t, None, false).screen(s);
        assert!(d(0.3, Screen::DashLeft).dark && !d(0.3, Screen::HeatGauge).dark);
        let dark = shut_down(0.85, None, false);
        for screen in Screen::ALL {
            assert!(dark.screen(screen).dark, "{screen:?}");
        }
        let h = dark.hud;
        for open in [
            h.compass, h.lance, h.weapons, h.console, h.kph, h.heat, h.brackets, h.fill,
        ] {
            assert_eq!(open, 0.0);
        }
        for t in [0.0, 0.25, 0.3, 0.4] {
            let hud = shut_down(t, Some(3.0), false).hud;
            assert_eq!(hud.heat, hud.kph, "{t}");
        }
        assert!((dark.lamps.keys - KEYS_SHUT).abs() < 1e-6);
        assert!(dark.lamps.own[SHUTDOWN_LAMP] && dark.lamps.own[HEAT_LAMP]);
        assert_eq!(dark.lamps.own.iter().filter(|o| **o).count(), 2);
    }

    /// **The mode switch in two halves**: what leaves closes by 0.15 s,
    /// what arrives opens by 0.30 s, the rest untouched; the dash's pages
    /// wipe out then in; the dimming goes the whole way.
    #[test]
    fn the_mode_switch_closes_then_opens() {
        let moved = |p| matches!(p, Part::Target | Part::Weapons);
        let at = |t| switching(t, moved, false);
        let start = at(0.0);
        assert_eq!((start.hud.target, start.hud.compass), (1.0, 1.0));
        let mid = at(0.1);
        assert!(mid.hud.target < 1.0 && mid.hud.weapons == mid.hud.target);
        assert_eq!(mid.hud.lance, 1.0);
        let turned = at(0.15);
        assert!(!turned.switch.unwrap().leaving_half());
        assert_eq!(turned.hud.target, 0.0, "the new half opens from nothing");
        let done = at(SWITCH_SECONDS);
        let s = done.switch.unwrap();
        assert_eq!(
            (done.hud.target, s.wipe_out, s.wipe_in, s.dim),
            (1.0, 1.0, 1.0, 1.0)
        );
        assert!(done.hud.running && done.lamps.keys == 1.0);
    }

    /// **The Mech destroyed**: red in 80 ms; the crosshair gone at 0.6 s;
    /// CRITICAL DAMAGE up by 1.0 s and gone as the camera leaves; every
    /// element and display closed by 1.3 s; POWER red until 1.6 s, then
    /// every lamp dark; the tearing still by 1.0 s; less flashing no
    /// tearing and no flicker.
    #[test]
    fn the_destruction_fails_the_cockpit() {
        let at = |t| destroyed(t, false, Death::Destroyed);
        let f = |t| at(t).hud.failure.unwrap();
        assert_eq!(f(0.08).red, 1.0);
        assert!(at(0.59).hud.running && !at(0.6).hud.running);
        assert_eq!(f(1.2).critical, 1.0);
        assert_eq!(f(DEATH_HOLD_SECONDS).critical, 0.0);
        assert_eq!(f(1.0).tear, 0.0);
        let closed = at(1.31);
        let h = closed.hud;
        for open in [
            h.compass, h.lance, h.weapons, h.target, h.own, h.console, h.brackets, h.kph, h.heat,
        ] {
            assert_eq!(open, 0.0);
        }
        for screen in Screen::ALL {
            assert!(closed.screen(screen).dark, "{screen:?}");
        }
        assert_eq!(at(1.5).lamps.red.unwrap()[POWER_LAMP], 1.0);
        assert!(at(1.6).lamps.red.unwrap().iter().all(|k| *k == 0.0));
        let gentle = destroyed(0.3, true, Death::Destroyed);
        assert_eq!(gentle.hud.failure.unwrap().tear, 0.0);
        assert!(gentle.screens.iter().all(|d| !d.flicker));
    }

    /// **The box's words by the cause** (the owner's): CRITICAL DAMAGE for a
    /// death, EJECTING from the start for the pilot's own eject, and for an
    /// auto-ejection CRITICAL DAMAGE for its first second, then EJECTING.
    #[test]
    fn an_ejection_says_ejecting() {
        let words = |death, t| destroyed(t, false, death).hud.failure.unwrap().words;
        assert_eq!(words(Death::Destroyed, 1.5), "CRITICAL DAMAGE");
        assert_eq!(words(Death::Ejected, 0.2), "EJECTING");
        assert_eq!(words(Death::Ejected, 1.5), "EJECTING");
        assert_eq!(words(Death::AutoEjected, 0.99), "CRITICAL DAMAGE");
        assert_eq!(words(Death::AutoEjected, 1.0), "EJECTING");
    }
}
