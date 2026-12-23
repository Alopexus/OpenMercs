//! **The lance's radial command overlay** (ADR 0231, plan item 3): the
//! Command Computer as one ring of sectors round the crosshair, in the
//! Enhanced HUD and in VR's, after the owner's Claude Design board
//! (`docs/design/radial-command/`, `radial-command-a.md` the spec).
//!
//! **Enhanced only, radial only.** Classic keeps the original's list and
//! keys exactly: nothing here runs unless the Enhanced HUD is up
//! (`enhanced_hud::enabled`) and [`LEVER`] is not `off`.
//!
//! **Presentation and input only.** The ring's levels are the list's own
//! (`CommandMenu` in `main.rs`): the lance (the list's root), a point's or
//! Command All's six orders, Change Formation's six; and a pick goes in as
//! the list's number key would (`Client::command_menu_number`), so the same
//! orders reach the simulation by the same path.
//!
//! - **Hold `B`** opens the lance ring; the mouse moves a virtual pointer and
//!   the sector under it is the one past the dead zone at its angle. A point's
//!   ring opens on a click (or the pad's A) only. On a second ring, letting
//!   go of `B` sends what is under the pointer; on the lance ring it closes
//!   without sending; in the dead zone it sends nothing.
//! - **A tap of `B`** (under [`TAP_SECONDS`]) leaves the ring open for a
//!   click, A or `Esc` (tap mode).
//! - **The pad**: its Command Computer binding (View + R3) opens the ring in
//!   tap mode; the right stick points once past half its travel; A opens or
//!   sends, B goes back or closes.
//! - **The second ring has BACK** in the slot the pilot came from, so a
//!   pointer still resting there is on BACK and nothing is sent by accident.
//! - **Unpickable**: a point nobody stands in, a destroyed lancemate (new),
//!   Attack and Defend My Target with nothing targeted (new: NO TARGET), a
//!   formation the mission did not load, everything with no lancemates.
//!
//! **Sizes are px on a 1080-line frame**, scaled by the frame's height,
//! centred on the frame's middle (the crosshair). **Three text sizes only**
//! ([`Size`]): the glyph atlas is shared with the cockpit's screens.

use crate::instrument::{Align, Canvas, Colour};
use mercs_sim::command_computer as cc;
use std::f32::consts::TAU;
use std::time::Instant;

/// **`MERCS_RADIAL`**: `off` (or `0`) gives the Enhanced HUD the
/// Command Computer's list again, as before ADR 0231; on by default.
pub const LEVER: &str = "MERCS_RADIAL";
/// **`MERCS_RADIAL_OUTER`**: the ring's outer radius, px on a 1080-line
/// frame, 130 to 170 (the board's lever); 146 by default.
pub const OUTER_LEVER: &str = "MERCS_RADIAL_OUTER";
/// **`MERCS_RADIAL_GROUND`**: the sectors' ground alpha, 0 to 0.8; 0.43
/// by default on the desktop and 0.55 in the headset. `0` draws no ground.
pub const GROUND_LEVER: &str = "MERCS_RADIAL_GROUND";
/// **`MERCS_RADIAL_DEAD_ZONE`**: the dead zone's radius, px, 20 to 56; 40
/// by default. The pad's stick points past this share of twice it, half
/// its travel at the default.
pub const DEAD_ZONE_LEVER: &str = "MERCS_RADIAL_DEAD_ZONE";
/// **`MERCS_RADIAL_VR_SCALE`**: the ring's size in the headset, 0.75 to
/// 1.5; 1 by default (the board suggests 1.25 above 70 degrees of HUD).
pub const VR_SCALE_LEVER: &str = "MERCS_RADIAL_VR_SCALE";

/// A tap of `B` shorter than this leaves the ring open (tap mode).
pub const TAP_SECONDS: f32 = 0.2;
/// The opening's grow, 0.9 to 1, and the text after it.
pub const GROW_SECONDS: f32 = 0.1;
/// The mouse's counts to the pointer's px (1080-line frame).
pub const MOUSE_GAIN: f32 = 0.25;
/// Sectors on the lance ring and on a second ring (BACK and six).
pub const LANCE_SECTORS: usize = 6;
pub const SECOND_SECTORS: usize = 7;

/// **`MERCS_SELFTEST_RADIAL=<ring>,<sector>[,pad]`**: a self-test's still
/// with the ring open (Enhanced only): `<ring>` is `lance`, `all`,
/// `point2`..`point5` or `formation`, `<sector>` the sector index the
/// pointer rests on (0 is BACK on a second ring) or `-` for none, and `pad`
/// the pad's prompts.
pub const SELFTEST_LEVER: &str = "MERCS_SELFTEST_RADIAL";

/// [`SELFTEST_LEVER`]'s words: the ring, the pointer, and the pad's.
#[must_use]
pub fn selftest(given: &str) -> Option<(Level, [f32; 2], bool)> {
    let mut parts = given.split(',').map(str::trim);
    let level = match parts.next()? {
        "lance" => Level::Lance,
        "all" => Level::Orders(cc::ALL_POINTS),
        "formation" => Level::Formations,
        point => Level::Orders(cc::slot_for_point_number(
            point.strip_prefix("point")?.parse().ok()?,
        )?),
    };
    let (count, start) = level.ring();
    let pointer = match parts.next() {
        None | Some("-" | "") => [
            24.0 * 200f32.to_radians().sin(),
            -24.0 * 200f32.to_radians().cos(),
        ],
        Some(k) => {
            let k: usize = k.parse().ok().filter(|k| *k < count)?;
            #[allow(clippy::cast_precision_loss)]
            let a = start + TAU / count as f32 * k as f32;
            [80.0 * a.sin(), -80.0 * a.cos()]
        }
    };
    Some((level, pointer, parts.next() == Some("pad")))
}

/// **The pad's buttons the open ring takes from the flight**: the
/// Command Computer list's (the D-pad, A, B, Menu) and the shoulders, so A
/// does not jump, B does not take the next target and the fire groups do
/// not fire. The right stick is the pointer.
pub const PAD_BUTTONS: [crate::pad::PadButton; 11] = {
    use crate::pad::PadButton as B;
    [
        B::DPadUp,
        B::DPadDown,
        B::DPadLeft,
        B::DPadRight,
        B::South,
        B::East,
        B::Menu,
        B::LeftBumper,
        B::RightBumper,
        B::LeftTrigger,
        B::RightTrigger,
    ]
};

/// The ring's inner radius, the gap between sectors, and the dead zone's.
const INNER: f32 = 60.0;
const GAP: f32 = 4.0;
const SPOKE_FROM: f32 = 26.0;

/// The board's colours: the HUD's green, its dim (.38) and unlit (.14), the
/// ink on a lit sector, amber, red, yellow.
const GREEN: Colour = crate::enhanced_hud::GREEN;
const DIM: Colour = crate::enhanced_hud::DIM;
const UNLIT: Colour = crate::enhanced_hud::UNLIT;
const INK: Colour = [4, 22, 10, 255];
const AMBER: Colour = crate::enhanced_hud::AMBER;
const RED: Colour = crate::enhanced_hud::RED;
const DEAD_INK: Colour = [255, 60, 48, 191];
const LIT_FILL: Colour = [61, 226, 92, 217];
const WHITE: Colour = [255, 255, 255, 255];

/// **The three text sizes**, px on a 1080-line frame (the board's L, M, S),
/// rounded to whole pixels at the frame's height. A lit sector changes its
/// fill and ink, never its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// A point's number, ALL.
    L,
    /// Header names, BACK, the order a let-go sends.
    M,
    /// Chassis, order words, details, hints.
    S,
}

impl Size {
    #[must_use]
    pub fn px(self, s: f32) -> f32 {
        let base = match self {
            Self::L => 30.0,
            Self::M => 24.0,
            Self::S => 20.0,
        };
        (base * s).round()
    }
}

/// **The levers** ([`LEVER`] and the rest), read once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Levers {
    pub on: bool,
    pub outer: f32,
    pub ground: Option<f32>,
    pub dead_zone: f32,
    pub vr_scale: f32,
}

impl Default for Levers {
    fn default() -> Self {
        Self::from(|_| None)
    }
}

impl Levers {
    /// From a lookup of the environment's words.
    pub fn from(get: impl Fn(&str) -> Option<String>) -> Self {
        let number = |name: &str, low: f32, high: f32| {
            get(name)
                .and_then(|word| word.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(low, high))
        };
        Self {
            on: !get(LEVER).is_some_and(|word| matches!(word.trim(), "off" | "0")),
            outer: number(OUTER_LEVER, 130.0, 170.0).unwrap_or(146.0),
            ground: number(GROUND_LEVER, 0.0, 0.8),
            dead_zone: number(DEAD_ZONE_LEVER, 20.0, 56.0).unwrap_or(40.0),
            vr_scale: number(VR_SCALE_LEVER, 0.75, 1.5).unwrap_or(1.0),
        }
    }

    /// The process's, from its environment, once.
    pub fn get() -> Self {
        static LEVERS: std::sync::OnceLock<Levers> = std::sync::OnceLock::new();
        *LEVERS.get_or_init(|| {
            let levers = Self::from(|name| std::env::var(name).ok());
            if levers != Self::default() {
                println!("radial: levers {levers:?}");
            }
            levers
        })
    }

    fn ground_alpha(&self, vr: bool) -> f32 {
        self.ground.unwrap_or(if vr { 0.55 } else { 0.43 })
    }
}

/// **Whether the Command Computer is the radial**: under the Enhanced HUD
/// and with [`LEVER`] on; never under Classic, whatever the levers say.
#[must_use]
pub fn active(enhanced: bool, levers: Levers) -> bool {
    enhanced && levers.on
}

/// **Which ring is showing**: the lance (the list's root), one point's or
/// Command All's orders (a formation slot, or `cc::ALL_POINTS`), or Change
/// Formation's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Lance,
    Orders(i32),
    Formations,
}

impl Level {
    /// How many sectors, and the middle of the first (BACK on a second
    /// ring), radians clockwise from twelve o'clock.
    #[must_use]
    pub fn ring(self) -> (usize, f32) {
        let step = TAU / LANCE_SECTORS as f32;
        #[allow(clippy::cast_precision_loss)]
        match self {
            Self::Lance => (LANCE_SECTORS, 0.0),
            _ => (SECOND_SECTORS, self.came_from() as f32 * step),
        }
    }

    /// **The lance sector a second ring was opened from**, where its BACK
    /// stands: Command All 0, Point n at n - 1, Change Formation 5.
    #[must_use]
    pub fn came_from(self) -> usize {
        match self {
            Self::Lance => 0,
            Self::Orders(slot) if slot == cc::ALL_POINTS => 0,
            Self::Orders(slot) => usize::try_from(slot).unwrap_or(0).min(4),
            Self::Formations => 5,
        }
    }

    /// **The list's number key for a sector** (`Client::command_menu_number`):
    /// on the lance ring 1 (Command All) to 6 (Change Formation); on a
    /// point's ring the order's command, 1 to 6; on Change Formation's the
    /// list's row, 2 to 7. `None` for BACK.
    #[must_use]
    pub fn number(self, index: usize) -> Option<u8> {
        let index = u8::try_from(index).ok()?;
        match self {
            Self::Lance => (index < 6).then_some(index + 1),
            Self::Orders(_) => (1..=6).contains(&index).then_some(index),
            Self::Formations => (1..=6).contains(&index).then_some(index + 1),
        }
    }
}

/// **The sector under `pointer`** (px from the centre, y down) on `level`'s
/// ring: by its angle, beyond `dead_zone`; `None` inside it.
#[must_use]
pub fn sector_at(pointer: [f32; 2], level: Level, dead_zone: f32) -> Option<usize> {
    let r = pointer[0].hypot(pointer[1]);
    if !r.is_finite() || r <= dead_zone {
        return None;
    }
    let (count, start) = level.ring();
    #[allow(clippy::cast_precision_loss)]
    let step = TAU / count as f32;
    let angle = pointer[0].atan2(-pointer[1]);
    let along = (angle - start + step / 2.0).rem_euclid(TAU);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(((along / step) as usize).min(count - 1))
}

/// **What one lancemate shows**: formation slot `k + 1` for `mates[k]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mate {
    pub filled: bool,
    pub destroyed: bool,
    pub chassis: String,
    pub pilot: String,
    /// The lance list's reckoning, 0 to 1.
    pub health: f32,
    /// The order last given, an index into `cc::COMMANDS`.
    pub command: usize,
    /// Its status word, `cc::STATUS`.
    pub status: &'static str,
    pub engage: bool,
}

/// **What the ring is drawn from and picks against**, built fresh each
/// frame from the runtime and the HUD's lance.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Situation {
    pub mates: [Mate; 4],
    /// Whether the player has a target locked (`Pilot::lock`): Attack and
    /// Defend My Target take it, and the runtime refuses them without.
    pub has_target: bool,
    /// Formation templates the mission loaded (`formation_count`).
    pub formations: usize,
    pub formation: Option<usize>,
}

impl Situation {
    fn alive(&self, k: usize) -> bool {
        self.mates.get(k).is_some_and(|m| m.filled && !m.destroyed)
    }

    fn any_alive(&self) -> bool {
        self.commanded_together().next().is_some()
    }

    /// No lancemate at all: NO STAR MATES, every sector unlit.
    #[must_use]
    pub fn no_mates(&self) -> bool {
        self.mates.iter().all(|m| !m.filled)
    }

    /// **The lancemates *Command All* reaches**: the aerotech at the leader's
    /// slot is no part of it, as the walk has it (`cc::refusal`).
    fn commanded_together(&self) -> impl Iterator<Item = &Mate> {
        let reached = usize::try_from(cc::LEADER_SLOT - 1).unwrap_or(0);
        let mates = self.mates.iter().take(reached);
        mates.filter(|m| m.filled && !m.destroyed)
    }

    /// What `slot` is called: the hired aerotech by what he is (`RULE` 149),
    /// a lancemate by his point's number.
    fn point_name(&self, slot: i32) -> String {
        let mate = usize::try_from(slot - 1).ok();
        let mate = mate.and_then(|k| self.mates.get(k));
        if slot == cc::LEADER_SLOT && mate.is_some_and(|mate| mate.filled) {
            "AEROTECH".to_owned()
        } else {
            format!("POINT {}", cc::point_number(slot))
        }
    }

    /// **Whether a sector can be picked.** Unpickable sectors draw unlit and
    /// a click, A or let-go on them sends nothing.
    #[must_use]
    pub fn pickable(&self, level: Level, index: usize) -> bool {
        match level {
            Level::Lance => match index {
                0 => self.any_alive(),
                1..=4 => self.alive(index - 1),
                5 => self.formations > 0 && !self.no_mates(),
                _ => false,
            },
            Level::Orders(slot) => {
                if index == 0 {
                    return true;
                }
                let living = if slot == cc::ALL_POINTS {
                    self.any_alive()
                } else {
                    usize::try_from(slot - 1).is_ok_and(|k| self.alive(k))
                };
                let Some(order) = cc::ORDERS.get(index.wrapping_sub(1)) else {
                    return false;
                };
                // An aerotech takes his two orders and no other (`RULE` 149).
                living
                    && (slot != cc::LEADER_SLOT || cc::leader_takes(order.state))
                    && (self.has_target || order.target != cc::Aim::PlayersTarget)
            }
            Level::Formations => {
                index == 0
                    || (1..=cc::SELECTABLE_FORMATIONS).contains(&index)
                        && index - 1 < self.formations
            }
        }
    }
}

/// How the ring was opened and is worked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// `B` held since then: letting go picks or closes.
    Held(Instant),
    /// Open with nothing held: a click, A or `Esc`.
    Tap,
}

/// **The ring's own state**, beside the list's level (`CommandMenu`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Radial {
    pub mode: Mode,
    /// The virtual pointer, px on a 1080-line frame from the centre.
    pub pointer: [f32; 2],
    pub opened: Instant,
    /// Whether the pad points (its prompts in the footer).
    pub pad: bool,
}

impl Default for Radial {
    fn default() -> Self {
        Self::opened(Mode::Tap, Instant::now(), false)
    }
}

/// **What a press or let-go does**: nothing, open a second ring by the
/// list's number, send the list's number, back to the lance, or close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Nothing,
    Open(u8),
    Send(u8),
    Back,
    Close,
}

impl Radial {
    #[must_use]
    pub fn opened(mode: Mode, now: Instant, pad: bool) -> Self {
        Self {
            mode,
            pointer: [0.0, 0.0],
            opened: now,
            pad,
        }
    }

    /// **The mouse's motion** in counts: the pointer moves, kept within
    /// twice the dead zone so a turn of the hand changes its angle.
    pub fn mouse(&mut self, delta: (f64, f64), dead_zone: f32) {
        if delta == (0.0, 0.0) {
            return;
        }
        #[allow(clippy::cast_possible_truncation)]
        let moved = [
            self.pointer[0] + delta.0 as f32 * MOUSE_GAIN,
            self.pointer[1] + delta.1 as f32 * MOUSE_GAIN,
        ];
        self.pointer = clamp_to(moved, 2.0 * dead_zone);
        self.pad = false;
    }

    /// **The pad's right stick** (`[x, y]`, up positive): the pointer is
    /// the stick, its whole travel twice the dead zone, so half its travel
    /// is the dead zone's edge. A stick near rest leaves a mouse's pointer
    /// alone.
    pub fn stick(&mut self, right: [f32; 2], dead_zone: f32) {
        let travel = right[0].hypot(right[1]);
        if !travel.is_finite() || (travel < 0.2 && !self.pad) {
            return;
        }
        let reach = 2.0 * dead_zone;
        self.pointer = clamp_to([right[0] * reach, -right[1] * reach], reach);
        self.pad = true;
    }

    /// **`B` let go**: `true` when it was a tap, which leaves the ring open
    /// in tap mode; otherwise the caller picks with [`on_release`].
    pub fn tapped(&mut self, now: Instant) -> bool {
        match self.mode {
            Mode::Held(since) if now.duration_since(since).as_secs_f32() < TAP_SECONDS => {
                self.mode = Mode::Tap;
                true
            }
            Mode::Held(_) => false,
            Mode::Tap => true,
        }
    }
}

fn clamp_to(p: [f32; 2], reach: f32) -> [f32; 2] {
    let r = p[0].hypot(p[1]);
    if r > reach && r > 0.0 {
        [p[0] / r * reach, p[1] / r * reach]
    } else {
        p
    }
}

/// **Letting go of `B`** after a hold: on a second ring, the sector under the
/// pointer is sent if it can be; anything else closes.
#[must_use]
pub fn on_release(situation: &Situation, level: Level, sector: Option<usize>) -> Pick {
    match (level, sector) {
        (Level::Lance, _) | (_, None | Some(0)) => Pick::Close,
        (_, Some(index)) if situation.pickable(level, index) => {
            level.number(index).map_or(Pick::Close, Pick::Send)
        }
        _ => Pick::Close,
    }
}

/// **A click, or the pad's A**: opens a point's ring, sends an order, or
/// BACK; nothing on an unpickable sector or in the dead zone.
#[must_use]
pub fn on_click(situation: &Situation, level: Level, sector: Option<usize>) -> Pick {
    let Some(index) = sector else {
        return Pick::Nothing;
    };
    if level != Level::Lance && index == 0 {
        return Pick::Back;
    }
    if !situation.pickable(level, index) {
        return Pick::Nothing;
    }
    match (level, level.number(index)) {
        (Level::Lance, Some(number)) => Pick::Open(number),
        (_, Some(number)) => Pick::Send(number),
        _ => Pick::Nothing,
    }
}

/// **`Esc`, or the pad's B**: a second ring back to the lance; the lance
/// ring closed.
#[must_use]
pub fn on_back(level: Level) -> Pick {
    if level == Level::Lance {
        Pick::Close
    } else {
        Pick::Back
    }
}

/// **The overlay, as one frame shows it.**
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub situation: &'a Situation,
    pub level: Level,
    pub radial: &'a Radial,
    pub levers: Levers,
    /// In the headset: brighter, the picked sector lifted, a white spoke.
    pub vr: bool,
    pub now: Instant,
}

/// One piece of the header or footer line.
#[derive(Debug, Clone, PartialEq)]
enum Span {
    Word(String, Size, Colour),
    /// A pad button's name in a pill.
    Key(&'static str),
    /// The pad's stick: where it points, as a share of its travel.
    Gauge,
}

/// One line of a sector's label.
#[derive(Debug, Clone, PartialEq)]
enum Line {
    Word(String, Size, Option<Colour>),
    /// Engage at Will's square and its ON or OFF.
    Toggle(bool),
    /// A formation's five dots.
    Glyph(usize),
}

fn word(text: impl Into<String>, size: Size, colour: Colour) -> Span {
    Span::Word(text.into(), size, colour)
}

fn line(text: impl Into<String>, size: Size) -> Line {
    Line::Word(text.into(), size, None)
}

/// The formations' upper-case names.
fn formation_name(index: usize) -> String {
    cc::FORMATIONS
        .get(index)
        .copied()
        .unwrap_or(cc::NO_FORMATION)
        .to_ascii_uppercase()
}

/// **A formation's five dots**, in its 28 by 20 box (the board's).
const DOTS: [[[f32; 2]; 5]; 6] = [
    [
        [24.0, 1.0],
        [18.0, 5.0],
        [12.0, 9.0],
        [6.0, 13.0],
        [0.0, 17.0],
    ],
    [
        [0.0, 1.0],
        [6.0, 5.0],
        [12.0, 9.0],
        [18.0, 13.0],
        [24.0, 17.0],
    ],
    [
        [0.0, 9.0],
        [6.0, 9.0],
        [12.0, 9.0],
        [18.0, 9.0],
        [24.0, 9.0],
    ],
    [
        [12.0, 0.0],
        [12.0, 4.0],
        [12.0, 8.0],
        [12.0, 12.0],
        [12.0, 16.0],
    ],
    [
        [12.0, 1.0],
        [7.0, 7.0],
        [17.0, 7.0],
        [2.0, 13.0],
        [22.0, 13.0],
    ],
    [
        [12.0, 1.0],
        [5.0, 8.0],
        [19.0, 8.0],
        [9.0, 15.0],
        [15.0, 15.0],
    ],
];

/// An order's sector words (the board's).
fn order_lines(index: usize, engage: bool) -> Vec<Line> {
    match index {
        1 => vec![
            line("ENGAGE", Size::S),
            line("AT WILL", Size::S),
            Line::Toggle(engage),
        ],
        2 => vec![line("ATTACK", Size::S), line("MY TARGET", Size::S)],
        3 => vec![line("JOIN", Size::S), line("FORMATION", Size::S)],
        4 => vec![line("DEFEND", Size::S), line("MY TARGET", Size::S)],
        5 => vec![line("DISENGAGE", Size::S)],
        _ => vec![line("SHUTDOWN", Size::S)],
    }
}

fn order_name(index: usize) -> String {
    cc::ORDERS
        .get(index.wrapping_sub(1))
        .map_or(String::new(), |o| o.menu_label.to_ascii_uppercase())
}

/// What one sector shows.
struct Sector {
    lines: Vec<Line>,
    pickable: bool,
    destroyed: bool,
    /// The health arc's share and colour.
    health: Option<(f32, Colour)>,
    /// The amber mark: the last order, or the formation in force.
    marked: bool,
}

fn sectors(f: &Frame<'_>) -> Vec<Sector> {
    let s = f.situation;
    let none = s.no_mates();
    match f.level {
        Level::Lance => (0..LANCE_SECTORS)
            .map(|i| {
                let pickable = !none && s.pickable(Level::Lance, i);
                let mut sector = Sector {
                    lines: Vec::new(),
                    pickable,
                    destroyed: false,
                    health: None,
                    marked: false,
                };
                sector.lines = match i {
                    0 => vec![line("COMMAND", Size::S), line("ALL", Size::L)],
                    5 => {
                        let mut lines = Vec::new();
                        if let Some(current) = s.formation.filter(|c| *c < DOTS.len()) {
                            lines.push(Line::Glyph(current));
                        }
                        lines.push(line("FORMATION", Size::S));
                        lines
                    }
                    _ => {
                        let mate = &s.mates[i - 1];
                        if mate.destroyed {
                            sector.destroyed = true;
                            vec![
                                line((i + 1).to_string(), Size::L),
                                line("DESTROYED", Size::S),
                            ]
                        } else if mate.filled {
                            let share = mate.health.clamp(0.0, 1.0);
                            sector.health = Some((share, health_colour(share)));
                            vec![
                                line((i + 1).to_string(), Size::L),
                                line(mate.chassis.to_ascii_uppercase(), Size::S),
                            ]
                        } else {
                            vec![line("NOT", Size::S), line("AVAILABLE", Size::S)]
                        }
                    }
                };
                sector
            })
            .collect(),
        Level::Orders(slot) => {
            let all = slot == cc::ALL_POINTS;
            let mates: Vec<&Mate> = if all {
                s.commanded_together().collect()
            } else {
                usize::try_from(slot - 1)
                    .ok()
                    .and_then(|k| s.mates.get(k))
                    .into_iter()
                    .collect()
            };
            let engage = !mates.is_empty() && mates.iter().all(|m| m.engage);
            // The last order, where every point it speaks for shares it.
            let last = mates
                .first()
                .map(|m| m.command)
                .filter(|c| mates.iter().all(|m| m.command == *c));
            (0..SECOND_SECTORS)
                .map(|i| {
                    let mut lines = if i == 0 {
                        vec![
                            line("BACK", Size::M),
                            line(
                                if all {
                                    "ALL".to_owned()
                                } else {
                                    s.point_name(slot)
                                },
                                Size::S,
                            ),
                        ]
                    } else {
                        order_lines(i, engage)
                    };
                    let needs = cc::ORDERS
                        .get(i.wrapping_sub(1))
                        .is_some_and(|o| o.target == cc::Aim::PlayersTarget);
                    if needs && !s.has_target {
                        lines.push(Line::Word("NO TARGET".into(), Size::S, Some(AMBER)));
                    }
                    Sector {
                        lines,
                        pickable: s.pickable(f.level, i),
                        destroyed: false,
                        health: None,
                        marked: i > 0 && last == Some(i),
                    }
                })
                .collect()
        }
        Level::Formations => (0..SECOND_SECTORS)
            .map(|i| {
                let lines = if i == 0 {
                    vec![line("BACK", Size::M), line("FORMATION", Size::S)]
                } else {
                    let name = formation_name(i - 1);
                    let mut lines = vec![Line::Glyph(i - 1)];
                    match name.split_once(' ') {
                        Some((first, rest)) => {
                            lines.push(line(first, Size::S));
                            lines.push(line(rest, Size::S));
                        }
                        None => lines.push(line(name, Size::S)),
                    }
                    lines
                };
                Sector {
                    lines,
                    pickable: s.pickable(f.level, i),
                    destroyed: false,
                    health: None,
                    marked: i > 0 && s.formation == Some(i - 1),
                }
            })
            .collect(),
    }
}

/// **The lance list's band** (`enhanced_hud`'s armour colours), so a sector
/// reads as its row there does.
fn health_colour(share: f32) -> Colour {
    if share >= 0.6 {
        GREEN
    } else if share >= 0.25 {
        crate::enhanced_hud::YELLOW
    } else {
        RED
    }
}

/// **The header and footer lines** (the spec's *What each part shows*).
fn lines(f: &Frame<'_>, hovered: Option<usize>) -> (Vec<Span>, Vec<Span>) {
    let s = f.situation;
    let held = matches!(f.radial.mode, Mode::Held(_));
    let pad = f.radial.pad;
    let close = if held {
        "LET GO TO CLOSE"
    } else {
        "ESC TO CLOSE"
    };
    if f.level == Level::Lance && s.no_mates() {
        let footer = if pad {
            vec![Span::Key("B"), word("CLOSE", Size::S, GREEN)]
        } else {
            vec![word(format!("NOTHING TO ORDER · {close}"), Size::S, DIM)]
        };
        return (vec![word("NO STAR MATES", Size::M, AMBER)], footer);
    }
    let pickable = hovered.is_some_and(|i| s.pickable(f.level, i));
    match f.level {
        Level::Lance => {
            let header = match hovered {
                None => vec![word("COMMAND COMPUTER", Size::S, DIM)],
                Some(0) => vec![word("COMMAND ALL", Size::M, GREEN)],
                Some(5) => vec![
                    word("CHANGE FORMATION", Size::M, GREEN),
                    word(
                        format!(
                            "CURRENT FORM: {}",
                            s.formation.map_or(formation_name(6), formation_name)
                        ),
                        Size::S,
                        DIM,
                    ),
                ],
                Some(i) => {
                    let mate = &s.mates[i - 1];
                    let mut header = vec![word(s.point_name(i as i32), Size::M, GREEN)];
                    if mate.filled {
                        header.push(word(
                            format!(
                                "{} · {}",
                                mate.chassis.to_ascii_uppercase(),
                                mate.pilot.to_ascii_uppercase()
                            ),
                            Size::S,
                            GREEN,
                        ));
                    }
                    header.push(word(format!("F{}", i + 1), Size::S, DIM));
                    header
                }
            };
            let footer = if pad {
                let mut footer = Vec::new();
                if let Some(i) = hovered.filter(|_| pickable) {
                    let what = match i {
                        0 => "OPEN COMMAND ALL".to_owned(),
                        5 => "OPEN FORMATION".to_owned(),
                        _ => format!("OPEN POINT {}", i + 1),
                    };
                    footer.extend([Span::Key("A"), word(what, Size::S, GREEN)]);
                }
                footer.extend([Span::Key("B"), word("CLOSE", Size::S, GREEN)]);
                footer.insert(0, Span::Gauge);
                footer
            } else {
                match hovered {
                    Some(i @ 1..=4) => {
                        let mate = &s.mates[i - 1];
                        if mate.destroyed {
                            vec![word("DESTROYED", Size::S, RED)]
                        } else if !mate.filled {
                            vec![word("NOT AVAILABLE", Size::S, DIM)]
                        } else {
                            let share = mate.health.clamp(0.0, 1.0);
                            #[allow(clippy::cast_possible_truncation)]
                            let percent = (share * 100.0).round() as i32;
                            vec![
                                word(format!("{percent}%"), Size::S, health_colour(share)),
                                word(
                                    format!(
                                        "· LAST: {} · {}",
                                        cc::COMMANDS
                                            .get(mate.command)
                                            .copied()
                                            .unwrap_or("No Cmd")
                                            .to_ascii_uppercase(),
                                        mate.status.to_ascii_uppercase()
                                    ),
                                    Size::S,
                                    GREEN,
                                ),
                            ]
                        }
                    }
                    Some(_) if pickable => vec![word("CLICK TO OPEN", Size::S, DIM)],
                    Some(5) => vec![word("NO FORMATIONS LOADED", Size::S, DIM)],
                    _ if held => vec![word(
                        "POINT AT A SECTOR · LET GO IN THE MIDDLE TO SEND NOTHING",
                        Size::S,
                        DIM,
                    )],
                    _ => vec![word(
                        "POINT AT A SECTOR · CLICK TO OPEN · ESC TO CLOSE",
                        Size::S,
                        DIM,
                    )],
                }
            };
            (header, footer)
        }
        Level::Orders(_) | Level::Formations => {
            let header = match f.level {
                Level::Orders(slot) if slot == cc::ALL_POINTS => {
                    vec![word("COMMAND ALL", Size::M, GREEN)]
                }
                Level::Orders(slot) => {
                    let mate = usize::try_from(slot - 1)
                        .ok()
                        .and_then(|k| s.mates.get(k))
                        .cloned()
                        .unwrap_or_default();
                    vec![
                        word(s.point_name(slot), Size::M, GREEN),
                        word(
                            format!(
                                "{} · {}",
                                mate.chassis.to_ascii_uppercase(),
                                mate.pilot.to_ascii_uppercase()
                            ),
                            Size::S,
                            GREEN,
                        ),
                        word(mate.status.to_ascii_uppercase(), Size::S, GREEN),
                    ]
                }
                _ => vec![
                    word("CURRENT FORM:", Size::S, DIM),
                    word(
                        s.formation.map_or(formation_name(6), formation_name),
                        Size::M,
                        GREEN,
                    ),
                ],
            };
            let all = matches!(f.level, Level::Orders(slot) if slot == cc::ALL_POINTS);
            let sent = |i: usize| match f.level {
                Level::Formations => formation_name(i - 1),
                _ if all => format!("{} · ALL", order_name(i)),
                _ => order_name(i),
            };
            let footer = match hovered {
                Some(0) if pad => vec![Span::Key("A"), word("BACK", Size::S, GREEN)],
                Some(0) if held => vec![word("CLICK: BACK · LET GO TO CLOSE", Size::S, DIM)],
                Some(0) => vec![word("CLICK: BACK TO THE LANCE", Size::S, DIM)],
                Some(i) if pickable => {
                    let mut footer = if pad {
                        vec![Span::Key("A")]
                    } else if held {
                        vec![word("LET GO TO SEND", Size::S, DIM)]
                    } else {
                        vec![word("CLICK TO SEND", Size::S, DIM)]
                    };
                    footer.push(word(sent(i), Size::M, GREEN));
                    if pad {
                        footer.extend([Span::Key("B"), word("BACK", Size::S, GREEN)]);
                    }
                    footer
                }
                Some(i) if f.level != Level::Formations && !s.has_target && matches!(i, 2 | 4) => {
                    vec![word("NO TARGET: SELECT ONE, THEN ORDER", Size::S, AMBER)]
                }
                Some(_) => vec![word("NOT AVAILABLE", Size::S, DIM)],
                None if pad => vec![Span::Gauge, Span::Key("B"), word("BACK", Size::S, GREEN)],
                None if held => vec![word("LET GO IN THE MIDDLE TO SEND NOTHING", Size::S, DIM)],
                None => vec![word("POINT AT AN ORDER · ESC: BACK", Size::S, DIM)],
            };
            (header, footer)
        }
    }
}

/// **Draw the overlay** on `canvas`, centred on its middle, sized by its
/// height (and in the headset by the VR scale lever).
pub fn draw(canvas: &mut Canvas<'_>, f: &Frame<'_>) {
    let (w, h) = (canvas.size.0 as f32, canvas.size.1 as f32);
    let s = h / 1080.0 * if f.vr { f.levers.vr_scale } else { 1.0 };
    let centre = [w / 2.0, h / 2.0];
    let age = f
        .now
        .saturating_duration_since(f.radial.opened)
        .as_secs_f32();
    let grown = (age / GROW_SECONDS).clamp(0.0, 1.0);
    let k = s * (0.9 + 0.1 * grown);
    let texts = grown >= 1.0;
    let outer = f.levers.outer;
    let dead = f.levers.dead_zone;
    let alpha = f.levers.ground_alpha(f.vr);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ground = |share: f32| -> Colour { [6, 40, 16, (alpha * share * 255.0).round() as u8] };
    let (count, start) = f.level.ring();
    #[allow(clippy::cast_precision_loss)]
    let step = TAU / count as f32;
    let half = step / 2.0;
    let hovered = sector_at(f.radial.pointer, f.level, dead);
    let none = f.level == Level::Lance && f.situation.no_mates();
    let (heavier, glow_width, glow_alpha) = if f.vr {
        (1.0, 12.0, 89)
    } else {
        (0.0, 8.0, 56)
    };
    let rim: (Colour, f32) = if f.vr {
        ([0, 0, 0, 140], 1.5)
    } else {
        ([0, 0, 0, 77], 1.0)
    };
    let label_r = (INNER + outer) / 2.0;
    let at = |c: [f32; 2], r: f32, a: f32| [c[0] + r * k * a.sin(), c[1] - r * k * a.cos()];

    for (i, sector) in sectors(f).iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let mid = start + i as f32 * step;
        let lit = hovered == Some(i);
        let off = none || !sector.pickable;
        // In the headset the picked sector lifts 6 px outward.
        let c = if f.vr && lit && !off {
            at(centre, 6.0, mid)
        } else {
            centre
        };
        let (fill, stroke, width, ink) = match (lit, off) {
            (true, false) => (LIT_FILL, GREEN, 2.5 + heavier, INK),
            (true, true) => (ground(0.55), DIM, 2.5 + heavier, DIM),
            (false, true) => (ground(0.55), UNLIT, 1.5 + heavier, DIM),
            (false, false) => (ground(1.0), DIM, 1.5 + heavier, GREEN),
        };
        let ink = if sector.destroyed { DEAD_INK } else { ink };
        let band = |canvas: &mut Canvas<'_>, stroke_width: f32, colour: Colour| {
            canvas.sector(
                c,
                INNER * k,
                outer * k,
                mid,
                half,
                GAP / 2.0 * k,
                stroke_width,
                colour,
            );
        };
        if lit && !off {
            band(canvas, glow_width * s, [61, 226, 92, glow_alpha]);
        }
        if fill[3] > 0 {
            band(canvas, 0.0, fill);
        }
        band(canvas, width * s, stroke);
        // The health arc at the inner edge, butt ended (round ends drawn
        // in by half the width).
        if let Some((share, colour)) = sector.health.filter(|_| !none) {
            let r = 66.0;
            let inset = GAP / 2.0 / r + 0.02;
            let span = (2.0 * half - 2.0 * inset) * share;
            let cap = 2.0 / r;
            if span > 2.0 * cap {
                let colour = if lit && colour == GREEN { INK } else { colour };
                canvas.arc(
                    c,
                    r * k,
                    4.0 * s,
                    mid - half + inset + cap,
                    span - 2.0 * cap,
                    colour,
                );
            }
        }
        if sector.marked {
            let r = outer - 5.0;
            let cap = 2.5 / r;
            canvas.arc(
                c,
                r * k,
                5.0 * s,
                mid - 0.4 * half + cap,
                0.8 * half - 2.0 * cap,
                AMBER,
            );
        }
        let label = at(c, label_r, mid);
        if sector.destroyed {
            for (a, b) in [
                ([-30.0, -30.0], [30.0, 30.0]),
                ([30.0, -30.0], [-30.0, 30.0]),
            ] {
                canvas.line(
                    [label[0] + a[0] * k, label[1] + a[1] * k],
                    [label[0] + b[0] * k, label[1] + b[1] * k],
                    3.0 * s,
                    RED,
                );
            }
        }
        if texts {
            label_lines(canvas, label, &sector.lines, s, ink, lit && !off, rim);
        }
    }

    // The dead zone, dotted 3 on 6.
    let r = dead * k;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let dashes = ((TAU * r) / (9.0 * k)).round().max(8.0) as usize;
    #[allow(clippy::cast_precision_loss)]
    for d in 0..dashes {
        let a = d as f32 * TAU / dashes as f32;
        let cap = 0.75 * s / r;
        canvas.arc(
            centre,
            r,
            1.5 * s,
            a + cap,
            (3.0 * k / r - 2.0 * cap).max(0.001),
            DIM,
        );
    }

    // The pointer's spoke.
    let p = f.radial.pointer;
    let reach = p[0].hypot(p[1]);
    if reach > 0.5 {
        let deflect = (reach / (2.0 * dead)).min(1.0);
        let a = p[0].atan2(-p[1]);
        let colour = match (deflect >= 0.5, f.vr) {
            (true, true) => WHITE,
            (true, false) => GREEN,
            _ => DIM,
        };
        let tip = at(centre, (SPOKE_FROM + 40.0 * deflect).min(58.0), a);
        canvas.line(at(centre, SPOKE_FROM, a), tip, 3.0 * s, colour);
        canvas.disc(tip, 4.5 * s, colour);
    }

    if texts {
        let (header, footer) = lines(f, hovered);
        let deflect = (reach / (2.0 * dead)).min(1.0);
        let gauge = (p[0].atan2(p[1]), deflect);
        strip(
            canvas,
            [centre[0], centre[1] - 165.0 * s],
            &header,
            s,
            ground(1.0),
            rim,
            gauge,
        );
        strip(
            canvas,
            [centre[0], centre[1] + 165.0 * s],
            &footer,
            s,
            ground(1.0),
            rim,
            gauge,
        );
    }
}

/// A word with the board's rim.
fn say(
    canvas: &mut Canvas<'_>,
    at: [f32; 2],
    size: f32,
    text: &str,
    colour: Colour,
    rim: (Colour, f32),
    align: Align,
) -> f32 {
    canvas.text_rimmed(at, size, text, colour, rim.0, rim.1, align)
}

/// **A sector's words**, stacked and centred on `centre`.
#[allow(clippy::too_many_arguments)]
fn label_lines(
    canvas: &mut Canvas<'_>,
    centre: [f32; 2],
    lines: &[Line],
    s: f32,
    ink: Colour,
    lit: bool,
    rim: (Colour, f32),
) {
    let height = |l: &Line| match l {
        Line::Word(_, size, _) => size.px(s) + 2.0 * s,
        Line::Toggle(_) => Size::S.px(s) + 2.0 * s,
        Line::Glyph(_) => 22.0 * s,
    };
    let total: f32 = lines.iter().map(height).sum();
    let mut top = centre[1] - total / 2.0;
    // No rim under ink on a lit sector: it is dark on green.
    let rim = if lit { ([0, 0, 0, 0], 0.0) } else { rim };
    for l in lines {
        let tall = height(l);
        let middle = top + tall / 2.0;
        match l {
            Line::Word(text, size, colour) => {
                let px = size.px(s);
                let rise = canvas.atlas.cap_height(px) / 2.0;
                say(
                    canvas,
                    [centre[0], middle + rise],
                    px,
                    text,
                    colour.unwrap_or(ink),
                    rim,
                    Align::Centre,
                );
            }
            Line::Toggle(on) => {
                let px = Size::S.px(s);
                let text = if *on { "ON" } else { "OFF" };
                let box_side = 11.0 * s;
                let across = box_side + 5.0 * s + canvas.atlas.width(px, text);
                let left = centre[0] - across / 2.0;
                let square = [
                    left,
                    middle - box_side / 2.0,
                    left + box_side,
                    middle + box_side / 2.0,
                ];
                if *on {
                    canvas.fill_rect(square, 0.0, ink);
                }
                canvas.stroke_rect(square, 2.0 * s, 0.0, ink);
                let rise = canvas.atlas.cap_height(px) / 2.0;
                say(
                    canvas,
                    [left + box_side + 5.0 * s, middle + rise],
                    px,
                    text,
                    ink,
                    rim,
                    Align::Left,
                );
            }
            Line::Glyph(index) => {
                let corner = [centre[0] - 14.0 * s, top];
                for [x, y] in DOTS[(*index).min(DOTS.len() - 1)] {
                    canvas.disc(
                        [corner[0] + (x + 2.0) * s, corner[1] + (y + 2.0) * s],
                        2.0 * s,
                        ink,
                    );
                }
            }
        }
        top += tall;
    }
}

/// **The header or footer**: its spans on a ground 30 high, centred on
/// `centre`.
fn strip(
    canvas: &mut Canvas<'_>,
    centre: [f32; 2],
    spans: &[Span],
    s: f32,
    ground: Colour,
    rim: (Colour, f32),
    gauge: (f32, f32),
) {
    if spans.is_empty() {
        return;
    }
    let small = Size::S.px(s);
    let width = |canvas: &Canvas<'_>, span: &Span| match span {
        Span::Word(text, size, _) => canvas.atlas.width(size.px(s), text),
        Span::Key(name) => (canvas.atlas.width(small, name) + 10.0 * s).max(26.0 * s),
        Span::Gauge => 26.0 * s,
    };
    let gaps = 10.0 * s * (spans.len() - 1) as f32;
    let across: f32 = spans.iter().map(|span| width(canvas, span)).sum::<f32>() + gaps;
    let half = across / 2.0 + 12.0 * s;
    canvas.fill_rect(
        [
            centre[0] - half,
            centre[1] - 15.0 * s,
            centre[0] + half,
            centre[1] + 15.0 * s,
        ],
        0.0,
        ground,
    );
    let mut x = centre[0] - across / 2.0;
    for span in spans {
        let wide = width(canvas, span);
        match span {
            Span::Word(text, size, colour) => {
                let px = size.px(s);
                let rise = canvas.atlas.cap_height(px) / 2.0;
                say(
                    canvas,
                    [x, centre[1] + rise],
                    px,
                    text,
                    *colour,
                    rim,
                    Align::Left,
                );
            }
            Span::Key(name) => {
                let pill = [x, centre[1] - 11.0 * s, x + wide, centre[1] + 11.0 * s];
                canvas.stroke_rect(pill, 2.0 * s, 11.0 * s, GREEN);
                let rise = canvas.atlas.cap_height(small) / 2.0;
                say(
                    canvas,
                    [x + wide / 2.0, centre[1] + rise],
                    small,
                    name,
                    GREEN,
                    rim,
                    Align::Centre,
                );
            }
            Span::Gauge => {
                let c = [x + 13.0 * s, centre[1]];
                canvas.circle(c, 11.0 * s, 1.5 * s, GREEN);
                canvas.circle(c, 5.5 * s, 1.5 * s, DIM);
                let (a, deflect) = gauge;
                canvas.disc(
                    [
                        c[0] + 8.0 * s * deflect * a.sin(),
                        c[1] + 8.0 * s * deflect * a.cos(),
                    ],
                    3.0 * s,
                    WHITE,
                );
            }
        }
        x += wide + 10.0 * s;
    }
}

#[cfg(test)]
#[path = "radial_command_tests.rs"]
mod tests;
