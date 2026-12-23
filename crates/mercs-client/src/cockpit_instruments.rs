//! **The cockpit's instruments, driven by the game** (ADR 0044;
//! `docs/PLAN_COCKPIT_INTERIOR.md`, step 5, its first part: the wiring).
//! Presentation only: it reads the HUD's state, the lance's orders and the
//! pilot's controls, and nothing reads it back.
//!
//! **By the layout's names** (`cockpit_layout.py`'s `as`): each placed
//! instrument's channels are `<placement>/<the kit's channel>` and its
//! screen `SCREEN_<placement>`, so the two annunciator panels, the two
//! gauges and the two medium displays are driven apart. What each shows is
//! the owner's (2026-09-28, the plan's step 5):
//!
//! - **`dash`, the dash's annunciators**, in the kit's order (the top row
//!   left to right, then the bottom): HEAT, SHUTDOWN, JUMP JETS, MISSILE
//!   LOCK, CRITICAL, AMMO, MASC, POWER ([`dash_lamp`]).
//! - **`weapons`, the left wall's annunciators**: the chassis's first eight
//!   weapons in its own order, green ready or firing, amber recycling,
//!   red out of ammunition, dark for no weapon, the selected one blinking
//!   ([`weapon_lamp`]).
//!   A destroyed weapon waits for the damage summary (step 8).
//! - **`stack`, the centre stack's four lamps**: the lance's orders, ENGAGE
//!   AT WILL, ATTACK, DEFEND, FORMATION, steady while every lancemate holds
//!   one and blinking while only some do ([`LanceOrders`]).
//! - **`heat` and `speed`, the digital gauges**: the heat against the last
//!   threshold in the kit's green-to-red segments; the throttle's share in
//!   green, amber in reverse; each gauge's number its value.
//! - **`stick/stick_ready`**: lit while a weapon is ready.
//! - **The throttle's lever** at the throttle, on the quadrant's scale, and
//!   **the stick's grip** leaning with the turn, the torso's tilt and pan.
//!
//! **The displays** (`dash_centre` the radar, `dash_left` the target,
//! `dash_right` the Mech's damage, `stack` the lance, `keypad` the target's
//! inspection) show **labelled stand-ins** here, the assignment and a live
//! line, and the gauges the kit's seven segments. **Under the Enhanced HUD**
//! every one carries the pages designed with it
//! (`docs/PLAN_ENHANCED_HUD.md`, E6; `crate::enhanced_hud`): the dash's
//! three stepped by `F9` to `F11`, the stack, the scratchpad and the two
//! gauges in the first board's style.
//!
//! **Every screen and legend is drawn by the instrument canvas**
//! (`crate::instrument`, the Enhanced HUD's step E2), in its own pixels,
//! and handed to the device as its packed instances, which draws them into
//! the interior's screen atlas and makes its finer levels again. A screen
//! is redrawn only when its instances change, and every one when the device
//! uploads the interior again.
//!
//! `MERCS_COCKPIT_INSTRUMENTS=off` leaves every lamp as the kit authored it
//! and the controls at rest; `MERCS_COCKPIT_LAMP_TEST=1` lights every lamp
//! the game drives in its lit colour, as a cockpit's lamp test does.
use crate::hardware::interior::{AUTHORED, MAX_CHANNELS, WARNING_CHANNEL};
use crate::instrument::{Align, Canvas, Colour, GlyphAtlas};
use crate::remake_cockpit::Interior;
use mercs_render::hud::{
    HEAT_THRESHOLDS, HeatWarning, HudState, Lifecycle, ReticleKind, WEAPON_SLOTS, WeaponPhase,
};
use std::sync::Arc;

/// The lamps' colours, linear: a lamp authored in one colour is lit in
/// another at its brightest component (`hardware::interior::powered`).
const GREEN: [f32; 3] = [0.10, 1.0, 0.25];
const AMBER: [f32; 3] = [1.0, 0.45, 0.03];
const RED: [f32; 3] = [1.0, 0.08, 0.04];
/// A lamp off: its lens faintly, in a neutral grey whatever colour it
/// lights in. The kit's unlit strength against its lit one (0.15 of 2.2,
/// 0.07) stood out in a dark cockpit, the owner, 2026-10-30: a fifth of it.
const OFF: [f32; 4] = [0.6, 0.6, 0.55, 0.015];
/// A gauge's segment off: the kit's 0.05 of 1.1, in its own colour.
const SEGMENT_OFF: f32 = 0.045;
/// The mission clock's rate, ticks a second.
const TICKS_PER_SECOND: f32 = 181.0;

/// **The throttle's scale** (`cockpit_kit.throttle`): the lever's angle on
/// the quadrant, degrees from upright, at full reverse, at zero (the red
/// gate) and at full ahead; and where the kit built it.
const THROTTLE_REVERSE: f32 = -30.0;
const THROTTLE_ZERO: f32 = -15.0;
const THROTTLE_FULL: f32 = 30.0;
const THROTTLE_AT_REST: f32 = 5.0;
/// **The stick's lean**, degrees at full input: to the side with the turn,
/// fore and aft with the torso's tilt, twisted with its pan; and how fast it
/// follows, a share of the way each second.
const STICK_SIDE: f32 = 12.0;
const STICK_TILT: f32 = 10.0;
const STICK_TWIST: f32 = 8.0;
const STICK_FOLLOW: f32 = 12.0;

/// **The lance's orders**, for the stack's lamps: how many lancemates stand
/// in the player's lance points, and how many of them hold each of the
/// stack's four (ENGAGE AT WILL, ATTACK, DEFEND, FORMATION); and each point's row for the stand-in, its number,
/// its order and what it is doing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LanceOrders {
    pub points: usize,
    pub holding: [usize; 4],
    pub rows: Vec<(i32, &'static str, &'static str)>,
}

/// The dash's pages and whether the mode being left dims, during a mode
/// switch ([`Readings::switched_from`]).
pub type SwitchedFrom = (
    Option<[(crate::cockpit_modes::Page, usize, usize); 3]>,
    bool,
);

/// **What the instruments read** this frame.
#[derive(Debug, Clone)]
pub struct Readings {
    pub hud: HudState,
    /// The ground about the player for the dash radar's contours, where the
    /// mission has any (`crate::topography`).
    pub ground: Option<crate::topography::Ground>,
    /// A contact of `hud.contacts` each, the mission tick it first came
    /// within the radar's reach, for the dash radar's detection rings.
    pub detected: [Option<i32>; mercs_render::hud::CONTACTS],
    /// **What the dash's three displays show** (left, centre, right): each
    /// one's page, where it stands among its mode's pages and how many
    /// there are (`crate::cockpit_modes::page`); `None` without the
    /// Enhanced HUD, whose displays keep their stand-ins.
    pub pages: Option<[(crate::cockpit_modes::Page, usize, usize); 3]>,
    /// The Quiet cockpit's pages are dimmed.
    pub dim: bool,
    /// The combat log, newest first (`crate::combat_log`).
    pub log: Vec<crate::combat_log::Entry>,
    pub lance: LanceOrders,
    /// The pilot's controls, `-1..=1`: the turn, the torso's pan and tilt.
    pub turn: f32,
    pub torso_pan: f32,
    pub torso_tilt: f32,
    /// The mission clock in ticks, which the blinking goes by.
    pub tick: i32,
    /// **The reactor's start-up while one runs** (E9, `crate::boot`): the
    /// displays opening, the lamp test, the keys' glow; `None` otherwise.
    pub boot: Option<crate::boot::Boot>,
    /// **During a mode switch** (E9, part 3), the dash's pages and the
    /// dimming of the mode being left.
    pub switched_from: Option<SwitchedFrom>,
    /// **The ORDNANCE page's picture was captured this frame**
    /// ([`CockpitInstruments::ordnance_feed_rect`]): its missile is in
    /// flight and the device kept the view.
    pub ordnance_feed: bool,
    /// **Which pages sensor damage blanks** this frame, as the original's
    /// panes are blanked (`Client::page_blanks_for`); and, only under
    /// [`original_page_static`], the static they show in their place,
    /// `SNOWCLR`'s frame in the HUD's colours. With it `None`, a blanked
    /// page loses its signal in the screen shader instead.
    pub blanks: PageBlanks,
    pub snow: Option<Snow>,
    /// **The blows the player took since the last frame** (E6, stage 3),
    /// which shake the displays ([`hit_strength`]).
    pub hits: Vec<mercs_sim::mission_runtime::PlayerHit>,
    /// **The share of the Mech's structure gone** (E6, stage 4;
    /// `MechState::structure_lost_share`), which wears the displays
    /// ([`worn`]).
    pub structure_lost: f32,
    /// **How close a PPC passed the Mech this frame** (`bolts::passing`, `0`
    /// to `1`), which takes the displays' signal as a lighter hit does
    /// ([`PPC_NEAR_SHARE`]).
    pub ppc_near: f32,
    /// **The comms panel's state** (the Commando's overhead): the mission's
    /// channel, a radio line heard, an order sent.
    pub radio: Radio,
    /// **How many times each of the dash's page keys was stepped** (`F9`,
    /// `F10`, `F11`: `Client::mfd_steps`), for the Clan band's pages
    /// (`crate::clan_pages::shown`), which choose their own at none.
    pub band_steps: [u8; 3],
    /// **Whether the jump jets fired on the last update**
    /// (`MechState::jets_firing`), for the Clan band's jets indicator.
    pub jets_firing: bool,
    /// **The tick the jets' fuel ran out under them**, held for the Clan
    /// band's warning: the instruments latch it
    /// (`crate::clan_pages::JetsWatch`); a caller leaves it `None`.
    pub jets_spent_at: Option<i32>,
    /// **How far each of the Clan band's cards is across to its wing**,
    /// the own Mech's then the target's, 0 in its MFD corner and 1 with its
    /// wing: the instruments latch it (`crate::clan_pages::Sweep`); a caller
    /// leaves it `None`, each card where its wing's page puts it.
    pub band_sweep: Option<[f32; 2]>,
    /// **Shut down by the heat** (`HeatState::shut_down`), not by the
    /// pilot's key, for the Clan band's light bar: steady red until the
    /// Mech restarts, where the pilot's own power-down fades it out
    /// (`crate::clan_pages::bar_state`).
    pub heat_shut_down: bool,
    /// **The heat override's cook-off can come** (`crate::clan_pages::cook_off_due`),
    /// for the Clan band's light bar.
    pub cook_off: bool,
}

/// **The comms panel's state** (the owner, 2026-10-30): the mission's
/// channel ([`radio_channel`]); `receiving` while the voice channel speaks
/// a radio line (the mission's own or a lancemate's, not the Mech's
/// computer); `transmitting` for [`TRANSMIT_TICKS`] after the pilot sends
/// the lance an order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Radio {
    pub channel: u16,
    pub receiving: bool,
    pub transmitting: bool,
}

/// How long TX shows after an order, ticks (a second and a half).
pub const TRANSMIT_TICKS: i32 = 272;

/// **A mission's radio channel**, 100 to 199, from its scene's name, the
/// same every time the mission is flown. Presentation only, and invented:
/// the original has no radio channels.
#[must_use]
pub fn radio_channel(scene: &str) -> u16 {
    let hash = scene
        .to_ascii_lowercase()
        .bytes()
        .fold(0x811c_9dc5u32, |h, b| {
            (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
        });
    100 + (hash % 100) as u16
}

/// **How worn the displays are** (E6, stage 4; the owner's choices: by
/// structure lost, nothing below about a quarter): `0` until
/// [`WEAR_FROM`] of the structure is gone, `1` at [`WEAR_FULL`].
fn worn(structure_lost: f32) -> f32 {
    ((structure_lost - WEAR_FROM) / (WEAR_FULL - WEAR_FROM)).clamp(0.0, 1.0)
}

const WEAR_FROM: f32 = 0.25;
const WEAR_FULL: f32 = 0.75;
/// The time between a worn display's faults, seconds on average: a
/// display just worn has one every six seconds, a wreck's one every half
/// second; the draw spreads each between half and one and a half of that.
const WEAR_INTERVAL_SECONDS: [f32; 2] = [6.0, 0.5];
/// **A fault**: a horizontal sync tear most of the time — a band of the
/// display moved sideways ([`WEAR_TEAR`], a share of the width, more as
/// the wear grows), held for [`WEAR_TEAR_SECONDS`] — and otherwise a
/// flicker, the picture dropping to [`WEAR_FLICKER_SHOWN`] of itself for
/// [`WEAR_FLICKER_SECONDS`]. Under less flashing there is no flicker and
/// half as many tears.
const WEAR_TEAR_SHARE: f32 = 0.7;
const WEAR_TEAR: [f32; 2] = [0.03, 0.15];
const WEAR_TEAR_SECONDS: [f32; 2] = [0.06, 0.3];
const WEAR_FLICKER_SHOWN: [f32; 2] = [0.15, 0.6];
const WEAR_FLICKER_SECONDS: [f32; 2] = [0.03, 0.12];
/// And the displays' standing noise at full wear: the lines a little
/// deeper and the rows unsteady all the time.
const WEAR_NOISE: f32 = 0.2;

/// **One display's faults as its wear brings them**, on its own stream.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Wear {
    started: bool,
    next: f32,
    tear_left: f32,
    tear: f32,
    tear_at: f32,
    flicker_left: f32,
    shown: f32,
    draws: Glitches,
}

/// What a display's wear does to it this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Worn {
    tear: f32,
    tear_at: f32,
    shown: f32,
}

impl Wear {
    fn new(seed: u32) -> Self {
        Self {
            started: false,
            next: 0.0,
            tear_left: 0.0,
            tear: 0.0,
            tear_at: 0.0,
            flicker_left: 0.0,
            shown: 1.0,
            draws: Glitches::new(seed ^ 0x5EED),
        }
    }

    /// The display `elapsed` seconds on at `wear` (`0` to `1`): calm while
    /// unworn; once worn, the first fault within one interval and each next
    /// half to one and a half intervals after the last.
    fn step(&mut self, wear: f32, elapsed: f32, less_flashing: bool) -> Worn {
        let calm = Worn {
            tear: 0.0,
            tear_at: 0.0,
            shown: 1.0,
        };
        if wear <= 0.0 {
            self.started = false;
            self.tear_left = 0.0;
            self.flicker_left = 0.0;
            return calm;
        }
        let mean =
            WEAR_INTERVAL_SECONDS[0] + (WEAR_INTERVAL_SECONDS[1] - WEAR_INTERVAL_SECONDS[0]) * wear;
        let mean = if less_flashing { mean * 2.0 } else { mean };
        if !self.started {
            self.started = true;
            self.next = self.draws.between([0.0, mean]);
            return calm;
        }
        self.tear_left -= elapsed;
        self.flicker_left -= elapsed;
        self.next -= elapsed;
        if self.next <= 0.0 {
            self.next = self.draws.between([0.5 * mean, 1.5 * mean]);
            if less_flashing || self.draws.between([0.0, 1.0]) < WEAR_TEAR_SHARE {
                let size = self.draws.between(WEAR_TEAR) * (0.5 + wear);
                let side = if self.draws.between([0.0, 1.0]) < 0.5 {
                    -1.0
                } else {
                    1.0
                };
                self.tear = size * side;
                self.tear_at = self.draws.between([0.05, 0.95]);
                self.tear_left = self.draws.between(WEAR_TEAR_SECONDS);
            } else {
                self.shown = self.draws.between(WEAR_FLICKER_SHOWN);
                self.flicker_left = self.draws.between(WEAR_FLICKER_SECONDS);
            }
        }
        Worn {
            tear: if self.tear_left > 0.0 { self.tear } else { 0.0 },
            tear_at: self.tear_at,
            shown: if self.flicker_left > 0.0 {
                self.shown
            } else {
                1.0
            },
        }
    }
}

/// **How hard a frame's blows shake the displays** (E6, stage 3; the
/// owner's "every hit, scaled"): their damage summed — a splash's eight
/// shares are one blow's — over [`HIT_FULL_DAMAGE`], **a PPC's twice** for
/// its damage ([`mercs_sim::mission_runtime::PlayerHit::charged`]), held
/// to one. A medium laser's 5 is a quarter; an AC/20's 20 or a PPC's 10
/// the whole.
pub(crate) fn hit_strength(hits: &[mercs_sim::mission_runtime::PlayerHit]) -> f32 {
    let weight: f32 = hits
        .iter()
        .map(|hit| hit.damage * if hit.charged() { 2.0 } else { 1.0 })
        .sum();
    (weight / HIT_FULL_DAMAGE).clamp(0.0, 1.0)
}

/// The damage in one frame that shakes the displays fully, and how fast
/// the shaking settles: a share `1/e` of it left after this many seconds,
/// so a full shake is gone in about a second and a half.
const HIT_FULL_DAMAGE: f32 = 20.0;
const HIT_SETTLE_SECONDS: f32 = 0.5;
/// Under less flashing (E8) the shaking's noise at this share: its specks
/// and row jitter are the flicker.
const HIT_CALM_SHARE: f32 = 0.5;

/// The displays' shaking `elapsed` seconds on, with `struck` added: what
/// was left settles, the new blow adds to it, one at most.
fn shaken(level: f32, struck: f32, elapsed: f32) -> f32 {
    (level * (-elapsed / HIT_SETTLE_SECONDS).exp() + struck).min(1.0)
}

/// **The pages the original's sensor damage reaches on the cockpit's
/// displays** (`docs/behavior/hud.md`, *What a blank pane shows*): the
/// target page, as the target pane (mode 8) is blanked, and the ORDNANCE
/// page, as a pane showing the weapon view (mode 7) is. The radar, the
/// damage and the rest never blank, as the original's never do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PageBlanks {
    /// The original's verdict this frame, its blink drawn afresh every
    /// frame (about one frame in three blank in state 1, and the target
    /// pane's two flags make it one in two): the classic static's.
    pub target: bool,
    pub ordnance: bool,
    /// **The signal the page's element leaves it**, this project's look's.
    pub target_signal: Signal,
    pub ordnance_signal: Signal,
}

/// **What sensor damage leaves a page's signal**, by its element's state
/// as the original's pane dispatch reads it: state 1 the original's blink,
/// shown here as now and then a glitch ([`Glitches`]); state 2 drawn, as the
/// original draws it; above 2 lost.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Signal {
    #[default]
    Clear,
    Flutter,
    Lost,
}

impl Signal {
    #[must_use]
    pub fn of_state(state: i16) -> Self {
        match state {
            1 => Self::Flutter,
            state if state > 2 => Self::Lost,
            _ => Self::Clear,
        }
    }
}

/// One frame of the blank pane's static, `width` by `height`, sRGB
/// pixels, four bytes each, top row first; and which frame it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snow {
    pub frame: usize,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Readings {
    /// **The readings as the mode being left had them**, during a switch.
    fn before_switch(&self) -> Option<(Readings, crate::boot::Switch)> {
        let switch = self.boot.and_then(|b| b.switch)?;
        let (pages, dim) = self.switched_from?;
        let mut before = self.clone();
        before.pages = pages;
        before.dim = dim;
        before.switched_from = None;
        Some((before, switch))
    }
}

/// **A screen drawn again**: its rectangle, its instances and panels
/// packed, and how many of its instances are its still ground (K8,
/// `crate::radar_map::canvas`; 0 for none).
pub type Drawn = ([u32; 4], Vec<u8>, Vec<u8>, usize);

/// What the instruments hand the device for a frame: each channel's light,
/// the screens redrawn (a rectangle of the screen atlas, and the canvas's
/// instances and panels for it, packed) and the interior's parts placed
/// about the eye.
pub struct Frame<'a> {
    pub channels: Vec<[f32; 4]>,
    pub drawn: Vec<Drawn>,
    /// The dash's 3D models (E5), each over its screen, drawn after it.
    pub dolls: Vec<mercs_render::device::InteriorDoll<'a>>,
    /// The ORDNANCE page's captured picture, over its screen, after it.
    pub feeds: Vec<mercs_render::device::InteriorFeed>,
    /// Screens written as pixels rather than drawn: a blanked page's static,
    /// its rectangle and its sRGB pixels.
    pub pixels: Vec<([u32; 4], Vec<u8>)>,
    pub parts: [[[f32; 4]; 3]; 4],
    /// **The displays' scanlines and each display's state** (E6's
    /// *Scanlines and damage on the displays*), drawn by the interior's
    /// screen shader over every display's page, the lamps' legends left
    /// clear.
    pub scanlines: mercs_render::device::InteriorScanlines,
    pub screen_effects: Vec<mercs_render::device::InteriorScreenEffect>,
    /// **The cockpit's sparks and smoke** ([`sparked`], [`smoke_of`]).
    pub damage: mercs_render::device::InteriorDamage,
}

/// **How hard a blow throws sparks** (the owner's, 2026-10-02: a blow heavy
/// enough to shake the displays throws sparks from a console, more for a
/// bigger blow; at high damage most): the displays' measure of the frame's
/// blows ([`hit_strength`]), weighed by the wear, a fresh Mech's at
/// [`SPARK_UNWORN`] of a wreck's; a burst from [`SPARK_FROM`]. So a fresh
/// Mech sparks from ten points of damage in a frame, a wreck from four.
#[must_use]
pub(crate) fn sparked(strength: f32, wear: f32) -> f32 {
    let burst = strength * (SPARK_UNWORN + (1.0 - SPARK_UNWORN) * wear.clamp(0.0, 1.0));
    if burst >= SPARK_FROM {
        burst.min(1.0)
    } else {
        0.0
    }
}

const SPARK_UNWORN: f32 = 0.4;
const SPARK_FROM: f32 = 0.2;
/// How long a burst is drawn for, seconds: its longest spark's life and a
/// little.
const SPARK_SECONDS: f32 = 0.8;

/// **How thick the smoke is** at `wear`: none until it is well worn,
/// rising to the thin most at a wreck.
#[must_use]
pub(crate) fn smoke_of(wear: f32) -> f32 {
    let t = ((wear - SMOKE_FROM) / (1.0 - SMOKE_FROM)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

const SMOKE_FROM: f32 = 0.6;

/// `MERCS_COCKPIT_SMOKE=<scale>`: the smoke thicker or thinner, `0` none,
/// to `2`; for the owner's flight.
fn smoke_lever() -> f32 {
    std::env::var("MERCS_COCKPIT_SMOKE")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .map_or(1.0, |v| v.clamp(0.0, 2.0))
}

/// **What the red warning light shows** (the owner's, 2026-10-02; the
/// original shows nothing in the cockpit for the heat or the damage,
/// `docs/behavior/heat.md`, *The shutdown cue*): the heat first, then the
/// damage. Under the Enhanced HUD only.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Warning {
    Off,
    /// Shut down (by the heat or the key, or not yet started): a dim glow.
    ShutDown,
    /// The shutdown sequence, the latch held and not overridden: a strobe,
    /// the HEAT annunciator with it.
    Strobe,
    /// The shutdown overridden: a slow pulse.
    Overridden,
    /// Past the warning band (65), a steady glow rising to the latch (80),
    /// this share of the way.
    Heat(f32),
    /// Heavily damaged (the displays fully worn): a slow pulse, the
    /// CRITICAL annunciator with it.
    Damaged,
}

pub(crate) fn warning_of(hud: &HudState, wear: f32) -> Warning {
    match (hud.lifecycle, hud.heat_warning) {
        (Lifecycle::Dead, _) => Warning::Off,
        (Lifecycle::Shutdown, _) => Warning::ShutDown,
        (_, HeatWarning::Imminent) => Warning::Strobe,
        (_, HeatWarning::Overridden) => Warning::Overridden,
        _ if hud.heat >= HEAT_THRESHOLDS[1] => Warning::Heat(
            ((hud.heat - HEAT_THRESHOLDS[1]) / (HEAT_THRESHOLDS[2] - HEAT_THRESHOLDS[1]))
                .clamp(0.0, 1.0),
        ),
        _ if wear >= 1.0 => Warning::Damaged,
        _ => Warning::Off,
    }
}

/// The steady glow's level, past the band and at the latch.
const WARNING_GLOW: [f32; 2] = [0.08, 0.4];
/// The strobe: flashes a second, the share of each lit, and its level lit
/// and between.
const WARNING_STROBE_HZ: f32 = 3.0;
const WARNING_STROBE_LIT: f32 = 0.4;
const WARNING_STROBE: [f32; 2] = [0.1, 1.0];
/// Shut down, a dim glow.
const WARNING_SHUT_DOWN: f32 = 0.12;
/// The slow pulses: overridden, its period and its range; heavily
/// damaged, its period and its peak.
const WARNING_OVERRIDDEN_SECONDS: f32 = 1.25;
const WARNING_OVERRIDDEN: [f32; 2] = [0.25, 0.7];
const WARNING_DAMAGED_SECONDS: f32 = 2.0;
const WARNING_DAMAGED: f32 = 0.6;
/// Under less flashing every pulse and the strobe hold at these.
const WARNING_CALM_STROBE: f32 = 0.6;
const WARNING_CALM_OVERRIDDEN: f32 = 0.45;
const WARNING_CALM_DAMAGED: f32 = 0.3;

/// **The light's level `seconds` on**, and how lit its annunciator's pulse
/// is (`1` lit, toward `0` between).
pub(crate) fn warning_level(warning: Warning, seconds: f32, less_flashing: bool) -> (f32, f32) {
    let tau = std::f32::consts::TAU;
    match warning {
        Warning::Off => (0.0, 1.0),
        Warning::ShutDown => (WARNING_SHUT_DOWN, 1.0),
        Warning::Heat(share) => (
            WARNING_GLOW[0] + (WARNING_GLOW[1] - WARNING_GLOW[0]) * share,
            1.0,
        ),
        Warning::Strobe if less_flashing => (WARNING_CALM_STROBE, 1.0),
        Warning::Strobe => {
            let lit = (seconds * WARNING_STROBE_HZ).fract() < WARNING_STROBE_LIT;
            if lit {
                (WARNING_STROBE[1], 1.0)
            } else {
                (WARNING_STROBE[0], 0.15)
            }
        }
        Warning::Overridden if less_flashing => (WARNING_CALM_OVERRIDDEN, 1.0),
        Warning::Overridden => {
            let pulse = 0.5 - 0.5 * (tau * seconds / WARNING_OVERRIDDEN_SECONDS).cos();
            (
                WARNING_OVERRIDDEN[0] + (WARNING_OVERRIDDEN[1] - WARNING_OVERRIDDEN[0]) * pulse,
                1.0,
            )
        }
        Warning::Damaged if less_flashing => (WARNING_CALM_DAMAGED, 1.0),
        Warning::Damaged => {
            let pulse = (std::f32::consts::PI * seconds / WARNING_DAMAGED_SECONDS)
                .sin()
                .powi(2);
            (WARNING_DAMAGED * pulse, 0.25 + 0.75 * pulse)
        }
    }
}

/// `MERCS_WARNING_LIGHT=<scale>`: the red warning light brighter or dimmer,
/// `0` none, to `3`; for the owner's flight.
fn warning_light_lever() -> f32 {
    std::env::var("MERCS_WARNING_LIGHT")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .map_or(1.0, |v| v.clamp(0.0, 3.0))
}

/// `MERCS_SELFTEST_WARNING=<shutdown|strobe|overridden|heat|damaged>[,<seconds>]`:
/// that warning shown at that moment of its pulse (`heat` at the latch),
/// for a render.
fn held_warning() -> Option<(Warning, f32)> {
    let given = std::env::var("MERCS_SELFTEST_WARNING").ok()?;
    let mut parts = given.split(',');
    let warning = match parts.next()?.trim() {
        "shutdown" => Warning::ShutDown,
        "strobe" => Warning::Strobe,
        "overridden" => Warning::Overridden,
        "heat" => Warning::Heat(1.0),
        "damaged" => Warning::Damaged,
        _ => return None,
    };
    let at = parts
        .next()
        .and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(0.05);
    Some((warning, at))
}

/// `MERCS_SELFTEST_RADIO=<rx|tx|both>`: the comms panel's RX, TX or both
/// shown, for a render (a self-test hears no radio and sends no orders).
#[must_use]
pub fn held_radio() -> (bool, bool) {
    match std::env::var("MERCS_SELFTEST_RADIO")
        .as_deref()
        .map(str::trim)
    {
        Ok("rx") => (true, false),
        Ok("tx") => (false, true),
        Ok("both") => (true, true),
        _ => (false, false),
    }
}

/// `MERCS_SELFTEST_SPARKS=<seconds>`: a full burst held that many seconds
/// in, for a render (a self-test composes at one tick).
fn held_sparks() -> Option<f32> {
    std::env::var("MERCS_SELFTEST_SPARKS")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
}

/// **The displays' ambient scanlines** (E6, the owner's idea of
/// 2026-09-29): every third row of a display's own texels darkened, and a
/// band rolling slowly down each display. **The depth is the owner's,
/// `0.7`** ("gives the beat-up war machine vibe", flown 2026-10-02, chosen
/// over the readouts' own `0.15` and the ladder's `0.30` and `0.45`).
const SCANLINE_DEPTH: f32 = 0.7;
const SCANLINE_ROLL_SECONDS: f32 = 7.0;
const SCANLINE_ROLL_LEVEL: f32 = 0.06;

/// The scanlines' look, `MERCS_SCREEN_SCANLINES=<depth>,<roll seconds>,<roll
/// level>` to try another (`0` depth for none); the clock left at zero.
fn scanline_look() -> mercs_render::device::InteriorScanlines {
    let given: Vec<f32> = std::env::var("MERCS_SCREEN_SCANLINES")
        .ok()
        .map(|v| v.split(',').filter_map(|p| p.trim().parse().ok()).collect())
        .unwrap_or_default();
    let at = |i: usize, default: f32| given.get(i).copied().unwrap_or(default);
    mercs_render::device::InteriorScanlines {
        seconds: 0.0,
        depth: at(0, SCANLINE_DEPTH),
        roll_seconds: at(1, SCANLINE_ROLL_SECONDS),
        roll_level: at(2, SCANLINE_ROLL_LEVEL),
    }
}

/// The first byte of a screen's `last` while it shows the static: no
/// canvas's packing starts a key with it alone, so the page is drawn again
/// once the blank clears.
const SNOW_KEY: u8 = 0x5E;

/// **Whether sensor damage blanks what a screen shows**: the target page
/// and the ORDNANCE page as [`PageBlanks`] says, wherever a dash display
/// shows them; without the Enhanced HUD's pages, the target display's
/// stand-in.
fn blanked(r: &Readings, show: Show) -> Option<(bool, Signal)> {
    use crate::cockpit_modes::Page;
    let target = (r.blanks.target, r.blanks.target_signal);
    match display_of(show).and_then(|d| r.pages.map(|p| p[d].0)) {
        Some(Page::Target) => Some(target),
        Some(Page::Ordnance) => Some((r.blanks.ordnance, r.blanks.ordnance_signal)),
        Some(_) => None,
        None => (show == Show::Target).then_some(target),
    }
}

/// **The original's blink, as glitches**: its state-1 pane blanks about a
/// frame in three, drawn afresh each frame, which as a lost signal would
/// never recover. Here a fluttering display is calm for
/// [`GLITCH_CALM_SECONDS`], then loses its signal for
/// [`GLITCH_SECONDS`] to a random depth in [`GLITCH_DEPTH`], then calm
/// again, each span drawn from the display's own stream.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Glitches {
    calm: f32,
    left: f32,
    depth: f32,
    seed: u32,
}

const GLITCH_CALM_SECONDS: [f32; 2] = [1.0, 4.0];
const GLITCH_SECONDS: [f32; 2] = [0.12, 0.5];
const GLITCH_DEPTH: [f32; 2] = [0.5, 1.0];

impl Glitches {
    fn new(seed: u32) -> Self {
        let mut g = Self {
            calm: 0.0,
            left: 0.0,
            depth: 0.0,
            seed: seed.wrapping_mul(2_654_435_761).max(1),
        };
        g.calm = g.between([0.3, GLITCH_CALM_SECONDS[1]]);
        g
    }

    /// A draw between the two, xorshift.
    fn between(&mut self, [low, high]: [f32; 2]) -> f32 {
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        low + (high - low) * (x as f32 / u32::MAX as f32)
    }

    /// The signal loss a display should head for, `elapsed` seconds on.
    fn step(&mut self, signal: Signal, elapsed: f32) -> f32 {
        match signal {
            Signal::Clear => {
                self.left = 0.0;
                0.0
            }
            Signal::Lost => 1.0,
            Signal::Flutter if self.left > 0.0 => {
                self.left -= elapsed;
                self.depth
            }
            Signal::Flutter => {
                self.calm -= elapsed;
                if self.calm > 0.0 {
                    return 0.0;
                }
                self.left = self.between(GLITCH_SECONDS);
                self.depth = self.between(GLITCH_DEPTH);
                self.calm = self.between(GLITCH_CALM_SECONDS);
                self.depth
            }
        }
    }
}

/// **A PPC's hit takes the displays' signal for a moment** (the owner,
/// 2026-10-02, offered after stage 3 and taken: this project's; the
/// original's displays answer no weapon in particular): every display, not
/// the lamps' legends, loses this much of its signal for this long, then
/// regains it as a glitch does; a full PPC (its 10 points, a frame's charged
/// blows summed) the whole of it, a lighter one less; half as deep under
/// less flashing.
const PPC_LOSS_SECONDS: f32 = 0.35;
/// **A PPC passing close** (the owner: "a small static effect on the MFDs of
/// the mech being passed"): at the body, this share of a full PPC hit's
/// loss, less the further it passes; a hit stays the stronger.
const PPC_NEAR_SHARE: f32 = 0.6;
const PPC_LOSS_DEPTH: [f32; 2] = [0.6, 1.0];
const PPC_FULL_DAMAGE: f32 = 10.0;

/// **How deep a frame's PPC hits take the signal**, `0` for none.
pub(crate) fn ppc_loss(hits: &[mercs_sim::mission_runtime::PlayerHit]) -> f32 {
    let charged: f32 = hits
        .iter()
        .filter(|hit| hit.charged())
        .map(|hit| hit.damage)
        .sum();
    if charged <= 0.0 {
        return 0.0;
    }
    let share = (charged / PPC_FULL_DAMAGE).clamp(0.0, 1.0);
    PPC_LOSS_DEPTH[0] + (PPC_LOSS_DEPTH[1] - PPC_LOSS_DEPTH[0]) * share
}

/// **How fast a display loses and regains its signal**, seconds for the
/// whole way: quick to go and a little slower to come back, so a glitch
/// snaps in and settles out; under less flashing (E8) both slow, so no
/// glitch is a flash.
const SIGNAL_LOSE_SECONDS: f32 = 0.06;
const SIGNAL_REGAIN_SECONDS: f32 = 0.25;
const SIGNAL_CALM_SECONDS: f32 = 0.6;

/// One display's signal loss moved toward `target` over `elapsed` seconds.
fn eased_loss(lost: f32, target: f32, elapsed: f32, less_flashing: bool) -> f32 {
    let rising = target > lost;
    let seconds = match (rising, less_flashing) {
        (_, true) => SIGNAL_CALM_SECONDS,
        (true, false) => SIGNAL_LOSE_SECONDS,
        (false, false) => SIGNAL_REGAIN_SECONDS,
    };
    let step = elapsed / seconds;
    if rising {
        (lost + step).min(target)
    } else {
        (lost - step).max(target)
    }
}

/// **`MERCS_SELFTEST_SIGNAL_LOST=<0..1>`**: a blanked page held at that
/// loss, for a render (the self-test composes at one tick, so nothing
/// eases).
fn held_loss() -> Option<f32> {
    std::env::var("MERCS_SELFTEST_SIGNAL_LOST")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .map(|v| v.clamp(0.0, 1.0))
}

/// A worn display's fault held for a render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeldWear {
    Tear,
    DropOut,
}

/// **`MERCS_SELFTEST_WEAR=1`**: every worn display holds a tear, at its own
/// height, for a render (the self-test composes at one tick, so no fault
/// comes); **`=dropout`**, a drop-out at the deepest a fault takes it, the
/// picture and its glow card alike.
fn held_wear() -> Option<HeldWear> {
    match std::env::var("MERCS_SELFTEST_WEAR").ok()?.trim() {
        "1" => Some(HeldWear::Tear),
        "dropout" => Some(HeldWear::DropOut),
        _ => None,
    }
}

/// **`MERCS_PAGE_STATIC=snowclr`**: a blanked page shows the original's
/// `SNOWCLR` stretched to the display in place of this project's lost
/// signal (the owner chose the new look, 2026-10-02).
#[must_use]
pub fn original_page_static() -> bool {
    std::env::var("MERCS_PAGE_STATIC").is_ok_and(|v| v.trim().eq_ignore_ascii_case("snowclr"))
}

/// The static stretched over a `w` by `h` display, nearest texel, as the
/// original blits its pane-sized frame whole.
fn scaled(snow: &Snow, w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let sy = (y * snow.height / h.max(1)).min(snow.height.saturating_sub(1));
        for x in 0..w {
            let sx = (x * snow.width / w.max(1)).min(snow.width.saturating_sub(1));
            let at = ((sy * snow.width + sx) * 4) as usize;
            out.extend_from_slice(&snow.rgba[at..at + 4]);
        }
    }
    out
}

/// Whether a screen is a lamp's legend rather than a display.
fn is_legend(show: Show) -> bool {
    matches!(
        show,
        Show::DashLegend(_)
            | Show::WeaponLegend(_)
            | Show::StackLegend(_)
            | Show::MasterLegend(_)
            | Show::ClanStackLegend(_)
    )
}

/// **How long the dash's 3D model takes to turn once**, seconds (E5, the
/// owner's turntable), how far it is turned at the mission's start, and
/// how far the eye looks down on it, degrees.
const DOLL_TURN_SECONDS: f32 = 12.0;
const DOLL_TURN_FROM: f32 = 35.0;
const DOLL_ELEVATION: f32 = 12.0;
/// The model's share of its rectangle, and how far the rectangle is drawn
/// in from the page's reserved one, so its corner marks stand.
const DOLL_FILL: f32 = 0.92;
const DOLL_INSET: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Show {
    Heat,
    Speed,
    Radar,
    Target,
    Damage,
    /// **The right display as the status page** (the Commando's two-display
    /// dash, the owner, 2026-10-30): its pages are the damage display's,
    /// and where that one shows the damage this shows the target over the
    /// own Mech ([`crate::enhanced_hud::status_page`]).
    Status,
    Lance,
    Scan,
    /// **The heading display** (the Commando's overhead, the owner,
    /// 2026-10-30): the bearing the torso faces, as the HUD's compass
    /// reads it.
    Heading,
    /// A lamp's legend: the dash's by its place, a weapon's by its place in
    /// the first eight, the stack's by its place.
    DashLegend(usize),
    WeaponLegend(usize),
    StackLegend(usize),
    /// MASTER CAUTION, then MASTER WARNING.
    MasterLegend(usize),
    /// **The comms panel's readout**: the channel, RX and TX ([`Radio`]).
    Comms,
    /// **The Clan glass cockpit's pages** (`crate::clan_pages`, a package
    /// naming `"style": "clan"`): the band's large MFD and its wings, the
    /// standby, the stack's lance page, the keypad's scratchpad and the
    /// stack's legends, in the blue style.
    ClanMfd,
    ClanWing(crate::clan_pages::Part),
    /// **The Kit Fox's brow** (`remake_cockpit::ClanDisplay::Brow`): its
    /// scope, and the pane on a side of it (`clan_pages::brow_scope`,
    /// `brow_pane`).
    BrowScope,
    BrowPane(crate::clan_pages::Part),
    /// **The keystone over the Warhawk's window**
    /// (`remake_cockpit::ClanOverhead::Keystone`): an arm's page either side
    /// and the scope in its middle (`clan_pages::overhead`).
    OverArm(crate::clan_pages::Part),
    OverScope,
    ClanStandby,
    ClanStack,
    ClanPad,
    ClanStackLegend(usize),
}

struct Screen {
    show: Show,
    rect: [u32; 4],
    last: Vec<u8>,
    /// How much of its signal is lost, eased toward what its glitches ask
    /// ([`eased_loss`], [`Glitches`]).
    lost: f32,
    glitches: Glitches,
    /// Its faults as the Mech's wear brings them, and this frame's.
    wear: Wear,
    worn: Worn,
    /// **Its last drawing and what it was drawn from** ([`SCREEN_CACHE`]).
    cached: Option<Cached>,
}

/// **The instruments of one interior**, its channels found by name once.
pub struct CockpitInstruments {
    interior: Arc<Interior>,
    dash: [Option<usize>; 8],
    weapons: [Option<usize>; 8],
    stack: [Option<usize>; 4],
    /// MASTER CAUTION and MASTER WARNING, where the layout places them.
    master: [Option<usize>; 2],
    heat_arc: Vec<usize>,
    speed_arc: Vec<usize>,
    /// **The jump jets' bar gauge** (`jump/bar_<i>`, foot first), where a
    /// layout places one (the Jenner's, the owner, 2026-11-22: its own
    /// detail): the jets' charge as lit segments.
    jump_bar: Vec<usize>,
    /// **The PPC's charge gauge** (`ppc/bar_<i>`, foot first), where a
    /// layout places one (the Panther's, the owner, 2026-11-22: its own
    /// detail): full with the PPC ready, empty as it fires, refilling
    /// through its recycle.
    ppc_bar: Vec<usize>,
    /// The tick the PPC left ready, while it is not; and how many ticks its
    /// last recycle took, by which the gauge refills (none measured yet:
    /// the first recycle shows empty until the PPC is ready again).
    ppc_since: Option<i32>,
    ppc_cycle: i32,
    /// **The ammunition's bar gauges** (`missile_ammo/bar_<i>` and
    /// `ballistic_ammo/bar_<i>`, foot first), where a layout places them (the
    /// Centurion's two bars, the owner, 2026-12-04: "assigning them to
    /// represent the two primary ammo pools (AC10 and LRM 10, in the default
    /// config) ... AC10 ammo pool represented on the right side bar and LRM
    /// ammo represented on the left side bar"): the rounds left in the first
    /// missile launcher's bin and in the first other bin ([`ammo_bins`]).
    missile_bar: Vec<usize>,
    ballistic_bar: Vec<usize>,
    /// The most rounds each of those bins has held this flight, missile and
    /// ballistic: a bin's full measure, which the HUD's readings do not carry.
    ammo_full: [i32; 2],
    stick_ready: Option<usize>,
    screens: Vec<Screen>,
    /// The stick's lean as it stands (side, tilt, twist, in degrees) and the
    /// tick it was last moved at.
    lean: [f32; 3],
    last_tick: Option<i32>,
    /// **When the displays were last drawn again** ([`Refresh`], ADR 0188).
    refresh: Refresh,
    /// **How hard the displays are shaking** from the blows taken (E6,
    /// stage 3; [`shaken`]), `0` calm and `1` a heavy hit's peak.
    shaking: f32,
    /// The device's upload the screens were last drawn into.
    generation: u64,
    /// **The last burst of sparks**: the tick it began, how strong, and how
    /// many there have been (its seed).
    burst_tick: Option<i32>,
    burst: f32,
    bursts: u32,
    /// **A PPC's signal loss**: how long it has left, seconds, and how deep
    /// ([`ppc_loss`]).
    ppc_left: f32,
    ppc_depth: f32,
    /// **The panels as the Mech is hurt** ([`crate::lamp_damage`]): dead
    /// and flickering with the displays' wear, stuttering with their shake.
    lamps: crate::lamp_damage::LampDamage,
    /// **The screens' CPU time**, under [`SCREEN_PROFILE`].
    profile: Option<ScreenProfile>,
    /// **Whether a screen whose readings are unchanged is drawn again**
    /// ([`SCREEN_CACHE`]), and how often it was.
    cache: CacheMode,
    tally: CacheTally,
    /// **The radar page's census** (K8, `crate::radar_map::canvas::CENSUS`).
    census: Option<crate::radar_map::canvas::Census>,
    /// **The Clan cockpit's own state** (`"style": "clan"`), `None` for an
    /// Inner Sphere one.
    clan: Option<Clan>,
}

/// **The Clan cockpit's state**: the jets' spent latch, the cards' ways to
/// their wings, and the page keys' channels, each with its word (the
/// band's under it, the wall's backups mirroring them, the owner's answer
/// of 2026-10-31); and the band's light bar, the master warning, with its
/// latches (`clan_pages::BarWatch`).
struct Clan {
    jets: crate::clan_pages::JetsWatch,
    sweep: crate::clan_pages::Sweep,
    keys: Vec<(usize, &'static str)>,
    bar: Option<usize>,
    bar_watch: crate::clan_pages::BarWatch,
    /// The cockpit's display is the brow (`remake_cockpit::ClanDisplay`).
    brow: bool,
}

impl Clan {
    fn new(find: impl Fn(&str) -> Option<usize>, brow: bool) -> Self {
        use crate::clan_pages::{KEY_WORDS, WALL_WORDS};
        let mut keys = Vec::new();
        for (rail, words) in ["keys_left", "keys_console", "keys_right"]
            .iter()
            .zip(KEY_WORDS)
        {
            for (k, word) in words.iter().enumerate() {
                if let Some(c) = find(&format!("{rail}/fkey_0{k}")) {
                    keys.push((c, *word));
                }
            }
        }
        for (wall, words) in ["keys_wall_left", "keys_wall_right"].iter().zip(WALL_WORDS) {
            for (k, word) in words.iter().enumerate() {
                if let Some(c) = find(&format!("{wall}/fkey_{}{}", k / 5, k % 5)) {
                    keys.push((c, *word));
                }
            }
        }
        Self {
            jets: crate::clan_pages::JetsWatch::default(),
            sweep: crate::clan_pages::Sweep::default(),
            keys,
            bar: find(crate::clan_pages::BAR_CHANNEL),
            bar_watch: crate::clan_pages::BarWatch::default(),
            brow,
        }
    }
}

/// **Where the player stands for the radar's census**: the plan's place,
/// the heading, the torso's twist and the radar's range.
fn census_player(r: &Readings) -> crate::radar_map::canvas::Player {
    crate::radar_map::canvas::Player {
        at: r.ground.as_ref().map_or([0.0, 0.0], |g| g.at),
        heading: r.hud.heading_degrees,
        twist: r.hud.torso_twist_degrees,
        range: r.hud.radar_range,
    }
}

/// **`MERCS_COCKPIT_SCREEN_CACHE`: the screens' cache** (task B4; the
/// owner's answer to wave 1's third question: cache a page until its
/// readings change). On by default: a screen is drawn again only when what
/// it draws from has changed since it was last drawn, [`PageKey`], and
/// otherwise hands the device the instances it drew then, which are the
/// same bytes a redraw would make. `off` draws every screen every frame, as
/// before; `check` draws every screen every frame and says when the cache
/// would have served a page that differs from the redraw (a key missing a
/// reading), the instrument the cache is proved with.
pub const SCREEN_CACHE: &str = "MERCS_COCKPIT_SCREEN_CACHE";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheMode {
    On,
    Off,
    Check,
}

impl CacheMode {
    fn of_environment() -> Self {
        match std::env::var(SCREEN_CACHE).map(|v| v.trim().to_ascii_lowercase()) {
            Ok(v) if v == "off" => Self::Off,
            Ok(v) if v == "check" => Self::Check,
            _ => Self::On,
        }
    }
}

/// **What a page is drawn from, as bytes** (task B4): every reading its
/// drawing takes, written as it is read (a float by its bits, a string
/// with its length, a value with no simpler form by its `Debug`), so two
/// keys are equal only where the drawing's inputs are. A page that draws a
/// reading rounded (a range in whole metres) is keyed by the rounded value,
/// computed by the same expression, so it is drawn again only when what
/// it shows changes. Each page's key is written beside the page.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PageKey(Vec<u8>);

impl PageKey {
    #[must_use]
    pub fn new() -> Self {
        Self(Vec::with_capacity(256))
    }

    pub fn tag(&mut self, tag: u8) -> &mut Self {
        self.0.push(tag);
        self
    }

    pub fn bool(&mut self, v: bool) -> &mut Self {
        self.0.push(u8::from(v));
        self
    }

    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn i32(&mut self, v: i32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn usize(&mut self, v: usize) -> &mut Self {
        self.u64(v as u64)
    }

    pub fn f32(&mut self, v: f32) -> &mut Self {
        self.u32(v.to_bits())
    }

    pub fn bytes(&mut self, v: &[u8]) -> &mut Self {
        self.usize(v.len());
        self.0.extend_from_slice(v);
        self
    }

    pub fn str(&mut self, v: &str) -> &mut Self {
        self.bytes(v.as_bytes())
    }

    pub fn colour(&mut self, v: Colour) -> &mut Self {
        self.0.extend_from_slice(&v);
        self
    }

    /// A value by its `Debug`, which writes a float so that it reads back
    /// to the same bits: so equal text is an equal value.
    pub fn debug(&mut self, v: &(impl std::fmt::Debug + ?Sized)) -> &mut Self {
        use std::io::Write;
        let at = self.0.len();
        self.0.extend_from_slice(&[0; 4]);
        let _ = write!(self.0, "{v:?}");
        let length = (self.0.len() - at - 4) as u32;
        self.0[at..at + 4].copy_from_slice(&length.to_le_bytes());
        self
    }

    /// **A silhouette by its identity**: where it lives (the mission's
    /// silhouettes are built once and never move), its chassis's key and
    /// whether it is mirrored; what it draws is fixed by those.
    pub fn silhouette(&mut self, v: Option<&crate::mech_silhouette::Silhouette>) -> &mut Self {
        match v {
            Some(s) => self
                .tag(1)
                .usize(std::ptr::from_ref(s) as usize)
                .u64(s.key)
                .bool(s.mirrored)
                .usize(s.doll.len()),
            None => self.tag(0),
        }
    }

    /// A card as the pages read it: everything but its pose, which only
    /// the device's model reads.
    pub fn card(&mut self, v: Option<&crate::enhanced_hud::Card<'_>>) -> &mut Self {
        match v {
            Some(c) => self
                .tag(1)
                .silhouette(c.silhouette)
                .str(&c.name)
                .debug(&c.designation)
                .debug(&c.tons)
                .debug(&c.range)
                .debug(&c.weapons)
                .debug(&c.faction)
                .debug(&c.rank),
            None => self.tag(0),
        }
    }
}

/// **A screen's last drawing**, kept with what it was drawn from.
#[derive(Debug, Clone)]
struct Cached {
    key: PageKey,
    instances: Vec<u8>,
    panels: Vec<u8>,
    still: usize,
}

/// **The displays' refresh** (ADR 0188): the dash's screens drawn again at
/// most so often, on the simulation's clock, however fast the frames come.
/// A page whose readings stand is already served from the cache; what this
/// holds back is the pages that are new every frame (the radar, a turning
/// model, the ORDNANCE picture, a start-up's sweep), which a display that
/// refreshes at 60 Hz would not show any faster. The lamps, the gauges'
/// arcs, the stick and the screens' own noise and scanlines are not
/// screens' pictures and move every frame as before.
#[derive(Debug, Default, Clone, Copy)]
struct Refresh {
    /// The slot of the clock the displays were last drawn again in.
    slot: Option<i32>,
}

impl Refresh {
    /// **Whether the displays are drawn again this frame**: every frame
    /// where `interval` is nothing; else the first frame in each slot of
    /// `interval` ticks, the clock cut into slots from its zero. So a
    /// flight faster than the cap draws them once a slot, at the cap's
    /// rate exactly, where counting from the last drawing would fall
    /// short of it by a tick now and then (54 a second for 60 at 144
    /// frames a second); a slower flight draws them every frame; a paused
    /// one, whose clock stands, not again; and a clock gone back (a
    /// restart) at once. Marks the slot when they are.
    fn due(&mut self, tick: i32, interval: i32) -> bool {
        if interval <= 0 {
            self.slot = None;
            return true;
        }
        let slot = tick.div_euclid(interval);
        let due = self.slot != Some(slot);
        self.slot = Some(slot);
        due
    }
}

/// **The cache's tally** (task B4): frames, screens drawn, screens served from the
/// cache, and under `check` the screens it would have served that differ
/// from their redraw (none, or a key misses a reading).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CacheTally {
    pub frames: u64,
    pub drawn: u64,
    pub served: u64,
    pub stale: u64,
}

/// **`MERCS_COCKPIT_SCREEN_PROFILE=1`: each screen's CPU time** (task B4):
/// per screen and page, the time its canvas took to draw and to pack, and
/// the share of frames whose instances were the last frame's to the byte.
/// That share is what a cache keyed by the readings could save at most.
/// Printed every [`SCREEN_PROFILE_FRAMES`] frames, over the whole run.
pub const SCREEN_PROFILE: &str = "MERCS_COCKPIT_SCREEN_PROFILE";
const SCREEN_PROFILE_FRAMES: u64 = 600;

#[derive(Debug, Default)]
struct Tally {
    frames: u64,
    time: std::time::Duration,
    same: u64,
    served: u64,
}

#[derive(Debug, Default)]
struct ScreenProfile {
    frames: u64,
    screens: std::collections::BTreeMap<String, Tally>,
}

impl ScreenProfile {
    fn of_environment() -> Option<Self> {
        std::env::var(SCREEN_PROFILE)
            .is_ok_and(|v| v.trim() == "1")
            .then(Self::default)
    }

    /// A screen's frame: how long it took to draw (or to be served from
    /// the cache) and pack, whether its instances were the last frame's,
    /// and whether the cache served it.
    fn tally(&mut self, label: String, time: std::time::Duration, same: bool, served: bool) {
        let t = self.screens.entry(label).or_default();
        t.frames += 1;
        t.time += time;
        t.same += u64::from(same);
        t.served += u64::from(served);
    }

    /// A frame's screens are tallied: every so often, the table.
    fn frame(&mut self, cache: CacheMode, tally: CacheTally) {
        self.frames += 1;
        if self.frames % SCREEN_PROFILE_FRAMES != 0 {
            return;
        }
        let per = |d: std::time::Duration| d.as_secs_f64() * 1e3 / self.frames as f64;
        let share = |n: u64, of: u64| 100.0 * n as f64 / of.max(1) as f64;
        let mut rows: Vec<_> = self.screens.iter().collect();
        rows.sort_by_key(|row| std::cmp::Reverse(row.1.time));
        let time: f64 = rows.iter().map(|(_, t)| per(t.time)).sum();
        println!(
            "screens: {} frames, {time:.3} ms a frame; the cache {cache:?}, {} screens drawn, {} served, {} stale",
            self.frames, tally.drawn, tally.served, tally.stale
        );
        for (label, t) in rows {
            println!(
                "screens:   {label:<24} {:.3} ms a frame; {} frames, {:.1}% unchanged, {:.1}% served from the cache",
                per(t.time),
                t.frames,
                share(t.same, t.frames),
                share(t.served, t.frames)
            );
        }
    }
}

/// A screen's name for the profile: a dash display's with its page.
fn screen_label(show: Show, r: &Readings) -> String {
    match display_of(show).and_then(|d| r.pages.map(|p| p[d].0)) {
        Some(page) => format!("{show:?}/{page:?}"),
        None => format!("{show:?}"),
    }
}

impl CockpitInstruments {
    #[must_use]
    pub fn new(interior: Arc<Interior>) -> Self {
        // A channel's number is its place in the list plus one: 0 is none.
        let find = |name: &str| {
            interior
                .channels
                .iter()
                .position(|c| c == name)
                .map(|i| i + 1)
                .filter(|&i| i < MAX_CHANNELS)
        };
        let arc = |gauge: &str| {
            (0..)
                .map_while(|i| find(&format!("{gauge}/gauge_arc_{i}")))
                .collect::<Vec<_>>()
        };
        let (w, h) = interior.decals.dimensions();
        let clan = interior.style == crate::remake_cockpit::Style::Clan;
        // **The Clan cockpit's pages** (`"style": "clan"`): its screens keep
        // the Inner Sphere's names and show its own pages.
        let brow = interior.display == crate::remake_cockpit::ClanDisplay::Brow;
        let shows: &[(&str, Show)] = if clan && brow {
            use crate::clan_pages::Part;
            &[
                ("SCREEN_dash_centre", Show::BrowScope),
                ("SCREEN_dash_left", Show::BrowPane(Part::Left)),
                ("SCREEN_dash_right", Show::BrowPane(Part::Right)),
                ("SCREEN_standby", Show::ClanStandby),
                ("SCREEN_stack", Show::ClanStack),
                ("SCREEN_keypad", Show::ClanPad),
            ]
        } else if clan {
            use crate::clan_pages::Part;
            &[
                ("SCREEN_dash_centre", Show::ClanMfd),
                ("SCREEN_dash_left", Show::ClanWing(Part::Left)),
                ("SCREEN_dash_right", Show::ClanWing(Part::Right)),
                ("SCREEN_standby", Show::ClanStandby),
                ("SCREEN_stack", Show::ClanStack),
                ("SCREEN_keypad", Show::ClanPad),
            ]
        } else {
            &[
                ("SCREEN_heat", Show::Heat),
                ("SCREEN_speed", Show::Speed),
                ("SCREEN_dash_centre", Show::Radar),
                ("SCREEN_dash_left", Show::Target),
                ("SCREEN_dash_right", Show::Damage),
                ("SCREEN_dash_status", Show::Status),
                ("SCREEN_stack", Show::Lance),
                ("SCREEN_keypad", Show::Scan),
                ("SCREEN_heading", Show::Heading),
                ("SCREEN_comms", Show::Comms),
            ]
        };
        // The displays over the window, where the package names their design.
        let over: &[(&str, Show)] = match interior.overhead {
            Some(crate::remake_cockpit::ClanOverhead::Keystone) => {
                use crate::clan_pages::Part;
                &[
                    ("SCREEN_over_left", Show::OverArm(Part::Left)),
                    ("SCREEN_over_centre", Show::OverScope),
                    ("SCREEN_over_right", Show::OverArm(Part::Right)),
                ]
            }
            None => &[],
        };
        let screens = shows
            .iter()
            .chain(over)
            .map(|&(name, show)| (interior.screens.get(name), show))
            .chain((0..8).map(|i| {
                let rect = interior.legends.get(&format!("dash/annunciator_{i}"));
                (rect, Show::DashLegend(i))
            }))
            .chain((0..8).map(|i| {
                let rect = interior.legends.get(&format!("weapons/annunciator_{i}"));
                (rect, Show::WeaponLegend(i))
            }))
            .chain((0..4).map(|i| {
                let rect = interior.legends.get(&format!("stack/stack_{i}"));
                (
                    rect,
                    if clan {
                        Show::ClanStackLegend(i)
                    } else {
                        Show::StackLegend(i)
                    },
                )
            }))
            .chain(
                MASTER_CHANNELS
                    .iter()
                    .enumerate()
                    .map(|(i, name)| (interior.legends.get(*name), Show::MasterLegend(i))),
            )
            .filter_map(|(rect, show)| {
                // The bake's rectangles are Blender's, v up from the image's
                // foot; the decals' rows, as the device holds them, run down.
                let [u0, v0, u1, v1] = *rect?;
                let x = (u0 * w as f32).round() as u32;
                let y = ((1.0 - v1) * h as f32).round().max(0.0) as u32;
                let right = ((u1 * w as f32).round() as u32).min(w);
                let bottom = (((1.0 - v0) * h as f32).round() as u32).min(h);
                (right > x + 8 && bottom > y + 8).then(|| Screen {
                    show,
                    rect: [x, y, right - x, bottom - y],
                    last: Vec::new(),
                    lost: 0.0,
                    glitches: Glitches::new(x * 7919 + y + 1),
                    wear: Wear::new(x * 104_729 + y + 3),
                    worn: Worn {
                        tear: 0.0,
                        tear_at: 0.0,
                        shown: 1.0,
                    },
                    cached: None,
                })
            })
            .collect();
        Self {
            dash: std::array::from_fn(|i| find(&format!("dash/annunciator_{i}"))),
            weapons: std::array::from_fn(|i| find(&format!("weapons/annunciator_{i}"))),
            stack: std::array::from_fn(|i| find(&format!("stack/stack_{i}"))),
            master: MASTER_CHANNELS.map(find),
            heat_arc: arc("heat"),
            speed_arc: arc("speed"),
            jump_bar: (0..)
                .map_while(|i| find(&format!("jump/bar_{i}")))
                .collect(),
            ppc_bar: (0..).map_while(|i| find(&format!("ppc/bar_{i}"))).collect(),
            ppc_since: None,
            ppc_cycle: 0,
            missile_bar: (0..)
                .map_while(|i| find(&format!("missile_ammo/bar_{i}")))
                .collect(),
            ballistic_bar: (0..)
                .map_while(|i| find(&format!("ballistic_ammo/bar_{i}")))
                .collect(),
            ammo_full: [0; 2],
            stick_ready: find("stick/stick_ready"),
            screens,
            lean: [0.0; 3],
            last_tick: None,
            refresh: Refresh::default(),
            shaking: 0.0,
            generation: 0,
            burst_tick: None,
            burst: 0.0,
            bursts: 0,
            ppc_left: 0.0,
            ppc_depth: 0.0,
            lamps: crate::lamp_damage::LampDamage::new(
                interior
                    .channels
                    .iter()
                    .enumerate()
                    .filter(|(_, name)| crate::lamp_damage::is_panel(name))
                    .map(|(i, _)| i + 1)
                    .filter(|&c| c < MAX_CHANNELS)
                    .collect(),
                0x5EED_1A3D,
            ),
            profile: ScreenProfile::of_environment(),
            cache: CacheMode::of_environment(),
            tally: CacheTally::default(),
            census: crate::radar_map::canvas::Census::of_environment(),
            clan: clan.then(|| Clan::new(find, brow)),
            interior,
        }
    }

    /// Whether these are the instruments of `interior`.
    #[must_use]
    pub fn of(&self, interior: &Arc<Interior>) -> bool {
        Arc::ptr_eq(&self.interior, interior)
    }

    /// **Set the cache's mode** ([`SCREEN_CACHE`]), for a test to hold one
    /// set of instruments to each.
    #[cfg(test)]
    pub fn set_cache(&mut self, mode: CacheMode) {
        self.cache = mode;
    }

    /// The cache's tally so far ([`CacheTally`]).
    #[cfg(test)]
    #[must_use]
    pub fn cache_tally(&self) -> CacheTally {
        self.tally
    }

    /// Full centre display for a temporary VR camera, without changing its page.
    pub fn camera_feed_rect(&self) -> Option<[u32; 4]> {
        self.screens
            .iter()
            .find(|s| display_of(s.show) == Some(1))
            .map(|s| s.rect)
    }

    /// **Where the ORDNANCE page's picture goes** in the screen atlas, and
    /// so the size of the view to capture for it: the centre dash display's
    /// [`crate::enhanced_hud::ORDNANCE_PICTURE`].
    #[must_use]
    pub fn ordnance_feed_rect(&self) -> Option<[u32; 4]> {
        self.screens
            .iter()
            .find(|s| display_of(s.show) == Some(1))
            .map(|s| ordnance_picture(s.rect))
    }

    /// **The instruments for a frame**: every channel's light, the screens
    /// whose pixels changed, and the parts placed about the eye, `turn`
    /// taking the chassis's axes to the world's (`Client::cockpit_rotation`).
    /// Every screen is redrawn when `generation`, the device's upload of the
    /// interior, is not the one they were last drawn into. The screens are
    /// drawn with `atlas`'s glyphs.
    pub fn update<'m>(
        &mut self,
        r: &Readings,
        mechs: &'m crate::enhanced_hud::Mechs<'m>,
        turn: [[f32; 3]; 3],
        lamp_test: bool,
        generation: u64,
        atlas: &mut GlyphAtlas,
    ) -> Frame<'m> {
        if generation != self.generation {
            self.generation = generation;
            for screen in &mut self.screens {
                screen.last.clear();
            }
        }
        // **The Clan cockpit's latches** (`clan_pages::JetsWatch`, and the
        // cards' ways to their wings, `clan_pages::Sweep`), into the
        // readings its pages draw from.
        let latched;
        let r = match self.clan.as_mut() {
            Some(clan) => {
                // **A brow's panes show one page each** (the own Mech's, the
                // target's): a step of a side's key pins nothing there, so
                // the wall's backup keys light for those two pages alone.
                let band_steps = if clan.brow {
                    [0, r.band_steps[1], 0]
                } else {
                    r.band_steps
                };
                let stepped = Readings {
                    band_steps,
                    ..r.clone()
                };
                let pages = crate::clan_pages::band_pages(&stepped, crate::clan_pages::LOOK);
                latched = Readings {
                    jets_spent_at: clan.jets.step(r.jets_firing, r.hud.jump_fuel, r.tick),
                    band_sweep: Some(clan.sweep.step(&pages, r.tick)),
                    ..stepped
                };
                &latched
            }
            None => r,
        };
        // **The Clan band's light bar, the master warning**
        // (`clan_pages::BarWatch`), from the latched readings; the lamp test
        // lights it red, as it does MASTER WARNING.
        let bar = self.clan.as_mut().and_then(|clan| {
            let channel = clan.bar?;
            let light = clan.bar_watch.step(r);
            Some((channel, if lamp_test { on(RED) } else { light }))
        });
        let blink = crate::enhanced_hud::blinking(r.tick as f32 / TICKS_PER_SECOND);
        let mut channels = vec![AUTHORED; MAX_CHANNELS];
        let mut set = |channel: Option<usize>, light: [f32; 4]| {
            if let Some(c) = channel {
                channels[c] = light;
            }
        };
        let boot = r.boot.as_ref();
        for (i, &channel) in self.dash.iter().enumerate() {
            let light = lit_or_test(dash_lamp(i, &r.hud, blink), DASH_TEST[i], lamp_test);
            // The test sweeps the annunciators in the board's order,
            // SHUTDOWN first and HEAT last, after the weapon and order lamps;
            // POWER keeps the game's amber throughout.
            // POWER too, as the Mech dies.
            let dying = boot.is_some_and(|b| b.lamps.red.is_some());
            let tested = (i != 7 || dying)
                .then(|| boot_lamp(boot, 12 + (i + 7) % 8, DASH_TEST[i]))
                .flatten();
            set(channel, tested.unwrap_or(light));
        }
        let weapons = first_weapons(&r.hud);
        for (i, &channel) in self.weapons.iter().enumerate() {
            let light = weapons
                .get(i)
                .map_or(OFF, |&slot| weapon_lamp(&r.hud.weapons[slot], blink));
            // **A weapon lamp arms with its row** (E9): 40% held once the
            // table's row is in, until the reactor runs.
            let armed = boot
                .filter(|b| !b.hud.running && i < b.lamps.armed && i < weapons.len())
                .map(|b| [GREEN[0], GREEN[1], GREEN[2], b.lamps.arm_level]);
            let tested = boot_lamp(boot, i, GREEN).map(|l| match (l, armed) {
                (l, Some(a)) if l == OFF => a,
                (l, _) => l,
            });
            // As the Mech dies only a fitted weapon's lamp goes red.
            let tested = if i >= weapons.len() && boot.is_some_and(|b| b.lamps.red.is_some()) {
                Some(OFF)
            } else {
                tested
            };
            set(
                channel,
                tested.unwrap_or(lit_or_test(light, GREEN, lamp_test)),
            );
        }
        for (i, &channel) in self.stack.iter().enumerate() {
            let held = r.lance.holding[i];
            let light = if r.lance.points == 0 || held == 0 || (held < r.lance.points && !blink) {
                OFF
            } else {
                on(STACK_COLOURS[i])
            };
            let tested = boot_lamp(boot, 8 + i, STACK_COLOURS[i]);
            set(
                channel,
                tested.unwrap_or(lit_or_test(light, STACK_COLOURS[i], lamp_test)),
            );
        }
        // **The Clan band's page keys** (`clan_pages::key_light`): full for a
        // pinned page, dimmer for the band's choice, low for another page or
        // a command; the wall's backups mirroring them.
        if let Some(clan) = &self.clan {
            let pages = crate::clan_pages::band_pages(r, crate::clan_pages::LOOK);
            for &(channel, word) in &clan.keys {
                let level =
                    crate::clan_pages::key_level(crate::clan_pages::key_light(word, &pages));
                set(
                    Some(channel),
                    if lamp_test {
                        AUTHORED
                    } else {
                        [-1.0, -1.0, -1.0, level]
                    },
                );
            }
        }
        let [caution, warning] = master_lamps(&r.hud, blink);
        set(self.master[0], lit_or_test(caution, AMBER, lamp_test));
        set(self.master[1], lit_or_test(warning, RED, lamp_test));
        // The Mech destroyed, the arcs red with their displays.
        let dying_red = boot.and_then(|b| b.hud.failure).map(|_| RED);
        // Shut down, each gauge's arc falls as its display closes and is
        // dark with the rest.
        let closing = |screen| {
            boot.filter(|b| b.hud.shutdown || b.hud.failure.is_some())
                .map_or(1.0, |b| b.screen(screen).open)
        };
        let heat = if lamp_test {
            1.0
        } else {
            heat_share(r.hud.heat) * closing(crate::boot::Screen::HeatGauge)
        };
        for (i, &channel) in self.heat_arc.iter().enumerate() {
            set(
                Some(channel),
                segment(i, self.heat_arc.len(), heat, dying_red),
            );
        }
        let throttle = if lamp_test {
            1.0
        } else {
            r.hud.throttle.abs().min(1.0) * closing(crate::boot::Screen::SpeedGauge)
        };
        let colour = if dying_red.is_some() {
            RED
        } else if r.hud.throttle < 0.0 {
            AMBER
        } else {
            GREEN
        };
        for (i, &channel) in self.speed_arc.iter().enumerate() {
            set(
                Some(channel),
                segment(i, self.speed_arc.len(), throttle, Some(colour)),
            );
        }
        // **The jump jets' charge** on its bar: green full, amber while it
        // refills (as the dash's JUMP lamp), red with the Mech destroyed,
        // falling with the heat gauge at a shutdown, and dark where the
        // Mech carries no jets (the owner, 2026-11-22: such a Mech's gauge
        // is to be given another role).
        let fuel = if lamp_test {
            Some(1.0)
        } else {
            r.hud.jump_fuel
        };
        let charge = fuel.map_or(0.0, |f| {
            f.clamp(0.0, 1.0)
                * if lamp_test {
                    1.0
                } else {
                    closing(crate::boot::Screen::HeatGauge)
                }
        });
        let jump_colour = if dying_red.is_some() {
            RED
        } else if fuel.is_some_and(|f| f >= 0.999) {
            GREEN
        } else {
            AMBER
        };
        for (i, &channel) in self.jump_bar.iter().enumerate() {
            set(
                Some(channel),
                segment(i, self.jump_bar.len(), charge, Some(jump_colour)),
            );
        }
        // **The PPC's charge** on its bar: the first PPC the Mech carries.
        // Green and full when it is ready; from the moment it fires, empty
        // and amber, refilling over as long as its last recycle took; dark
        // where the Mech carries no PPC (such a Mech's gauge is to be given
        // another role, the owner, 2026-11-22).
        let ppc = r
            .hud
            .weapons
            .iter()
            .find(|w| w.present && w.name.windows(3).any(|n| n == b"PPC"));
        let ppc_ready = ppc.is_some_and(|w| w.phase == WeaponPhase::Ready);
        let ppc_charge = if lamp_test {
            1.0
        } else {
            match ppc {
                None => {
                    self.ppc_since = None;
                    0.0
                }
                Some(_) if ppc_ready => {
                    if let Some(since) = self.ppc_since.take() {
                        self.ppc_cycle = (r.tick - since).max(1);
                    }
                    closing(crate::boot::Screen::HeatGauge)
                }
                Some(_) => {
                    let since = *self.ppc_since.get_or_insert(r.tick);
                    if self.ppc_cycle > 0 {
                        ((r.tick - since) as f32 / self.ppc_cycle as f32).clamp(0.0, 0.95)
                    } else {
                        0.0
                    }
                }
            }
        };
        let ppc_colour = if dying_red.is_some() {
            RED
        } else if ppc_ready || lamp_test {
            GREEN
        } else {
            AMBER
        };
        for (i, &channel) in self.ppc_bar.iter().enumerate() {
            set(
                Some(channel),
                segment(i, self.ppc_bar.len(), ppc_charge, Some(ppc_colour)),
            );
        }
        // **The ammunition's bars** (`missile_ammo`, `ballistic_ammo`): each
        // bin's rounds left against the most it has held this flight. Green,
        // amber at a quarter or less, dark where the Mech carries no such bin
        // or it is empty, red with the Mech destroyed; full in the lamp test.
        let bins = ammo_bins(&r.hud.weapons);
        for (k, bin) in bins.into_iter().enumerate() {
            if let Some(rounds) = bin {
                self.ammo_full[k] = self.ammo_full[k].max(rounds);
            }
            let share = if lamp_test {
                1.0
            } else {
                match bin {
                    Some(rounds) if self.ammo_full[k] > 0 => {
                        (rounds as f32 / self.ammo_full[k] as f32).clamp(0.0, 1.0)
                    }
                    _ => 0.0,
                }
            };
            let colour = if dying_red.is_some() {
                RED
            } else if lamp_test || share > AMMO_LOW {
                GREEN
            } else {
                AMBER
            };
            let bar = if k == 0 {
                &self.missile_bar
            } else {
                &self.ballistic_bar
            };
            for (i, &channel) in bar.iter().enumerate() {
                set(Some(channel), segment(i, bar.len(), share, Some(colour)));
            }
        }
        let ready = r
            .hud
            .weapons
            .iter()
            .any(|w| w.present && w.phase == WeaponPhase::Ready);
        set(
            self.stick_ready,
            if ready || lamp_test {
                AUTHORED
            } else {
                [-1.0, -1.0, -1.0, 0.07]
            },
        );

        // **The red warning light** (`warning_of`), under the Enhanced HUD
        // only; and the annunciator it pulses with, in step: HEAT with the
        // strobe, CRITICAL with the damage's pulse.
        let held = held_warning();
        let warning = if let Some((warning, _)) = held {
            warning
        } else if crate::enhanced_hud::enabled() {
            warning_of(&r.hud, worn(r.structure_lost))
        } else {
            Warning::Off
        };
        let (light, pulse) = warning_level(
            warning,
            held.map_or(r.tick as f32 / TICKS_PER_SECOND, |(_, at)| at),
            crate::graphics_settings::reduce_flashing(),
        );
        channels[WARNING_CHANNEL] = [-1.0, -1.0, -1.0, light * warning_light_lever()];
        let pulsing = match warning {
            Warning::Strobe => self.dash[0],
            Warning::Damaged => self.dash[4],
            _ => None,
        };
        if let Some(channel) = pulsing {
            channels[channel] = [RED[0], RED[1], RED[2], pulse];
        }

        // **The keys' glow** (E9): every light left as the kit authored it,
        // the keys round the dash's displays among them, at the start-up's
        // level.
        if let Some(keys) = boot.map(|b| b.lamps.keys).filter(|k| *k < 1.0) {
            for channel in &mut channels {
                if *channel == AUTHORED {
                    *channel = [-1.0, -1.0, -1.0, keys];
                }
            }
        }
        // The bar after the keys' glow: it fades and glows on by its own
        // power (`clan_pages::bar_power`), not the keys'.
        if let Some((channel, light)) = bar {
            channels[channel] = light;
        }

        let mut drawn = Vec::new();
        let mut dolls = Vec::new();
        let mut feeds = Vec::new();
        let mut pixels = Vec::new();
        let before = r.before_switch();
        let elapsed = self
            .last_tick
            .map_or(0.0, |t| (r.tick - t).max(0) as f32 / TICKS_PER_SECOND);
        let less_flashing = crate::graphics_settings::reduce_flashing();
        let struck = hit_strength(&r.hits);
        self.shaking = shaken(self.shaking, struck, elapsed);
        let wear = worn(r.structure_lost);
        // **A blow throws sparks** ([`sparked`]): a new burst for each one
        // heavy enough, drawn for [`SPARK_SECONDS`]; fewer under less
        // flashing.
        let thrown = sparked(struck, wear);
        if thrown > 0.0 {
            self.burst_tick = Some(r.tick);
            self.burst = thrown;
            self.bursts = self.bursts.wrapping_add(1);
        }
        let damage = {
            let age = self
                .burst_tick
                .map_or(f32::MAX, |t| (r.tick - t).max(0) as f32 / TICKS_PER_SECOND);
            let (age, burst) = match held_sparks() {
                Some(age) => (age, 1.0),
                None if age < SPARK_SECONDS => (age, self.burst),
                None => (0.0, 0.0),
            };
            mercs_render::device::InteriorDamage {
                seconds: (f64::from(r.tick) / f64::from(TICKS_PER_SECOND) % 4096.0) as f32,
                burst_age: age,
                burst: if less_flashing { burst * 0.5 } else { burst },
                burst_seed: (self.bursts % 977) as f32,
                smoke: smoke_of(wear) * smoke_lever(),
            }
        };
        let held = held_wear();
        // **The panels as the Mech is hurt** (`crate::lamp_damage`), on the
        // displays' wear and shake; a held wear holds their drop-outs.
        self.lamps.apply(
            &mut channels,
            wear,
            self.shaking,
            elapsed,
            less_flashing,
            held.is_some(),
        );
        // **A PPC's hit** ([`ppc_loss`]): a new one restarts it.
        let ppc = ppc_loss(&r.hits).max(r.ppc_near * PPC_NEAR_SHARE);
        if ppc > 0.0 {
            self.ppc_left = PPC_LOSS_SECONDS;
            self.ppc_depth = if less_flashing { ppc * 0.5 } else { ppc };
        } else {
            self.ppc_left -= elapsed;
        }
        let ppc_target = if self.ppc_left > 0.0 {
            self.ppc_depth
        } else {
            0.0
        };
        // **The displays' refresh** ([`Refresh`], ADR 0188): whether the
        // screens are drawn again this frame.
        let refresh_due = self.refresh.due(
            r.tick,
            crate::graphics_settings::display_refresh().ticks(TICKS_PER_SECOND),
        );
        for (index, screen) in self.screens.iter_mut().enumerate() {
            let [_, _, w, h] = screen.rect;
            // **The lasting damage's faults** (E6, stage 4), or a tear held
            // for a render.
            screen.worn = match held.filter(|_| wear > 0.0) {
                Some(HeldWear::Tear) => Worn {
                    tear: 0.06 + 0.04 * wear,
                    tear_at: 0.25 + 0.15 * (index % 4) as f32,
                    shown: 1.0,
                },
                Some(HeldWear::DropOut) => Worn {
                    tear: 0.0,
                    tear_at: 0.0,
                    shown: WEAR_FLICKER_SHOWN[0],
                },
                None => screen.wear.step(wear, elapsed, less_flashing),
            };
            // **A page sensor damage reaches loses its signal** (E6): the
            // screen shader's snow over its page's ghost, now and then
            // while the element flutters, for good once it is lost; eased
            // in and out.
            let (blinked, signal) = blanked(r, screen.show)
                .filter(|_| boot.is_none() && before.is_none())
                .unwrap_or((false, Signal::Clear));
            let target = screen.glitches.step(signal, elapsed);
            // A PPC's loss over the glitches', on a display only.
            let target = if is_legend(screen.show) {
                target
            } else {
                target.max(ppc_target)
            };
            screen.lost = match held_loss().filter(|_| signal != Signal::Clear || ppc_target > 0.0)
            {
                Some(held) => held,
                None => eased_loss(screen.lost, target, elapsed, less_flashing),
            };
            // **Or, `MERCS_PAGE_STATIC=snowclr`, the original's static** in
            // its place on the frames the original's blink blanks, scaled to
            // the display, sent only when its frame changes; its canvas,
            // model and picture wait, and are drawn again once it clears.
            if blinked && let Some(snow) = r.snow.as_ref() {
                let key = [SNOW_KEY, snow.frame as u8];
                if screen.last != key {
                    screen.last = key.to_vec();
                    pixels.push((screen.rect, scaled(snow, w, h)));
                }
                continue;
            }
            // **Between refreshes a screen keeps the picture it has**: its
            // canvas, its model and its feed wait for the next one. A screen
            // with nothing drawn yet (the first frame, a new upload of the
            // interior, a forced redraw) is drawn at once.
            if !refresh_due && !screen.last.is_empty() {
                continue;
            }
            let started = self.profile.as_ref().map(|_| std::time::Instant::now());
            let state = boot.zip(boot_screen(screen.show)).map(|(b, s)| b.screen(s));
            // **What the page is drawn from** ([`SCREEN_CACHE`]): none while
            // the reactor starts or a mode switch wipes the pages, which move
            // every frame and are drawn every frame; otherwise the glyph
            // atlas and its layout (another atlas, or a restart, moves every
            // glyph) and the page's own readings ([`page_key`]).
            // None either while the map is lost to a device
            // (`instrument::MapLayer::lost`): its pages are drawn, so the
            // map is drawn again.
            let page = (self.cache != CacheMode::Off
                && boot.is_none()
                && before.is_none()
                && !atlas.map.lost)
                .then(|| {
                    let mut key = PageKey::new();
                    key.u64(atlas.id).u32(atlas.restarts);
                    page_key(screen.show, r, mechs, &mut key).then_some(key)
                })
                .flatten();
            let served = page
                .as_ref()
                .zip(screen.cached.as_ref())
                .filter(|(page, cached)| **page == cached.key)
                .map(|(_, cached)| cached);
            let hit = served.is_some();
            let (instances, panels, still) = match served {
                Some(cached) if self.cache == CacheMode::On => {
                    self.tally.served += 1;
                    (
                        cached.instances.clone(),
                        cached.panels.clone(),
                        cached.still,
                    )
                }
                _ => {
                    let mut canvas = Canvas::new((w, h), atlas);
                    // The cockpit's screens are drawn by the device, which
                    // draws the map layer (`radar_map`).
                    canvas.maps = crate::radar_map::on();
                    // **The quads cut to what their shapes reach** (K8,
                    // `radar_map::canvas`'s `tiles`): the same pixels.
                    let radar = crate::radar_map::canvas::parts();
                    canvas.trim = radar.tiles;
                    if let Some((before, switch)) = &before {
                        draw_switching(screen.show, &mut canvas, r, before, *switch, mechs);
                    } else {
                        draw_booting(screen.show, &mut canvas, r, mechs, state);
                    }
                    // **The radio's readout at its cockpit's level**
                    // (`Interior::comms_level`, the Centurion's dimmed
                    // overhead): everything it drew, at that share of its
                    // alpha.
                    if screen.show == Show::Comms && self.interior.comms_level < 1.0 {
                        canvas.fade_since(0, self.interior.comms_level);
                    }
                    // **The still ground the device may keep** (K8, its
                    // `still`).
                    let still = if radar.still {
                        canvas.still.unwrap_or(0)
                    } else {
                        0
                    };
                    if screen.show == Show::Radar
                        && let Some(census) = self.census.as_mut()
                    {
                        census.record(&canvas, still, census_player(r), r.tick);
                    }
                    let instances = crate::instrument::pack(&canvas.instances);
                    let panels = crate::instrument::pack_panels(&canvas.panels);
                    self.tally.drawn += 1;
                    if let Some(cached) = served
                        && (cached.instances != instances || cached.panels != panels)
                    {
                        self.tally.stale += 1;
                        if self.tally.stale <= 20 {
                            println!(
                                "screens: the cache would have shown {} stale at tick {}: its key misses a reading",
                                screen_label(screen.show, r),
                                r.tick
                            );
                        }
                    }
                    screen.cached = page.map(|key| Cached {
                        key,
                        instances: instances.clone(),
                        panels: panels.clone(),
                        still,
                    });
                    (instances, panels, still)
                }
            };
            let mut key = instances.clone();
            key.extend_from_slice(&panels);
            // A map layer drawn again changes the screen though its
            // instances may not.
            key.extend_from_slice(&atlas.map.revision.to_le_bytes());
            if let (Some(profile), Some(started)) = (self.profile.as_mut(), started) {
                profile.tally(
                    screen_label(screen.show, r),
                    started.elapsed(),
                    key == screen.last,
                    hit && self.cache == CacheMode::On,
                );
            }
            // A turning model is new every frame, and its screen with it. In
            // a switch's first half, the page being wiped away carries it.
            let page = crate::enhanced_hud::PAGE_HEIGHT;
            let (holder, wipe) = match &before {
                Some((before, switch)) if switch.leaving_half() => {
                    (before, Some((page * switch.wipe_out, true)))
                }
                Some((_, switch)) => (r, Some((page * switch.wipe_in, false))),
                None => (r, None),
            };
            // **The Clan band's models** (`clan_pages::band_dolls`): over the
            // page, its map round them, each placed in the band's frame and
            // cut at its screen's edge (a card on its way across a seam).
            let band = match screen.show {
                Show::ClanMfd => Some(crate::clan_pages::Part::Centre),
                Show::ClanWing(part) => Some(part),
                _ => None,
            };
            let placed: Vec<(Doll<'m>, Option<[f32; 4]>)> = match (band, screen.show) {
                (Some(part), _) => clan_band_dolls(part, false, holder, mechs, (w, h)),
                // The brow's, placed and coloured as the band's are.
                (None, Show::BrowPane(part)) => clan_band_dolls(part, true, holder, mechs, (w, h)),
                (None, _) => dolls_of(screen.show, holder, mechs)
                    .into_iter()
                    .map(|d| (d, None))
                    .collect(),
            };
            let screen_dolls: Vec<_> = placed
                .into_iter()
                .filter_map(|((model, sections, rect, posed), canvas)| {
                    let mut doll = match canvas {
                        Some(at) => {
                            let mut doll = cut_doll(model, &sections, at, screen.rect, r.tick)?;
                            doll.over = true;
                            doll.colours =
                                sided(crate::clan_pages::doll_colours(&sections), model.mirrored);
                            doll
                        }
                        None => doll(model, &sections, rect, screen.rect, r.tick),
                    };
                    // **The Mech as it stands**, keyed by its pose, so the
                    // device uploads it again only when it moves.
                    if let Some(posed) = posed {
                        doll.key = pose_key(model.key, posed);
                        doll.vertices = posed;
                    }
                    // Scanned in, and gone with its display's tube as that
                    // closes to its line (the shutdown), top first.
                    doll.shown = state.map_or(1.0, |s| {
                        if s.dark || s.flicker {
                            0.0
                        } else {
                            s.scan.min(((s.open - 0.4) / 0.6).clamp(0.0, 1.0))
                        }
                    });
                    // Under the wipe, as much of the model as its page has
                    // left below the line, or has drawn in above it (shown
                    // from its foot either way: simplified), in the page's
                    // units.
                    if let Some((line, erased_above)) = wipe {
                        let [_, top, _, tall] = rect;
                        let share = if erased_above {
                            (top + tall - line) / tall
                        } else {
                            (line - top) / tall
                        };
                        doll.shown = doll.shown.min(share.clamp(0.0, 1.0));
                    }
                    Some(doll)
                })
                .collect();
            // **The ORDNANCE page's picture** while its missile flies, new
            // every frame as a turning model is; not under a switch's wipe
            // or the start-up and failure.
            let camera_feed =
                crate::vr_comfort::camera_feed() && display_of(screen.show) == Some(1);
            let feed = (r.ordnance_feed
                && before.is_none()
                && boot.is_none()
                && display_of(screen.show)
                    .and_then(|d| r.pages.map(|p| p[d].0))
                    .is_some_and(|page| page == crate::cockpit_modes::Page::Ordnance))
            .then(|| ordnance_picture(screen.rect));
            let feed = if camera_feed { Some(screen.rect) } else { feed };
            if key != screen.last || !screen_dolls.is_empty() || feed.is_some() {
                screen.last = key;
                drawn.push((screen.rect, instances, panels, still));
            }
            if camera_feed {
                // The texture was overwritten after its normal instruments. Force
                // a fresh instrument draw on exit, even while the mission is paused.
                screen.last.clear();
            }
            if !camera_feed {
                dolls.extend(screen_dolls);
            }
            feeds.extend(
                feed.map(|[x, y, width, height]| mercs_render::device::InteriorFeed {
                    x,
                    y,
                    width,
                    height,
                }),
            );
        }

        // The stick eased toward the controls, a share of the way a second.
        let seconds = self
            .last_tick
            .map_or(1.0, |t| (r.tick - t).max(0) as f32 / TICKS_PER_SECOND);
        self.last_tick = Some(r.tick);
        let goal = [
            r.turn.clamp(-1.0, 1.0) * STICK_SIDE,
            r.torso_tilt.clamp(-1.0, 1.0) * STICK_TILT,
            r.torso_pan.clamp(-1.0, 1.0) * STICK_TWIST,
        ];
        let follow = 1.0 - (-STICK_FOLLOW * seconds).exp();
        for (lean, goal) in self.lean.iter_mut().zip(goal) {
            *lean += (goal - *lean) * follow;
        }
        self.tally.frames += 1;
        if let Some(profile) = self.profile.as_mut() {
            profile.frame(self.cache, self.tally);
        } else if self.cache == CacheMode::Check && self.tally.frames % SCREEN_PROFILE_FRAMES == 0 {
            println!(
                "screens: the cache checked, {} screens drawn, {} the cache would have served stale",
                self.tally.drawn, self.tally.stale
            );
        }
        let look = scanline_look();
        let scanlines = mercs_render::device::InteriorScanlines {
            // Wrapped at a whole number of rolls, so the band never jumps.
            seconds: ((f64::from(r.tick) / f64::from(TICKS_PER_SECOND))
                % (f64::from(look.roll_seconds.max(0.1)) * 256.0)) as f32,
            ..look
        };
        // Every display shakes with the blows, each its own noise in the
        // shader; quieter under less flashing.
        // The worn displays are never quite steady: their standing noise
        // under any blow's.
        let noise = (self.shaking * if less_flashing { HIT_CALM_SHARE } else { 1.0 })
            .max(wear * WEAR_NOISE);
        let screen_effects = self
            .screens
            .iter()
            .filter(|s| !is_legend(s.show))
            .take(mercs_render::device::MAX_INTERIOR_SCREEN_EFFECTS)
            .map(|s| mercs_render::device::InteriorScreenEffect {
                noise,
                tear: s.worn.tear,
                tear_at: s.worn.tear_at,
                shown: s.worn.shown,
                lost: if r.snow.is_some() { 0.0 } else { s.lost },
                ..mercs_render::device::InteriorScreenEffect::calm(s.rect)
            })
            .collect();
        Frame {
            channels,
            drawn,
            dolls,
            feeds,
            pixels,
            parts: self.parts(turn, r.hud.throttle),
            scanlines,
            screen_effects,
            damage,
        }
    }

    /// **The parts about the eye**: the interior and its glass as `turn`
    /// has them; the throttle's lever turned about its pivot to the
    /// throttle's place on the scale; the stick's grip leant about its
    /// gimbal.
    #[must_use]
    pub fn parts(&self, turn: [[f32; 3]; 3], throttle: f32) -> [[[f32; 4]; 3]; 4] {
        let fixed: [[f32; 4]; 3] =
            std::array::from_fn(|r| [turn[r][0], turn[r][1], turn[r][2], 0.0]);
        let mut parts = [fixed; 4];
        if let Some(lever) = self.interior.movers.get("THROTTLE_lever") {
            let angle = throttle_angle(throttle);
            parts[1] = about(
                turn,
                lever.pivot,
                rotation(lever.axis, (THROTTLE_AT_REST - angle).to_radians()),
            );
        }
        if let Some(grip) = self.interior.movers.get("STICK_grip") {
            let [side, tilt, twist] = self.lean;
            // Fore and aft about the mover's own axis (the torso tilted up
            // draws it back), to the side about the chassis's forward axis
            // and twisted about its up, each toward the pilot's left for a
            // positive input (+x is the chassis's left, and a positive turn
            // or pan is to the left).
            let lean = multiply(
                rotation(grip.axis, tilt.to_radians()),
                multiply(
                    rotation([0.0, 0.0, 1.0], -side.to_radians()),
                    rotation([0.0, 1.0, 0.0], twist.to_radians()),
                ),
            );
            parts[2] = about(turn, grip.pivot, lean);
        }
        parts
    }
}

/// The dash's lamps in the lamp test, each in its lit colour.
const DASH_TEST: [[f32; 3]; 8] = [AMBER, RED, GREEN, GREEN, RED, RED, AMBER, GREEN];
/// The stack's lamps' colours: ENGAGE AT WILL amber, ATTACK red, DEFEND and
/// FORMATION green.
const STACK_COLOURS: [[f32; 3]; 4] = [AMBER, RED, GREEN, GREEN];

fn on(colour: [f32; 3]) -> [f32; 4] {
    [colour[0], colour[1], colour[2], 1.0]
}

fn lit_or_test(light: [f32; 4], colour: [f32; 3], test: bool) -> [f32; 4] {
    if test { on(colour) } else { light }
}

/// **A dash annunciator**, by its place on the panel:
///
/// - HEAT amber at the second threshold (65), red at the third (80);
/// - SHUTDOWN blinking red while a shutdown is due, amber once overridden,
///   steady red while shut down;
/// - JUMP JETS green charged, amber recharging, dark for a chassis with none;
/// - MISSILE LOCK green on a lock or the group lock, amber on the partial;
/// - CRITICAL amber once any section's structure is hit, red once one is lost;
/// - AMMO red while a weapon has run dry;
/// - MASC amber while it runs, red while its gauge costs the legs;
/// - POWER green running, amber starting, red shut down, dark dead.
#[must_use]
pub fn dash_lamp(index: usize, hud: &HudState, blink: bool) -> [f32; 4] {
    let lit = |c: Option<[f32; 3]>| c.map_or(OFF, on);
    match index {
        0 => lit(if hud.heat >= HEAT_THRESHOLDS[2] {
            Some(RED)
        } else if hud.heat >= HEAT_THRESHOLDS[1] {
            Some(AMBER)
        } else {
            None
        }),
        1 => lit(match (hud.lifecycle, hud.heat_warning) {
            (Lifecycle::Shutdown, _) => Some(RED),
            (_, HeatWarning::Imminent) => blink.then_some(RED),
            (_, HeatWarning::Overridden) => Some(AMBER),
            _ => None,
        }),
        2 => lit(hud
            .jump_fuel
            .map(|f| if f >= 0.999 { GREEN } else { AMBER })),
        3 => lit(match hud.reticle_kind {
            ReticleKind::MissileLock | ReticleKind::GroupLock => Some(GREEN),
            ReticleKind::PartialLock => Some(AMBER),
            _ => None,
        }),
        4 => lit(if hud.sections.iter().any(|s| s.destroyed) {
            Some(RED)
        } else if hud.sections.iter().any(|s| s.internal < 0.999) {
            Some(AMBER)
        } else {
            None
        }),
        5 => lit(hud
            .weapons
            .iter()
            .any(|w| w.present && w.rounds == Some(0))
            .then_some(RED)),
        6 => lit(hud.masc.then_some(if hud.masc_over { RED } else { AMBER })),
        7 => lit(match hud.lifecycle {
            Lifecycle::Running => Some(GREEN),
            Lifecycle::Starting => Some(AMBER),
            Lifecycle::Shutdown => Some(RED),
            Lifecycle::Dead => None,
        }),
        _ => OFF,
    }
}

/// The HUD's places of the chassis's first eight weapons, in its own order:
/// the HUD holds them as the recovered columns lay them out, by location,
/// so they are ordered by the chassis slot each carries.
fn first_weapons(hud: &HudState) -> Vec<usize> {
    let mut places: Vec<usize> = (0..WEAPON_SLOTS)
        .filter(|&i| hud.weapons[i].present)
        .collect();
    places.sort_by_key(|&i| hud.weapons[i].slot);
    places.truncate(8);
    places
}

/// **A weapon's annunciator**: red out of ammunition, else by its cycle,
/// green ready or firing, amber recycling; dark with no weapon. **The
/// selected weapon's blinks** in its colour (`blink` the half of the cycle
/// it is lit in). The owner, 2026-09-28: a white flash made the lamp's
/// word illegible, so there is none.
#[must_use]
pub fn weapon_lamp(w: &mercs_render::hud::WeaponState, blink: bool) -> [f32; 4] {
    if !w.present {
        return OFF;
    }
    let lit = if w.rounds == Some(0) {
        on(RED)
    } else {
        match w.phase {
            WeaponPhase::Ready | WeaponPhase::Firing => on(GREEN),
            WeaponPhase::Recycling => on(AMBER),
            WeaponPhase::Absent => return OFF,
        }
    };
    if w.selected && !blink { OFF } else { lit }
}

/// The heat's share of the gauge: against the last threshold, where the
/// shutdown is certain.
fn heat_share(heat: f32) -> f32 {
    (heat / HEAT_THRESHOLDS[3]).clamp(0.0, 1.0)
}

/// The share of a bin's full measure at or under which its ammunition's bar
/// turns amber.
const AMMO_LOW: f32 = 0.25;

/// **The two ammunition bins the dash's bars show**: the rounds left in the
/// first missile launcher's bin (a name with `RM` in it: LRM, SRM, MRM) and in
/// the first other bin (an autocannon's, a Gauss rifle's, a machine gun's),
/// each `None` where the Mech carries no such weapon or it is destroyed. A
/// weapon with no bin (a laser, a PPC) is neither.
fn ammo_bins(weapons: &[mercs_render::hud::WeaponState]) -> [Option<i32>; 2] {
    let missile = |w: &mercs_render::hud::WeaponState| w.name.windows(2).any(|n| n == b"RM");
    let first = |want_missile: bool| {
        weapons
            .iter()
            .find(|w| w.present && !w.destroyed && w.rounds.is_some() && missile(w) == want_missile)
            .and_then(|w| w.rounds)
    };
    [first(true), first(false)]
}

/// A gauge's `i`th of `n` segments at `share` of its arc: lit in its own
/// colour or `colour`, or off.
fn segment(i: usize, n: usize, share: f32, colour: Option<[f32; 3]>) -> [f32; 4] {
    let lit = (share * n as f32).round() as usize;
    match (i < lit, colour) {
        (true, Some(c)) => on(c),
        (true, None) => AUTHORED,
        (false, _) => [-1.0, -1.0, -1.0, SEGMENT_OFF],
    }
}

/// The lever's angle on the quadrant at a signed throttle.
fn throttle_angle(throttle: f32) -> f32 {
    let t = throttle.clamp(-1.0, 1.0);
    if t >= 0.0 {
        THROTTLE_ZERO + (THROTTLE_FULL - THROTTLE_ZERO) * t
    } else {
        THROTTLE_ZERO + (THROTTLE_ZERO - THROTTLE_REVERSE) * t
    }
}

type Matrix = [[f32; 3]; 3];

/// A turn of `angle` radians about the unit `axis`, right-handed.
fn rotation(axis: [f32; 3], angle: f32) -> Matrix {
    let length = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2])
        .sqrt()
        .max(1e-6);
    let [x, y, z] = axis.map(|a| a / length);
    let (s, c) = angle.sin_cos();
    let k = 1.0 - c;
    [
        [c + x * x * k, x * y * k - z * s, x * z * k + y * s],
        [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
        [z * x * k - y * s, z * y * k + x * s, c + z * z * k],
    ]
}

fn multiply(a: Matrix, b: Matrix) -> Matrix {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
}

/// The rows placing a part turned by `local` about `pivot`, then by `turn`.
fn about(turn: Matrix, pivot: [f32; 3], local: Matrix) -> [[f32; 4]; 3] {
    let linear = multiply(turn, local);
    // p' = turn (pivot + local (p - pivot)) = linear p + turn (pivot - local pivot)
    let moved: [f32; 3] =
        std::array::from_fn(|r| pivot[r] - (0..3).map(|k| local[r][k] * pivot[k]).sum::<f32>());
    std::array::from_fn(|r| {
        [
            linear[r][0],
            linear[r][1],
            linear[r][2],
            (0..3).map(|k| turn[r][k] * moved[k]).sum(),
        ]
    })
}

// ------------------------------------------------------------ the screens

/// The kit's segment ink and its display's (`cockpit_kit.readout_content`,
/// sRGB), the unlit segments' ghost a fourteenth of it.
const INK: Colour = [51, 242, 102, 255];
const INK_AMBER: Colour = [255, 150, 30, 255];
const INK_RED: Colour = [255, 60, 40, 255];
const PAPER: Colour = [0, 0, 0, 255];
/// A stand-in's ground, its title's band and its tag.
const STAND_IN_GROUND: Colour = [2, 8, 4, 255];
const STAND_IN_BAND: Colour = [6, 40, 16, 255];
const STAND_IN_TAG: Colour = [20, 90, 40, 255];
/// A legend's field and its words, sRGB: the kit's lit amber field and its
/// pale lettering (`cockpit_kit.annunciator_panel`), so a lamp recoloured
/// green or red keeps its words white on its new colour
/// (`hardware::interior::powered`).
const FIELD: Colour = [203, 154, 56, 255];
const LETTERING: Colour = [250, 243, 225, 255];
/// **The words' dark rim** and its width, a share of their size: without
/// it the pale words wash into a lit field (the owner, 2026-09-29). Black
/// has no saturated part, so a recoloured lamp leaves it black
/// (`hardware::interior::powered`).
const RIM: Colour = [0, 0, 0, 255];
const RIM_WIDTH: f32 = 0.05;

/// **Digits in seven segments**, italic, each unlit segment faintly there
/// (a fourteenth of the ink): `cockpit_kit.seven_segment`, each segment a
/// quad sheared by its height above the digits' foot.
fn seven_segment(c: &mut Canvas<'_>, text: &str, x: f32, y: f32, cw: f32, ch: f32, ink: Colour) {
    const SEGMENTS: [(char, &str); 11] = [
        ('0', "abcdef"),
        ('1', "bc"),
        ('2', "abged"),
        ('3', "abgcd"),
        ('4', "fgbc"),
        ('5', "afgcd"),
        ('6', "afgedc"),
        ('7', "abc"),
        ('8', "abcdefg"),
        ('9', "abcfgd"),
        ('-', "g"),
    ];
    let ghost = [
        (f32::from(ink[0]) * 0.07) as u8,
        (f32::from(ink[1]) * 0.07) as u8,
        (f32::from(ink[2]) * 0.07) as u8,
        255,
    ];
    let t = cw * 0.2;
    let gap = t * 0.35;
    let half = ch / 2.0;
    let foot = y + ch;
    let shear = |px: f32, py: f32| [px + (foot - py) * 0.12, py];
    for (k, character) in text.chars().enumerate() {
        let lit = SEGMENTS
            .iter()
            .find(|(c, _)| *c == character)
            .map_or("", |(_, s)| s);
        let x0 = x + k as f32 * cw * 1.35;
        let shapes = [
            ('a', (x0 + gap, y, x0 + cw - gap, y + t)),
            (
                'g',
                (
                    x0 + gap,
                    y + half - t / 2.0,
                    x0 + cw - gap,
                    y + half + t / 2.0,
                ),
            ),
            ('d', (x0 + gap, y + ch - t, x0 + cw - gap, y + ch)),
            ('f', (x0, y + gap, x0 + t, y + half - gap)),
            ('e', (x0, y + half + gap, x0 + t, y + ch - gap)),
            ('b', (x0 + cw - t, y + gap, x0 + cw, y + half - gap)),
            ('c', (x0 + cw - t, y + half + gap, x0 + cw, y + ch - gap)),
        ];
        for (name, (a, b, cx, d)) in shapes {
            let colour = if lit.contains(name) { ink } else { ghost };
            c.convex(
                [shear(a, b), shear(cx, b), shear(cx, d), shear(a, d)],
                colour,
            );
        }
    }
}

/// A gauge's number over its unit, as the kit's readout lays it out.
fn readout(c: &mut Canvas<'_>, value: i32, unit: &str, ink: Colour) {
    let (wf, hf) = (c.size.0 as f32, c.size.1 as f32);
    c.fill_rect([0.0, 0.0, wf, hf], 0.0, PAPER);
    let digits = format!("{:>3}", value.clamp(-99, 999));
    let (cw, ch) = (wf * 0.17, hf * 0.46);
    let x = (wf - cw * (3.0 * 1.35 - 0.35)) / 2.0;
    seven_segment(c, &digits, x, hf * 0.14, cw, ch, ink);
    let dim = [
        (f32::from(ink[0]) * 0.8) as u8,
        (f32::from(ink[1]) * 0.8) as u8,
        (f32::from(ink[2]) * 0.8) as u8,
        255,
    ];
    // Its scanlines are the screen shader's, as every display's are
    // (`SCANLINE_DEPTH`).
    c.text([wf / 2.0, hf * 0.86], hf * 0.16, unit, dim, Align::Centre);
}

/// **A display's stand-in**: its assignment across the top, a few live
/// lines, and its label as a stand-in, in the kit's ink.
fn stand_in(c: &mut Canvas<'_>, title: &str, lines: &[String]) {
    let (wf, hf) = (c.size.0 as f32, c.size.1 as f32);
    c.fill_rect([0.0, 0.0, wf, hf], 0.0, STAND_IN_GROUND);
    let big = hf * 0.17;
    let small = hf * 0.105;
    let margin = hf * 0.05;
    c.fill_rect([0.0, 0.0, wf, big * 1.35], 0.0, STAND_IN_BAND);
    c.text([margin, big * 1.1], big, title, INK, Align::Left);
    for (k, line) in lines.iter().enumerate() {
        c.text(
            [margin, big * 1.35 + (k as f32 + 1.2) * small * 1.3],
            small,
            line,
            INK,
            Align::Left,
        );
    }
    c.text(
        [wf - margin, hf - margin],
        small * 0.8,
        "STAND-IN",
        STAND_IN_TAG,
        Align::Right,
    );
}

/// **A lamp's legend**: its words, a line each, centred on the lens's field,
/// as large as the longest lets them be, each rimmed in black. No words,
/// the field alone.
fn legend(c: &mut Canvas<'_>, lines: &[&str]) {
    let (wf, hf) = (c.size.0 as f32, c.size.1 as f32);
    c.fill_rect([0.0, 0.0, wf, hf], 0.0, FIELD);
    if lines.is_empty() {
        return;
    }
    // The size that fits the longest line across 84% of the field and every
    // line down 78% of it.
    let widest = lines
        .iter()
        .map(|l| c.atlas.width(100.0, l))
        .fold(0.0f32, f32::max);
    let (ascent, descent) = c.atlas.metrics(100.0);
    let unit = (ascent - descent) / 100.0;
    // The rim stands its width out at either end of the line.
    let size = (wf * 0.84 / (widest.max(1.0) / 100.0 + 2.0 * RIM_WIDTH))
        .min(hf * 0.78 / (lines.len() as f32 * unit));
    let (ascent, descent) = c.atlas.metrics(size);
    let line = ascent - descent;
    let block = line * lines.len() as f32;
    for (k, words) in lines.iter().enumerate() {
        let baseline = (hf - block) / 2.0 + k as f32 * line + ascent;
        c.text_rimmed(
            [wf / 2.0, baseline],
            size,
            words,
            LETTERING,
            RIM,
            size * RIM_WIDTH,
            Align::Centre,
        );
    }
}

/// **The dash's legends**, in the panel's order (its top row left to
/// right, then the bottom), a line each.
const DASH_WORDS: [&[&str]; 8] = [
    &["HEAT"],
    &["SHUTDOWN"],
    &["JUMP", "JETS"],
    &["MISSILE", "LOCK"],
    &["CRITICAL"],
    &["AMMO"],
    &["MASC"],
    &["POWER"],
];
/// **The master lamps' legends** (the Commando's overhead).
const MASTER_WORDS: [&[&str]; 2] = [&["MASTER", "CAUTION"], &["MASTER", "WARNING"]];
/// The master lamps' channels and legends, as the layout's `as` names them.
const MASTER_CHANNELS: [&str; 2] = ["master/master_caution", "master/master_warning"];

/// **The master lamps** (the owner, 2026-10-30): MASTER WARNING flashing
/// red while any of the dash's HEAT, SHUTDOWN, CRITICAL or AMMO is red;
/// else MASTER CAUTION steady amber while any of HEAT, SHUTDOWN or CRITICAL
/// is amber or MASC runs ([`dash_lamp`]'s rules).
fn master_lamps(hud: &HudState, blink: bool) -> [[f32; 4]; 2] {
    let [caution, warning] = master_state(hud);
    if warning {
        [OFF, if blink { on(RED) } else { OFF }]
    } else if caution {
        [on(AMBER), OFF]
    } else {
        [OFF, OFF]
    }
}

/// **Whether MASTER CAUTION and MASTER WARNING are called**, the
/// Commando's lamps' rule ([`master_lamps`]), which the Clan band's light
/// bar reads too (`clan_pages::bar_state`), so both cockpits mean the same
/// by each.
pub(crate) fn master_state(hud: &HudState) -> [bool; 2] {
    let warning = hud.heat >= HEAT_THRESHOLDS[2]
        || hud.lifecycle == Lifecycle::Shutdown
        || hud.heat_warning == HeatWarning::Imminent
        || hud.sections.iter().any(|s| s.destroyed)
        || hud.weapons.iter().any(|w| w.present && w.rounds == Some(0));
    let caution = hud.heat >= HEAT_THRESHOLDS[1]
        || hud.heat_warning == HeatWarning::Overridden
        || hud.sections.iter().any(|s| s.internal < 0.999)
        || hud.masc;
    [caution, warning]
}

/// **The bearing the torso faces**, whole degrees, as the HUD's compass
/// reads it (`enhanced_hud`'s strip: the legs' heading and the torso's
/// pan, negated, rising to the right, floored as its box shows it).
fn bearing(hud: &HudState) -> i32 {
    ((-(hud.heading_degrees + hud.torso_twist_degrees))
        .rem_euclid(360.0)
        .floor() as i32)
        % 360
}

/// **The heading display**: the bearing in three seven-segment digits over
/// a strip of the compass, its ticks every ten degrees and the cardinal
/// points named, the bearing at the strip's middle.
fn heading(c: &mut Canvas<'_>, bearing: i32) {
    let (wf, hf) = (c.size.0 as f32, c.size.1 as f32);
    c.fill_rect([0.0, 0.0, wf, hf], 0.0, PAPER);
    let strip = hf * 0.3;
    let span = 60.0; // degrees across the strip
    let first = (bearing - 30).div_euclid(10) * 10;
    for k in 0..8 {
        let d = first + k * 10;
        let x = wf / 2.0 + (d - bearing) as f32 / span * wf;
        if !(0.0..=wf).contains(&x) {
            continue;
        }
        let major = d.rem_euclid(30) == 0;
        c.line(
            [x, strip],
            [x, strip - hf * if major { 0.1 } else { 0.05 }],
            2.0,
            INK,
        );
        if major {
            let name = match d.rem_euclid(360) {
                0 => "N".to_owned(),
                90 => "E".to_owned(),
                180 => "S".to_owned(),
                270 => "W".to_owned(),
                other => format!("{}", other / 10),
            };
            c.text([x, strip - hf * 0.17], hf * 0.12, &name, INK, Align::Centre);
        }
    }
    c.line(
        [wf / 2.0, strip + hf * 0.02],
        [wf / 2.0, strip - hf * 0.12],
        3.0,
        INK_AMBER,
    );
    let digits = format!("{:03}", bearing.rem_euclid(360));
    let (cw, ch) = (wf * 0.13, hf * 0.5);
    let x = (wf - cw * (3.0 * 1.35 - 0.35)) / 2.0;
    seven_segment(c, &digits, x, hf * 0.4, cw, ch, INK);
}

/// **The comms panel's readout**: the channel in three seven-segment
/// digits, RX lit green while a radio line is heard and TX amber while an
/// order goes out, each dim otherwise.
fn comms(c: &mut Canvas<'_>, radio: Radio) {
    let (wf, hf) = (c.size.0 as f32, c.size.1 as f32);
    c.fill_rect([0.0, 0.0, wf, hf], 0.0, PAPER);
    let digits = format!("{:03}", radio.channel % 1000);
    let (cw, ch) = (wf * 0.13, hf * 0.62);
    seven_segment(c, &digits, wf * 0.06, hf * 0.19, cw, ch, INK);
    let dim = |ink: Colour| [ink[0] / 6, ink[1] / 6, ink[2] / 6, 255];
    for (k, (word, lit, ink)) in [
        ("RX", radio.receiving, INK),
        ("TX", radio.transmitting, INK_AMBER),
    ]
    .into_iter()
    .enumerate()
    {
        let y = hf * (0.38 + 0.4 * k as f32);
        c.text(
            [wf * 0.84, y],
            hf * 0.3,
            word,
            if lit { ink } else { dim(ink) },
            Align::Centre,
        );
    }
}

/// **The stack's legends**: the lance's orders.
const STACK_WORDS: [&[&str]; 4] = [
    &["ENGAGE", "AT WILL"],
    &["ATTACK"],
    &["DEFEND"],
    &["FORMATION"],
];

/// **A weapon's legend**: its catalog name as the BattleTech weapon it is,
/// short, as the owner's reference HUD writes them (M LASER, LRM 15, AC/5).
/// The catalog's names (`mercs_sim::weapon_catalog`), a leading `c` a Clan
/// record's; the mapping is the designations survey's
/// (`imports/hud-reference/designations/REPORT.md`). A name it does not
/// know is shown as the catalog has it.
pub(crate) fn weapon_label(bytes: &[u8]) -> String {
    let raw = name(bytes);
    // A Clan record's `c`, before the name proper (`cERMLAS`, `cLRM20`).
    let bare = match raw.strip_prefix('c') {
        Some(rest)
            if rest.starts_with(|c: char| c.is_ascii_uppercase() || c == 'e' || c == 'u') =>
        {
            rest
        }
        _ => raw.as_str(),
    };
    let upper = bare.to_ascii_uppercase();
    let sized = |prefix: &str, shown: &str| {
        upper
            .strip_prefix(prefix)
            .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            .map(|n| format!("{shown}{n}"))
    };
    let fixed = match upper.as_str() {
        "MLAS" => Some("M LASER"),
        "SLAS" => Some("S LASER"),
        "LLAS" => Some("L LASER"),
        "ERMLAS" => Some("ER M LASER"),
        "ERSLAS" => Some("ER S LASER"),
        "ERLLAS" => Some("ER L LASER"),
        "MPLAS" => Some("M PULSE"),
        "SPLAS" => Some("S PULSE"),
        "LPLAS" => Some("L PULSE"),
        "PPC" => Some("PPC"),
        "ERPPC" => Some("ER PPC"),
        "GAUSS" => Some("GAUSS"),
        "FLAMER" => Some("FLAMER"),
        "MGUN" => Some("MG"),
        "NARC" => Some("NARC"),
        "AMS" => Some("AMS"),
        "ARROWIV" => Some("ARROW IV"),
        _ => None,
    };
    fixed
        .map(str::to_owned)
        .or_else(|| sized("SSRM", "STREAK "))
        .or_else(|| sized("LRM", "LRM "))
        .or_else(|| sized("SRM", "SRM "))
        .or_else(|| sized("LBAC", "LB-X "))
        .or_else(|| sized("UAC", "UAC/"))
        .or_else(|| sized("AC", "AC/"))
        .unwrap_or(raw)
}

fn name(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_owned()
}

fn percent(v: f32) -> i32 {
    (v.clamp(0.0, 1.0) * 100.0).round() as i32
}

/// What one screen shows this frame.
/// **A dash display's page under the Enhanced HUD** (E6): the Active
/// cockpit's target, console and damage, or the quiet pages, dimmed in the
/// Quiet cockpit; and the marks saying which of its pages it stands on.
fn dash_page(
    c: &mut Canvas<'_>,
    r: &Readings,
    mechs: &crate::enhanced_hud::Mechs<'_>,
    display: usize,
) {
    use crate::cockpit_modes::Page;
    use crate::enhanced_hud as hud_pages;
    let Some((page, at, of)) = r.pages.map(|p| p[display]) else {
        return;
    };
    let hud = &r.hud;
    let modelled = doll_on(r, mechs, display).is_some();
    match page {
        Page::Target => hud_pages::target_page(c, hud, mechs.target.as_ref(), modelled),
        Page::Console => hud_pages::console_page(
            c,
            hud,
            r.tick,
            r.ground.as_ref(),
            &r.detected,
            r.boot
                .map_or(1.0, |b| b.screen(crate::boot::Screen::DashCentre).grow),
        ),
        Page::Damage => hud_pages::damage_page(c, hud, mechs.own.as_ref(), modelled),
        Page::Log => hud_pages::log_page(c, hud, &r.log, r.tick, r.dim),
        Page::Mission => hud_pages::mission_page(c, hud, r.dim),
        Page::HeatWeapons => hud_pages::heat_page(c, hud, &mechs.own_weapons, r.tick, r.dim),
        Page::Ordnance => hud_pages::ordnance_page(c, r.ordnance_feed, r.dim),
    }
    hud_pages::page_marks(c, at, of, r.dim);
}

/// **The ORDNANCE page's picture in the atlas**, for its screen at
/// `screen`: [`crate::enhanced_hud::ORDNANCE_PICTURE`] in the page's units.
fn ordnance_picture(screen: [u32; 4]) -> [u32; 4] {
    let unit = screen[3] as f32 / crate::enhanced_hud::PAGE_HEIGHT;
    let [px, py, pw, ph] = crate::enhanced_hud::ORDNANCE_PICTURE;
    [
        screen[0] + (px * unit).round() as u32,
        screen[1] + (py * unit).round() as u32,
        (pw * unit).round().max(1.0) as u32,
        (ph * unit).round().max(1.0) as u32,
    ]
}

/// The dash display a screen is, left, centre or right.
fn display_of(show: Show) -> Option<usize> {
    match show {
        Show::Target => Some(0),
        Show::Radar => Some(1),
        Show::Damage | Show::Status => Some(2),
        _ => None,
    }
}

/// A dash display's 3D model as [`doll_on`] finds it: the silhouette, the
/// sections it is coloured by, the page's reserved rectangle and the posed
/// vertices where there are any.
type Doll<'m> = (
    &'m crate::mech_silhouette::Silhouette,
    [mercs_render::hud::SectionState; mercs_render::hud::SECTIONS],
    [f32; 4],
    Option<&'m [mercs_render::device::DollVertex]>,
);

/// **The 3D model a dash display carries** (E5), where its page is the
/// target's or the damage's, the Mech it shows has a model (its card's
/// silhouettes, built from its archive faces) and the player has the
/// models (`enhanced_hud::dash_models`): the model, the sections it is
/// coloured by, and the page's reserved rectangle.
fn doll_on<'m>(
    r: &Readings,
    mechs: &'m crate::enhanced_hud::Mechs<'m>,
    display: usize,
) -> Option<Doll<'m>> {
    use crate::cockpit_modes::Page;
    use crate::enhanced_hud::{DAMAGE_MODEL, TARGET_MODEL};
    if !crate::enhanced_hud::dash_models() {
        return None;
    }
    match r.pages?[display].0 {
        Page::Target => target_doll(r, mechs, TARGET_MODEL),
        Page::Damage => own_doll(r, mechs, DAMAGE_MODEL),
        _ => None,
    }
}

/// The silhouette a card's 3D model is built from, where it has one.
fn shape_of<'m>(
    card: Option<&'m crate::enhanced_hud::Card<'m>>,
) -> Option<&'m crate::mech_silhouette::Silhouette> {
    card.and_then(|c| c.silhouette)
        .filter(|s| !s.doll.is_empty())
}

/// **The target's 3D model** in the page's rectangle `rect`: while there is
/// a target standing and its card has a model, coloured by its sections,
/// **as the Mech stands** (the owner, 2026-10-02) where it is posed.
fn target_doll<'m>(
    r: &Readings,
    mechs: &'m crate::enhanced_hud::Mechs<'m>,
    rect: [f32; 4],
) -> Option<Doll<'m>> {
    let target = r.hud.target.as_ref().filter(|t| !t.destroyed)?;
    Some((
        shape_of(mechs.target.as_ref())?,
        target.sections?,
        rect,
        mechs.target.as_ref().and_then(|c| c.posed.as_deref()),
    ))
}

/// **The own Mech's 3D model** in the page's rectangle `rect`, coloured as
/// its figure on the HUD is (`enhanced_hud::own_figure`).
fn own_doll<'m>(
    r: &Readings,
    mechs: &'m crate::enhanced_hud::Mechs<'m>,
    rect: [f32; 4],
) -> Option<Doll<'m>> {
    Some((
        shape_of(mechs.own.as_ref())?,
        crate::enhanced_hud::own_figure(&r.hud.sections),
        rect,
        mechs.own.as_ref().and_then(|c| c.posed.as_deref()),
    ))
}

/// **Whether the status display shows its split page**: where the right
/// display's page is the damage.
fn split(r: &Readings) -> bool {
    r.pages
        .is_some_and(|p| p[2].0 == crate::cockpit_modes::Page::Damage)
}

/// **The status page's two models** (the target's over the own Mech's), as
/// [`doll_on`] finds a page's one.
fn status_dolls<'m>(
    r: &Readings,
    mechs: &'m crate::enhanced_hud::Mechs<'m>,
) -> [Option<Doll<'m>>; 2] {
    use crate::enhanced_hud::{STATUS_OWN_MODEL, STATUS_TARGET_MODEL};
    if !crate::enhanced_hud::dash_models() {
        return [None, None];
    }
    [
        target_doll(r, mechs, STATUS_TARGET_MODEL),
        own_doll(r, mechs, STATUS_OWN_MODEL),
    ]
}

/// **Whether the Clan band's 3D models stand** (the owner, 2026-11-01:
/// the paper dolls as the Inner Sphere's pages draw them), the own Mech's
/// then the target's: where [`own_doll`] and [`target_doll`] find one.
pub(crate) fn clan_models(r: &Readings, mechs: &crate::enhanced_hud::Mechs<'_>) -> [bool; 2] {
    if !crate::enhanced_hud::dash_models() {
        return [false, false];
    }
    [
        own_doll(r, mechs, [0.0; 4]).is_some(),
        target_doll(r, mechs, [0.0; 4]).is_some(),
    ]
}

/// **The 3D models a Clan band screen carries** (`clan_pages::band_dolls`;
/// a `brow`'s pane `clan_pages::brow_dolls`),
/// each with its rectangle on the screen's canvas of `size`, which may
/// reach past it ([`cut_doll`]); its page rectangle (the Inner Sphere's
/// units, for a switch's wipe) the same in the page's units.
fn clan_band_dolls<'m>(
    part: crate::clan_pages::Part,
    brow: bool,
    r: &Readings,
    mechs: &'m crate::enhanced_hud::Mechs<'m>,
    size: (u32, u32),
) -> Vec<(Doll<'m>, Option<[f32; 4]>)> {
    if !crate::enhanced_hud::dash_models() {
        return Vec::new();
    }
    let page = crate::enhanced_hud::PAGE_HEIGHT / size.1 as f32;
    let placed = if brow {
        crate::clan_pages::brow_dolls(part, r, size)
    } else {
        crate::clan_pages::band_dolls(part, r, size)
    };
    placed
        .into_iter()
        .filter_map(|(which, at)| {
            let rect = at.map(|v| v * page);
            let doll = if which == 0 {
                own_doll(r, mechs, rect)
            } else {
                target_doll(r, mechs, rect)
            }?;
            Some((doll, Some(at)))
        })
        .collect()
}

/// **The 3D models a screen carries**: the status page's two, else its
/// page's one ([`doll_on`]), else none (the Clan band's are
/// [`clan_band_dolls`]).
fn dolls_of<'m>(
    show: Show,
    r: &Readings,
    mechs: &'m crate::enhanced_hud::Mechs<'m>,
) -> Vec<Doll<'m>> {
    if show == Show::Status && split(r) {
        return status_dolls(r, mechs).into_iter().flatten().collect();
    }
    display_of(show)
        .and_then(|d| doll_on(r, mechs, d))
        .into_iter()
        .collect()
}

/// **A posed doll's key**: its chassis's, mixed with every corner's place
/// (FNV-1a over the bits), so a Mech standing still keeps one upload and a
/// moving one is uploaded as it moves.
fn pose_key(chassis: u64, posed: &[mercs_render::device::DollVertex]) -> u64 {
    posed
        .iter()
        .flat_map(|v| v.position)
        .fold(chassis ^ 0x9E37_79B9_7F4A_7C15, |h, c| {
            (h ^ u64::from(c.to_bits())).wrapping_mul(0x0100_0000_01b3)
        })
}

/// **The dash's 3D model** (E5) of `model`, its archive faces, coloured
/// by `sections`, in the page's reserved rectangle `page_rect` (the first
/// board's pixels) of the screen at `screen` in the atlas, at mission tick
/// `tick`: a view from a little above, orthographic, turning once every
/// [`DOLL_TURN_SECONDS`] about the model's middle; fitted to its turning
/// reach and its height so it keeps its size all the way round.
#[must_use]
pub fn doll<'m>(
    model: &'m crate::mech_silhouette::Silhouette,
    sections: &[mercs_render::hud::SectionState; mercs_render::hud::SECTIONS],
    page_rect: [f32; 4],
    screen: [u32; 4],
    tick: i32,
) -> mercs_render::device::InteriorDoll<'m> {
    let unit = screen[3] as f32 / crate::enhanced_hud::PAGE_HEIGHT;
    let [px, py, pw, ph] = page_rect;
    let x = screen[0] + ((px + DOLL_INSET) * unit).round() as u32;
    let y = screen[1] + ((py + DOLL_INSET) * unit).round() as u32;
    let width = ((pw - 2.0 * DOLL_INSET) * unit).round().max(1.0) as u32;
    let height = ((ph - 2.0 * DOLL_INSET) * unit).round().max(1.0) as u32;
    doll_in(model, sections, [x, y, width, height], tick)
}

/// **A Clan band's model cut at its screen's edge** (a card on its way
/// across a seam, the owner, 2026-11-01): fitted to its whole rectangle
/// `at` (`[x, y, width, height]` on the canvas of the screen at `screen` in
/// the atlas, drawn in as [`doll`] draws one), then its viewport cut to
/// the screen and its projection moved to match, so each screen draws its
/// own share of the one model and nothing lands on a neighbour in the
/// atlas. `None` where none of it is on the screen. Uncut, its numbers are
/// [`doll`]'s.
fn cut_doll<'m>(
    model: &'m crate::mech_silhouette::Silhouette,
    sections: &[mercs_render::hud::SectionState; mercs_render::hud::SECTIONS],
    at: [f32; 4],
    screen: [u32; 4],
    tick: i32,
) -> Option<mercs_render::device::InteriorDoll<'m>> {
    let inset = DOLL_INSET * screen[3] as f32 / crate::enhanced_hud::PAGE_HEIGHT;
    let x = i64::from(screen[0]) + (at[0] + inset).round() as i64;
    let y = i64::from(screen[1]) + (at[1] + inset).round() as i64;
    let width = (at[2] - 2.0 * inset).round().max(1.0) as i64;
    let height = (at[3] - 2.0 * inset).round().max(1.0) as i64;
    let x0 = x.max(i64::from(screen[0]));
    let y0 = y.max(i64::from(screen[1]));
    let x1 = (x + width).min(i64::from(screen[0] + screen[2]));
    let y1 = (y + height).min(i64::from(screen[1] + screen[3]));
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let mut doll = doll_in(model, sections, [0, 0, width as u32, height as u32], tick);
    if [x0, y0, x1 - x0, y1 - y0] != [x, y, width, height] {
        // The whole viewport's clip space onto the cut one's: x' = a x + b,
        // its w one (the projection is orthographic).
        let (cw, ch) = ((x1 - x0) as f32, (y1 - y0) as f32);
        let ax = width as f32 / cw;
        let bx = (2.0 * (x - x0) as f32 + width as f32) / cw - 1.0;
        let ay = height as f32 / ch;
        let by = 1.0 - (2.0 * (y - y0) as f32 + height as f32) / ch;
        for c in 0..4 {
            doll.clip[c * 4] *= ax;
            doll.clip[c * 4 + 1] *= ay;
        }
        doll.clip[12] += bx;
        doll.clip[13] += by;
    }
    doll.x = x0 as u32;
    doll.y = y0 as u32;
    doll.width = (x1 - x0) as u32;
    doll.height = (y1 - y0) as u32;
    Some(doll)
}

/// [`doll`] in the atlas's viewport `[x, y, width, height]`.
fn doll_in<'m>(
    model: &'m crate::mech_silhouette::Silhouette,
    sections: &[mercs_render::hud::SectionState; mercs_render::hud::SECTIONS],
    [x, y, width, height]: [u32; 4],
    tick: i32,
) -> mercs_render::device::InteriorDoll<'m> {
    let centre: [f32; 3] = std::array::from_fn(|i| (model.low[i] + model.high[i]) / 2.0);
    let half: [f32; 3] = std::array::from_fn(|i| ((model.high[i] - model.low[i]) / 2.0).max(1.0));
    let reach = half[0].hypot(half[2]);
    let seconds = tick as f32 / TICKS_PER_SECOND;
    // `MERCS_DOLL_ANGLE=<degrees>` holds it there for a review, 0 facing
    // the eye.
    let held = std::env::var("MERCS_DOLL_ANGLE")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok());
    let theta = held
        .unwrap_or(DOLL_TURN_FROM + 360.0 * seconds / DOLL_TURN_SECONDS)
        .to_radians();
    let phi = DOLL_ELEVATION.to_radians();
    let (st, ct) = theta.sin_cos();
    let (sp, cp) = phi.sin_cos();
    // About up by the turn, then about across by the look down.
    let turn: Matrix = multiply(
        [[1.0, 0.0, 0.0], [0.0, cp, -sp], [0.0, sp, cp]],
        [[ct, 0.0, st], [0.0, 1.0, 0.0], [-st, 0.0, ct]],
    );
    // What must fit: the reach across, and the height as seen from above.
    let up = half[1] * cp + reach * sp;
    let per_unit = DOLL_FILL * (width as f32 / (2.0 * reach)).min(height as f32 / (2.0 * up));
    let half_w = width as f32 / 2.0 / per_unit;
    let half_h = height as f32 / 2.0 / per_unit;
    let deep = 2.0 * reach.hypot(half[1]) * 1.05;
    let rows = [
        turn[0].map(|v| v / half_w),
        turn[1].map(|v| v / half_h),
        turn[2].map(|v| -v / deep),
    ];
    let shift: [f32; 3] =
        std::array::from_fn(|r| -(0..3).map(|k| rows[r][k] * centre[k]).sum::<f32>());
    let mut clip = [0.0f32; 16];
    let mut turned = [0.0f32; 16];
    for c in 0..3 {
        for r in 0..3 {
            clip[c * 4 + r] = rows[r][c];
            turned[c * 4 + r] = turn[r][c];
        }
    }
    clip[12] = shift[0];
    clip[13] = shift[1];
    clip[14] = shift[2] + 0.5;
    clip[15] = 1.0;
    turned[15] = 1.0;
    mercs_render::device::InteriorDoll {
        x,
        y,
        width,
        height,
        key: model.key,
        vertices: &model.doll,
        clip,
        turn: turned,
        colours: sided(crate::enhanced_hud::doll_colours(sections), model.mirrored),
        split: model.thirds.map_or([0.0; 4], |[l, r]| [l, r, 1.0, 0.0]),
        shown: 1.0,
        over: false,
    }
}

/// **A model's colours on its sides**: the shader gives the `+X` third the
/// left torso's colours; a mirrored chassis has its left torso at `-X`,
/// beside its tag.
fn sided(mut colours: [[f32; 4]; 12], mirrored: bool) -> [[f32; 4]; 12] {
    if mirrored {
        colours.swap(1, 3);
        colours.swap(8, 10);
    }
    colours
}

/// **The start-up's name for a screen** (`crate::boot::Screen`); `None` for
/// a lamp's legend, which is the lamp's and not a display.
fn boot_screen(show: Show) -> Option<crate::boot::Screen> {
    use crate::boot::Screen;
    Some(match show {
        Show::Heat => Screen::HeatGauge,
        Show::Speed => Screen::SpeedGauge,
        Show::Radar => Screen::DashCentre,
        Show::Target => Screen::DashLeft,
        Show::Damage | Show::Status => Screen::DashRight,
        Show::Lance => Screen::Stack,
        Show::Scan => Screen::Pad,
        Show::Heading | Show::Comms => Screen::SpeedGauge,
        Show::ClanMfd => Screen::DashCentre,
        Show::ClanWing(crate::clan_pages::Part::Left) => Screen::DashLeft,
        Show::ClanWing(_) => Screen::DashRight,
        Show::BrowScope => Screen::DashCentre,
        Show::BrowPane(crate::clan_pages::Part::Right) => Screen::DashRight,
        Show::BrowPane(_) => Screen::DashLeft,
        Show::OverScope => Screen::DashCentre,
        Show::OverArm(crate::clan_pages::Part::Right) => Screen::DashRight,
        Show::OverArm(_) => Screen::DashLeft,
        Show::ClanStandby => Screen::SpeedGauge,
        Show::ClanStack => Screen::Stack,
        Show::ClanPad => Screen::Pad,
        Show::DashLegend(_)
        | Show::WeaponLegend(_)
        | Show::StackLegend(_)
        | Show::MasterLegend(_)
        | Show::ClanStackLegend(_) => {
            return None;
        }
    })
}

/// **A lamp in the start-up** (E9), its place `sweep` in the lamp test and
/// the colour it tests in: lit as the test holds it, else dark until the
/// reactor runs; `None` once it runs, or outside a start-up, or for a lamp a
/// shutdown leaves lit (SHUTDOWN, HEAT), for the game's own light.
fn boot_lamp(boot: Option<&crate::boot::Boot>, sweep: usize, colour: [f32; 3]) -> Option<[f32; 4]> {
    // The Mech destroyed: every lamp red at its level, or dark.
    if let Some(red) = boot.and_then(|b| b.lamps.red) {
        let k = red[sweep];
        return Some(if k > 0.0 {
            [RED[0], RED[1], RED[2], k]
        } else {
            OFF
        });
    }
    let b = boot.filter(|b| !b.hud.running && !b.lamps.own[sweep])?;
    let k = b.lamps.test[sweep];
    Some(if k > 0.0 {
        [colour[0], colour[1], colour[2], k]
    } else {
        OFF
    })
}

/// **A screen in a mode switch** (E9, part 3, the board's `sw()`): a dash
/// display's page wiping, the old one erased from the top over the first
/// half and the new drawn in from the top over the second, a line at each
/// edge; any other display going from the old mode's dimming to the new's,
/// every ink's alpha of the way between the two (the dimming is alpha
/// alone, `enhanced_hud::lit`).
fn draw_switching(
    show: Show,
    c: &mut Canvas<'_>,
    r: &Readings,
    before: &Readings,
    switch: crate::boot::Switch,
    mechs: &crate::enhanced_hud::Mechs<'_>,
) {
    let (w, h) = (c.size.0 as f32, c.size.1 as f32);
    let less = r.boot.is_some_and(|b| b.less_flashing);
    c.fill_rect([0.0, 0.0, w, h], 0.0, [0, 0, 0, 255]);
    if display_of(show).is_some() && before.pages != r.pages {
        let edge = |c: &mut Canvas<'_>, y: f32, share: f32| {
            if !less && share > 0.0 && share < 1.0 {
                c.line([0.0, y], [w, y], 2.0, crate::enhanced_hud::FLASH);
            }
        };
        if switch.leaving_half() {
            let mark = c.mark();
            draw(show, c, before, mechs);
            let y = h * switch.wipe_out;
            c.clip_since(mark, [0.0, y, w, h]);
            edge(c, y, switch.wipe_out);
        } else {
            let mark = c.mark();
            draw(show, c, r, mechs);
            let y = h * switch.wipe_in;
            c.clip_since(mark, [0.0, 0.0, w, y]);
            edge(c, y, switch.wipe_in);
        }
        return;
    }
    if before.dim == r.dim {
        draw(show, c, r, mechs);
        return;
    }
    let old = c.mark();
    draw(show, c, before, mechs);
    let new = c.mark();
    draw(show, c, r, mechs);
    c.blend_alpha(old, new, switch.dim);
}

/// **A screen as the start-up has it** (E9): dark before it opens; its
/// self-test page on a cold start; its page wiping in from the top, a line
/// at the wipe; the whole opening like a tube; and a turning model's scan
/// line. As [`draw`] outside a start-up.
fn draw_booting(
    show: Show,
    c: &mut Canvas<'_>,
    r: &Readings,
    mechs: &crate::enhanced_hud::Mechs<'_>,
    state: Option<crate::boot::Display>,
) {
    let Some(state) = state else {
        draw(show, c, r, mechs);
        return;
    };
    let (w, h) = (c.size.0 as f32, c.size.1 as f32);
    let less = r.boot.is_some_and(|b| b.less_flashing);
    c.fill_rect([0.0, 0.0, w, h], 0.0, [0, 0, 0, 255]);
    // Dark, or flickered off as the Mech dies.
    if state.dark || state.flicker {
        return;
    }
    let mark = c.mark();
    if let (Some(progress), Some(screen)) = (state.self_test, boot_screen(show)) {
        crate::enhanced_hud::self_test_page(c, screen.name(), progress, r.dim);
    } else {
        draw(show, c, r, mechs);
        if state.reveal < 1.0 {
            let edge = h * state.reveal;
            c.clip_since(mark, [0.0, 0.0, w, edge]);
            if !less && state.reveal > 0.0 {
                c.line([0.0, edge], [w, edge], 1.5, crate::enhanced_hud::LABEL);
            }
        }
        // The model scanning in from its foot, a bright line at its edge.
        for (_, _, rect, _) in dolls_of(show, r, mechs) {
            if state.scan > 0.0 && state.scan < 1.0 && !less {
                let top = rect[1] + rect[3] * (1.0 - state.scan) - 2.0;
                c.line(
                    [rect[0] + 4.0, top],
                    [rect[0] + rect[2] - 4.0, top],
                    2.0,
                    [230, 255, 233, 255],
                );
            }
        }
    }
    crate::enhanced_hud::tube(
        c,
        mark,
        state.open,
        Some([0.0, 0.0, w, h]),
        crate::enhanced_hud::GREEN,
        less,
        1.0,
    );
    // The Mech destroyed: its inks red, the tube's lines among them.
    crate::enhanced_hud::redden(c, mark, state.red);
}

/// **What [`draw`] draws `show` from**, written into `key` (task B4,
/// [`SCREEN_CACHE`]): arm for arm as `draw` takes them, each the readings
/// its page reads, so the cache serves a page again only while a redraw
/// would draw the same. `false` for a page drawn every frame (the radar's,
/// whose ground, pulse and contacts move with every frame of a flight: 3.7%
/// of the standard run's frames were unchanged).
///
/// **A reading added to a page goes into its key**, or the page shows it
/// late; `tests::every_reading_a_page_draws_is_in_its_key` changes each
/// reading in turn and fails on the page that missed it.
fn page_key(
    show: Show,
    r: &Readings,
    mechs: &crate::enhanced_hud::Mechs<'_>,
    key: &mut PageKey,
) -> bool {
    use crate::clan_pages as clan;
    use crate::enhanced_hud as hud_pages;
    let hud = &r.hud;
    match show {
        // **The Clan pages are keyed by their views** (`clan_pages`), from
        // which alone they are drawn.
        Show::ClanMfd => {
            key.tag(30).debug(&clan::mfd_view(r, mechs, clan::LOOK));
        }
        Show::ClanWing(part) => {
            key.tag(31)
                .debug(&clan::wing_view(part, r, mechs, clan::LOOK));
        }
        Show::BrowScope => {
            key.tag(36).debug(&clan::brow_scope_view(r, clan::LOOK));
        }
        Show::BrowPane(part) => {
            key.tag(37)
                .debug(&clan::brow_pane_view(part, r, mechs, clan::LOOK));
        }
        Show::OverArm(part) => {
            key.tag(38).debug(&clan::overhead::arm_view(part, r, mechs));
        }
        Show::OverScope => {
            key.tag(39).debug(&clan::overhead::scope_view(r, mechs));
        }
        Show::ClanStandby => {
            key.tag(32).debug(&clan::standby_view(r));
        }
        Show::ClanStack => {
            key.tag(33).debug(&clan::stack_view(r, mechs));
        }
        Show::ClanPad => {
            key.tag(34).debug(&clan::pad_view(r));
        }
        Show::ClanStackLegend(i) => {
            key.tag(35).bool(clan_held(r, i)).bool(r.dim);
        }
        Show::Heat if r.pages.is_some() => {
            hud_pages::heat_gauge_key(key.tag(1), hud, r.tick, r.dim);
        }
        Show::Speed if r.pages.is_some() => hud_pages::speed_gauge_key(key.tag(2), hud, r.dim),
        Show::Lance if r.pages.is_some() => hud_pages::stack_key(key.tag(3), hud, mechs, r.dim),
        Show::Scan if r.pages.is_some() => {
            hud_pages::scratchpad_key(key.tag(4), hud, mechs.target.as_ref(), r.dim);
        }
        Show::Heat => {
            key.tag(5)
                .i32(hud.heat.round() as i32)
                .colour(heat_ink(hud.heat));
        }
        Show::Speed => {
            key.tag(6).i32(hud.speed_kph.abs()).bool(hud.reverse);
        }
        Show::Target if r.pages.is_some() => return dash_page_key(key.tag(7), r, mechs, 0),
        Show::Radar if r.pages.is_some() => return dash_page_key(key.tag(8), r, mechs, 1),
        Show::Damage if r.pages.is_some() => return dash_page_key(key.tag(9), r, mechs, 2),
        Show::Status if split(r) => {
            let modelled = status_dolls(r, mechs).map(|d| d.is_some());
            hud_pages::status_page_key(
                key.tag(13).bool(r.dim).debug(&modelled),
                hud,
                mechs.target.as_ref(),
                mechs.own.as_ref(),
            );
        }
        Show::Status if r.pages.is_some() => return dash_page_key(key.tag(14), r, mechs, 2),
        Show::Radar | Show::Target | Show::Damage | Show::Status | Show::Lance | Show::Scan => {
            key.tag(10);
            if let Some((title, lines)) = stand_in_lines(show, r, mechs) {
                key.str(title).debug(&lines);
            }
        }
        Show::DashLegend(_) | Show::StackLegend(_) | Show::MasterLegend(_) => {
            key.tag(11);
        }
        Show::Heading => {
            key.tag(15).i32(bearing(hud));
        }
        Show::Comms => {
            key.tag(16)
                .i32(i32::from(r.radio.channel))
                .bool(r.radio.receiving)
                .bool(r.radio.transmitting);
        }
        Show::WeaponLegend(i) => {
            key.tag(12).debug(
                &first_weapons(hud)
                    .get(i)
                    .map(|&slot| weapon_label(&hud.weapons[slot].name)),
            );
        }
    }
    true
}

/// **What a dash display's page is drawn from** ([`dash_page`]): the page,
/// where it stands among its mode's, the dimming, whether the device draws
/// its model, and the page's own readings. The radar's console is drawn
/// every frame.
fn dash_page_key(
    key: &mut PageKey,
    r: &Readings,
    mechs: &crate::enhanced_hud::Mechs<'_>,
    display: usize,
) -> bool {
    use crate::cockpit_modes::Page;
    use crate::enhanced_hud as hud_pages;
    let Some((page, at, of)) = r.pages.map(|p| p[display]) else {
        key.tag(0);
        return true;
    };
    let hud = &r.hud;
    let modelled = doll_on(r, mechs, display).is_some();
    key.debug(&page)
        .usize(at)
        .usize(of)
        .bool(r.dim)
        .bool(modelled);
    match page {
        Page::Console => return false,
        Page::Target => hud_pages::target_page_key(key, hud, mechs.target.as_ref()),
        Page::Damage => hud_pages::damage_page_key(key, hud, mechs.own.as_ref()),
        Page::Log => hud_pages::log_page_key(key, hud, &r.log, r.tick),
        Page::Mission => hud_pages::mission_page_key(key, hud),
        Page::HeatWeapons => hud_pages::heat_page_key(key, hud, &mechs.own_weapons, r.tick),
        Page::Ordnance => {
            key.bool(r.ordnance_feed);
        }
    }
    true
}

/// The stand-in heat readout's ink, by the HUD's thresholds.
fn heat_ink(heat: f32) -> Colour {
    if heat >= HEAT_THRESHOLDS[2] {
        INK_RED
    } else if heat >= HEAT_THRESHOLDS[1] {
        INK_AMBER
    } else {
        INK
    }
}

/// **A display's labelled stand-in** without the Enhanced HUD: its title
/// and its lines, which [`draw`] draws and [`page_key`] keys.
fn stand_in_lines(
    show: Show,
    r: &Readings,
    mechs: &crate::enhanced_hud::Mechs<'_>,
) -> Option<(&'static str, Vec<String>)> {
    let hud = &r.hud;
    match show {
        Show::Radar => {
            let contacts = hud.contacts.iter().flatten().count();
            Some((
                "RADAR",
                vec![
                    format!("CONTACTS {contacts}"),
                    // Its range across the pane, so its reach is half.
                    format!("RANGE {}M", (hud.radar_range / 200.0).round() as i32),
                ],
            ))
        }
        Show::Target => {
            let lines = match &hud.target {
                Some(t) => vec![
                    name(&t.name),
                    format!("{}M", (t.distance_units / 100.0) as i32),
                ],
                None => vec!["NO TARGET".to_owned()],
            };
            Some(("TARGET", lines))
        }
        Show::Damage | Show::Status => {
            // The HUD's section order (`hud::SECTIONS`): head, left, centre
            // and right torso, arms, legs.
            // Each name the side its part stands on
            // (`mech_silhouette::named_by_side`).
            const SECTIONS: [&str; 8] = ["HD", "LT", "CT", "RT", "LA", "RA", "LL", "RL"];
            let mirrored = mechs
                .own
                .as_ref()
                .and_then(|c| c.silhouette)
                .is_some_and(|s| s.mirrored);
            let shown = |k: usize| {
                let s = &hud.sections[crate::mech_silhouette::named_by_side(k, mirrored)];
                format!("{} {:>3}", SECTIONS[k], percent(s.armour))
            };
            let lines: Vec<String> = (0..SECTIONS.len())
                .step_by(2)
                .map(|k| format!("{}  {}", shown(k), shown(k + 1)))
                .collect();
            Some(("DAMAGE", lines))
        }
        Show::Lance => {
            let lines: Vec<String> = if r.lance.rows.is_empty() {
                vec!["NO LANCEMATES".to_owned()]
            } else {
                r.lance
                    .rows
                    .iter()
                    .map(|(point, order, status)| format!("{point} {order} {status}"))
                    .collect()
            };
            Some(("LANCE", lines))
        }
        Show::Scan => {
            let line = match &hud.target {
                None => "NO TARGET",
                Some(t) if t.identified => "SCANNED",
                Some(_) => "NOT SCANNED",
            };
            Some(("SCAN", vec![line.to_owned()]))
        }
        _ => None,
    }
}

/// **A Clan stack legend held**: a lancemate holds its order (the stack's
/// lamps' rule, steady).
fn clan_held(r: &Readings, i: usize) -> bool {
    r.lance.points > 0 && r.lance.holding.get(i).is_some_and(|&n| n > 0)
}

fn draw(show: Show, c: &mut Canvas<'_>, r: &Readings, mechs: &crate::enhanced_hud::Mechs<'_>) {
    use crate::enhanced_hud as hud_pages;
    let hud = &r.hud;
    match show {
        // **The small displays under the Enhanced HUD** (E6): the first
        // board's gauges, stack and scratchpad, dimmed in the Quiet cockpit.
        Show::Heat if r.pages.is_some() => hud_pages::heat_gauge_page(c, hud, r.tick, r.dim),
        Show::Speed if r.pages.is_some() => hud_pages::speed_gauge_page(c, hud, r.dim),
        Show::Lance if r.pages.is_some() => hud_pages::stack_page(c, hud, mechs, r.dim),
        Show::Scan if r.pages.is_some() => {
            hud_pages::scratchpad_page(c, hud, mechs.target.as_ref(), r.dim);
        }
        Show::Heat => readout(c, hud.heat.round() as i32, "HEAT", heat_ink(hud.heat)),
        Show::Speed => readout(
            c,
            hud.speed_kph.abs(),
            "KPH",
            if hud.reverse { INK_AMBER } else { INK },
        ),
        // **The dash's three displays under the Enhanced HUD** (E6): each
        // its page among its mode's, stepped by `F9`, `F10` and `F11`.
        Show::Target if r.pages.is_some() => dash_page(c, r, mechs, 0),
        Show::Radar if r.pages.is_some() => dash_page(c, r, mechs, 1),
        Show::Damage if r.pages.is_some() => dash_page(c, r, mechs, 2),
        Show::Status if split(r) => crate::enhanced_hud::status_page(
            c,
            &r.hud,
            mechs.target.as_ref(),
            mechs.own.as_ref(),
            status_dolls(r, mechs).map(|d| d.is_some()),
        ),
        Show::Status if r.pages.is_some() => dash_page(c, r, mechs, 2),
        Show::Radar | Show::Target | Show::Damage | Show::Status | Show::Lance | Show::Scan => {
            if let Some((title, lines)) = stand_in_lines(show, r, mechs) {
                stand_in(c, title, &lines);
            }
        }
        Show::DashLegend(i) => legend(c, DASH_WORDS[i]),
        Show::StackLegend(i) => legend(c, STACK_WORDS[i]),
        Show::MasterLegend(i) => legend(c, MASTER_WORDS[i]),
        Show::Heading => heading(c, bearing(hud)),
        Show::Comms => comms(c, r.radio),
        Show::ClanMfd => {
            crate::clan_pages::mfd(
                c,
                &crate::clan_pages::mfd_view(r, mechs, crate::clan_pages::LOOK),
            );
        }
        Show::ClanWing(part) => crate::clan_pages::wing(
            c,
            &crate::clan_pages::wing_view(part, r, mechs, crate::clan_pages::LOOK),
        ),
        Show::BrowScope => crate::clan_pages::brow_scope(
            c,
            &crate::clan_pages::brow_scope_view(r, crate::clan_pages::LOOK),
        ),
        Show::BrowPane(part) => crate::clan_pages::brow_pane(
            c,
            &crate::clan_pages::brow_pane_view(part, r, mechs, crate::clan_pages::LOOK),
        ),
        Show::OverArm(part) => crate::clan_pages::overhead::arm(
            c,
            &crate::clan_pages::overhead::arm_view(part, r, mechs),
        ),
        Show::OverScope => crate::clan_pages::overhead::scope(
            c,
            &crate::clan_pages::overhead::scope_view(r, mechs),
            crate::clan_pages::overhead::own_outline(mechs),
        ),
        Show::ClanStandby => crate::clan_pages::standby(c, &crate::clan_pages::standby_view(r)),
        Show::ClanStack => crate::clan_pages::stack(c, &crate::clan_pages::stack_view(r, mechs)),
        Show::ClanPad => crate::clan_pages::pad(c, &crate::clan_pages::pad_view(r)),
        Show::ClanStackLegend(i) => crate::clan_pages::stack_legend(c, i, clan_held(r, i), r.dim),
        Show::WeaponLegend(i) => match first_weapons(hud).get(i) {
            Some(&slot) => legend(c, &[&weapon_label(&hud.weapons[slot].name)]),
            None => legend(c, &[]),
        },
    }
}

/// The tests' readings about `hud`, for the pages' tests elsewhere
/// (`crate::clan_pages`).
#[cfg(test)]
pub(crate) fn test_readings(hud: HudState) -> Readings {
    tests::readings(hud)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The displays' refresh** (ADR 0188): with no interval every frame
    /// is due; with one, the first frame in each slot of that many ticks
    /// is, a paused clock is not due again, and a clock gone back (a
    /// restart) is due at once. At 60 Hz (3 ticks) a flight of one or two
    /// ticks a frame draws the displays 60 times a second, and one of
    /// three or more on every frame.
    #[test]
    fn the_displays_are_due_once_a_slot_of_the_simulations_clock() {
        let mut every = Refresh::default();
        assert!((0..10).all(|tick| every.due(tick, 0)));

        // Slots of three ticks: 99 to 101, 102 to 104, and so on.
        let mut refresh = Refresh::default();
        let due: Vec<i32> = (100..112).filter(|&tick| refresh.due(tick, 3)).collect();
        assert_eq!(due, [100, 102, 105, 108, 111]);
        // A frame the same tick as the last drawn (a pause) is not due.
        assert!(!refresh.due(111, 3));
        // The clock gone back.
        assert!(refresh.due(5, 3));
        assert!(refresh.due(7, 3), "the next slot, 6 to 8");
        assert!(!refresh.due(8, 3));

        // 144 frames a second: 181 ticks over 144 frames, 60 slots.
        let mut fast = Refresh::default();
        let drawn = (0..144)
            .filter(|frame| fast.due(frame * 181 / 144, 3))
            .count();
        assert!((59..=61).contains(&drawn), "{drawn} of 144 frames");
        // 50 frames a second, three or four ticks a frame: every frame.
        let mut slow = Refresh::default();
        assert!((0..50).all(|frame| slow.due(frame * 181 / 50, 3)));
        // 30 Hz (6 ticks) at 50 frames a second: about every other frame.
        let mut half = Refresh::default();
        let drawn = (0..50)
            .filter(|frame| half.due(frame * 181 / 50, 6))
            .count();
        assert!((24..=31).contains(&drawn), "{drawn} of 50 frames");
    }

    /// **A display loses its signal fast and regains it slower**, so a
    /// glitch snaps in and settles out; under less flashing both are slow,
    /// and nothing passes its target.
    #[test]
    fn a_display_loses_its_signal_fast_and_regains_it_slower() {
        let frame = 1.0 / 60.0;
        let mut lost = 0.0;
        let mut frames = 0;
        while lost < 1.0 {
            lost = eased_loss(lost, 1.0, frame, false);
            frames += 1;
        }
        assert_eq!(frames, 4, "gone in about four frames");
        let mut frames = 0;
        while lost > 0.0 {
            lost = eased_loss(lost, 0.0, frame, false);
            frames += 1;
        }
        assert!(
            (15..=16).contains(&frames),
            "back in about a quarter of a second: {frames}"
        );
        assert!(
            eased_loss(0.0, 1.0, frame, true) < 0.03,
            "and gently under less flashing"
        );
        assert_eq!(eased_loss(0.0, 0.6, 10.0, false), 0.6, "to its target");
        assert_eq!(eased_loss(1.0, 0.6, 10.0, false), 0.6);
    }

    /// **The displays wear with the structure lost** (the owner's choices of
    /// 2026-10-02): nothing below a quarter gone, worst at three quarters;
    /// a worn display faults now and then, more often the more is gone,
    /// mostly tears; under less flashing only tears, and half as many.
    #[test]
    fn the_displays_fault_more_often_the_more_structure_is_gone() {
        assert_eq!(worn(0.0), 0.0);
        assert_eq!(worn(0.25), 0.0, "nothing below a quarter");
        assert_eq!(worn(0.5), 0.5);
        assert_eq!(worn(0.9), 1.0);

        let frame = 1.0 / 60.0;
        let minute = |wear: f32, less: bool| {
            let mut w = Wear::new(77);
            let (mut tears, mut flickers, mut was) = (0, 0, (false, false));
            for _ in 0..3600 {
                let worn = w.step(wear, frame, less);
                let now = (worn.tear != 0.0, worn.shown < 1.0);
                tears += usize::from(now.0 && !was.0);
                flickers += usize::from(now.1 && !was.1);
                was = now;
            }
            (tears, flickers)
        };
        assert_eq!(minute(0.0, false), (0, 0), "an unworn display never faults");
        let (light_tears, light_flickers) = minute(0.1, false);
        let (heavy_tears, heavy_flickers) = minute(1.0, false);
        assert!(
            (3..=25).contains(&(light_tears + light_flickers)),
            "a little worn: {light_tears} tears and {light_flickers} flickers a minute"
        );
        assert!(
            (70..=200).contains(&(heavy_tears + heavy_flickers)),
            "a wreck: {heavy_tears} tears and {heavy_flickers} flickers a minute"
        );
        assert!(heavy_tears > heavy_flickers, "mostly tears");
        let (calm_tears, calm_flickers) = minute(1.0, true);
        assert_eq!(calm_flickers, 0, "no flicker under less flashing");
        assert!(calm_tears < heavy_tears, "and fewer tears");
    }

    /// **The red warning light** (the owner's of 2026-10-02): the heat
    /// before the damage, the shutdown before the countdown; a glow rising
    /// through the warning band; the strobe and the damage's pulse with
    /// their annunciators; and under less flashing nothing that flashes.
    #[test]
    fn the_warning_light_follows_the_heat_then_the_damage() {
        let hud = |heat: f32, warning: HeatWarning, lifecycle: Lifecycle| HudState {
            heat,
            heat_warning: warning,
            lifecycle,
            ..HudState::default()
        };
        let running = Lifecycle::Running;
        assert_eq!(
            warning_of(&hud(20.0, HeatWarning::None, running), 0.0),
            Warning::Off
        );
        assert_eq!(
            warning_of(&hud(20.0, HeatWarning::None, running), 1.0),
            Warning::Damaged
        );
        assert_eq!(
            warning_of(&hud(72.5, HeatWarning::None, running), 1.0),
            Warning::Heat(0.5),
            "the heat before the damage"
        );
        assert_eq!(
            warning_of(&hud(85.0, HeatWarning::Imminent, running), 1.0),
            Warning::Strobe
        );
        assert_eq!(
            warning_of(&hud(85.0, HeatWarning::Overridden, running), 0.0),
            Warning::Overridden
        );
        assert_eq!(
            warning_of(&hud(85.0, HeatWarning::Imminent, Lifecycle::Shutdown), 0.0),
            Warning::ShutDown
        );
        assert_eq!(
            warning_of(&hud(85.0, HeatWarning::None, Lifecycle::Dead), 1.0),
            Warning::Off
        );

        let (low, _) = warning_level(Warning::Heat(0.0), 0.0, false);
        let (high, _) = warning_level(Warning::Heat(1.0), 0.0, false);
        assert!(low > 0.0 && high > low, "rising through the band");
        // The strobe: lit and dark within a second, its annunciator with it.
        let strobe: Vec<(f32, f32)> = (0..60)
            .map(|i| warning_level(Warning::Strobe, i as f32 / 60.0, false))
            .collect();
        assert!(strobe.iter().any(|&(l, p)| l == 1.0 && p == 1.0));
        assert!(strobe.iter().any(|&(l, p)| l < 0.2 && p < 0.2));
        // The damage's pulse: dark and at its peak within its period.
        let damaged: Vec<f32> = (0..120)
            .map(|i| warning_level(Warning::Damaged, i as f32 / 60.0, false).0)
            .collect();
        assert!(damaged.iter().any(|&l| l < 0.01) && damaged.iter().any(|&l| l > 0.55));
        // Less flashing: steady.
        for warning in [Warning::Strobe, Warning::Overridden, Warning::Damaged] {
            let calm: Vec<f32> = (0..120)
                .map(|i| warning_level(warning, i as f32 / 60.0, true).0)
                .collect();
            assert!(calm.iter().all(|&l| l == calm[0] && l > 0.0), "{warning:?}");
        }
    }

    /// **A PPC's hit takes the displays' signal**: none for a laser's, at
    /// least 0.6 for a light charge, the whole of it for a full PPC's 10.
    #[test]
    fn a_ppc_hit_takes_the_displays_signal_by_its_charge() {
        use mercs_sim::mission_runtime::PlayerHit;
        let hit = |damage: f32, heat: f32| PlayerHit {
            damage,
            heat,
            section: 3,
        };
        assert_eq!(ppc_loss(&[hit(10.0, 0.0)]), 0.0, "a laser");
        assert_eq!(ppc_loss(&[hit(10.0, 3.5)]), 1.0, "a full PPC");
        let light = ppc_loss(&[hit(2.0, 3.5)]);
        assert!(light > 0.6 && light < 0.7, "{light}");
        assert_eq!(ppc_loss(&[hit(6.0, 3.5), hit(6.0, 3.5)]), 1.0, "summed");
    }

    /// **A blow throws sparks by its size and the wear** (the owner's of
    /// 2026-10-02): a fresh Mech from ten points in a frame, a wreck from
    /// four, a full blow on a wreck the most; and **the smoke** none until
    /// the Mech is well worn, the most at a wreck.
    #[test]
    fn a_blow_sparks_by_its_size_and_the_wear_and_a_wreck_smokes() {
        let blow = |damage: f32| {
            hit_strength(&[mercs_sim::mission_runtime::PlayerHit {
                damage,
                heat: 0.0,
                section: 3,
            }])
        };
        assert_eq!(sparked(blow(9.0), 0.0), 0.0, "a fresh Mech, nine points");
        assert!(sparked(blow(10.0), 0.0) > 0.0, "a fresh Mech, ten");
        assert_eq!(sparked(blow(3.0), 1.0), 0.0, "a wreck, three");
        assert!(sparked(blow(4.0), 1.0) > 0.0, "a wreck, four");
        assert_eq!(sparked(blow(20.0), 1.0), 1.0);
        assert!(sparked(blow(10.0), 0.0) < sparked(blow(10.0), 1.0));
        assert_eq!(smoke_of(0.5), 0.0);
        assert!(smoke_of(0.8) > 0.0 && smoke_of(0.8) < 1.0);
        assert_eq!(smoke_of(1.0), 1.0);
    }

    /// **Every hit shakes the displays, scaled, a PPC's twice** (the
    /// owner's of 2026-10-02): a medium laser a quarter, a PPC or an AC/20
    /// the whole, a splash's eight shares as one blow; blows in a frame add,
    /// and the shaking settles to a twentieth in a second and a half.
    #[test]
    fn every_hit_shakes_the_displays_scaled_and_a_ppcs_twice() {
        use mercs_sim::mission_runtime::PlayerHit;
        let blow = |damage: f32, heat: f32| PlayerHit {
            damage,
            heat,
            section: 3,
        };
        assert_eq!(hit_strength(&[]), 0.0);
        assert_eq!(hit_strength(&[blow(5.0, 0.0)]), 0.25, "a medium laser");
        assert_eq!(hit_strength(&[blow(10.0, 3.5)]), 1.0, "a PPC");
        assert_eq!(hit_strength(&[blow(10.0, 0.0)]), 0.5, "an AC/10");
        assert_eq!(hit_strength(&[blow(0.0, 3.0)]), 0.0, "a flamer only heats");
        assert_eq!(hit_strength(&[blow(40.0, 0.0)]), 1.0, "held to one");
        let splash: Vec<_> = (0..8).map(|_| blow(1.25, 0.0)).collect();
        assert_eq!(hit_strength(&splash), 0.5, "a splash's shares are one blow");

        let mut level = shaken(0.0, 1.0, 1.0 / 60.0);
        assert_eq!(level, 1.0);
        for _ in 0..90 {
            level = shaken(level, 0.0, 1.0 / 60.0);
        }
        assert!(level < 0.06, "settled in a second and a half: {level}");
        assert_eq!(shaken(0.6, 0.6, 0.0), 1.0, "blows add, to one");
    }

    /// **A fluttering display is calm most of the time** (the owner's
    /// report, 2026-10-02: the original's blink, fed a frame at a time,
    /// held a display lost): over a minute at sixty frames a second it
    /// glitches now and then, each glitch short, the calm between them a
    /// second or more; a lost element's display is lost throughout, and a
    /// clear one's never.
    #[test]
    fn a_fluttering_display_glitches_now_and_then() {
        let frame = 1.0 / 60.0;
        let mut glitches = Glitches::new(1234);
        let mut lost = 0.0;
        let (mut disturbed, mut onsets, mut longest_calm, mut calm) = (0, 0, 0, 0);
        let mut was = false;
        for _ in 0..3600 {
            let target = glitches.step(Signal::Flutter, frame);
            lost = eased_loss(lost, target, frame, false);
            let now = lost > 0.05;
            disturbed += usize::from(now);
            onsets += usize::from(now && !was);
            calm = if now { 0 } else { calm + 1 };
            longest_calm = longest_calm.max(calm);
            was = now;
        }
        let share = disturbed as f32 / 3600.0;
        assert!(
            (0.08..0.4).contains(&share),
            "disturbed {:.0}% of the minute",
            share * 100.0
        );
        assert!((10..=60).contains(&onsets), "{onsets} glitches in a minute");
        assert!(longest_calm >= 60, "calm for a second or more at a time");

        // The control, the build the owner flew: the original's blink a
        // frame at a time (set on a draw under 3 in 10, cleared on one under
        // 7, the target pane's two flags or'd) eased the same way is
        // disturbed nearly all the minute.
        let mut draws = Glitches::new(99);
        let mut flags = [false; 2];
        let (mut lost, mut disturbed) = (0.0, 0);
        for _ in 0..3600 {
            let blank = flags.iter_mut().fold(false, |any, flag| {
                let draw = draws.between([0.0, 10.0]);
                let shown = *flag;
                if *flag {
                    *flag = draw >= 7.0;
                } else {
                    *flag = draw < 3.0;
                }
                any || shown
            });
            lost = eased_loss(lost, if blank { 1.0 } else { 0.0 }, frame, false);
            disturbed += usize::from(lost > 0.05);
        }
        assert!(
            disturbed > 3400,
            "the per-frame blink holds a display lost: {disturbed} of 3600"
        );

        assert_eq!(glitches.step(Signal::Lost, frame), 1.0);
        assert_eq!(glitches.step(Signal::Clear, frame), 0.0);
        assert_eq!(Signal::of_state(1), Signal::Flutter);
        assert_eq!(Signal::of_state(2), Signal::Clear, "state 2 draws");
        assert_eq!(Signal::of_state(3), Signal::Lost);
    }

    /// **The weapons read as the reference HUD writes them**, Clan records
    /// the same, and a name the table does not know as the catalog has it.
    #[test]
    fn the_weapons_read_as_battletech_names() {
        let label = |n: &str| weapon_label(n.as_bytes());
        assert_eq!(label("MLAS"), "M LASER");
        assert_eq!(label("cerMLAS"), "ER M LASER");
        assert_eq!(label("cMGun"), "MG");
        assert_eq!(label("erLLAS"), "ER L LASER");
        assert_eq!(label("LRM15"), "LRM 15");
        assert_eq!(label("SSRM6"), "STREAK 6");
        assert_eq!(label("uAC5"), "UAC/5");
        assert_eq!(label("LBAC10"), "LB-X 10");
        assert_eq!(label("AC20"), "AC/20");
        assert_eq!(label("MGun"), "MG");
        assert_eq!(label("cNUKE"), "cNUKE");
    }

    /// **The dash's 3D model keeps inside its rectangle all the way round**:
    /// its middle at the rectangle's middle and half depth, and every corner
    /// of its bounds inside the rectangle and the depth range at each turn;
    /// its rectangle within the page's reserved one, in the screen.
    #[test]
    fn the_doll_turns_inside_its_rectangle() {
        // A box the size of a heavy Mech, its centre torso.
        let (lo, hi) = ([-310.0f32, 0.0, -220.0], [330.0f32, 1180.0, 260.0]);
        let corner = |k: usize| {
            [
                if k & 1 == 0 { lo[0] } else { hi[0] },
                if k & 2 == 0 { lo[1] } else { hi[1] },
                if k & 4 == 0 { lo[2] } else { hi[2] },
            ]
        };
        let faces = [
            [0, 1, 2],
            [3, 5, 6],
            [4, 7, 1],
            [2, 6, 4],
            [7, 3, 0],
            [5, 0, 6],
        ];
        let triangles: Vec<_> = faces.iter().map(|f| (f.map(corner), 2u8)).collect();
        let model = crate::mech_silhouette::build(&triangles, 1).expect("a model");
        assert_eq!(model.doll.len(), 3 * faces.len());
        let sections = [mercs_render::hud::SectionState::default(); mercs_render::hud::SECTIONS];
        let screen = [512, 0, 512, 384];
        let rect = crate::enhanced_hud::DAMAGE_MODEL;
        let apply = |m: &[f32; 16], p: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|r| (0..3).map(|c| m[c * 4 + r] * p[c]).sum::<f32>() + m[12 + r])
        };
        for step in 0..36 {
            let tick = (step as f32 * 12.0 / 36.0 * TICKS_PER_SECOND) as i32;
            let d = doll(&model, &sections, rect, screen, tick);
            assert!(d.x >= screen[0] + rect[0] as u32 && d.y >= rect[1] as u32);
            assert!(d.x + d.width <= screen[0] + (rect[0] + rect[2]) as u32);
            assert!(d.y + d.height <= (rect[1] + rect[3]) as u32);
            let middle: [f32; 3] = std::array::from_fn(|i| (model.low[i] + model.high[i]) / 2.0);
            let m = apply(&d.clip, middle);
            assert!(m[0].abs() < 1e-4 && m[1].abs() < 1e-4 && (m[2] - 0.5).abs() < 1e-4);
            for k in 0..8 {
                let corner = [
                    if k & 1 == 0 {
                        model.low[0]
                    } else {
                        model.high[0]
                    },
                    if k & 2 == 0 {
                        model.low[1]
                    } else {
                        model.high[1]
                    },
                    if k & 4 == 0 {
                        model.low[2]
                    } else {
                        model.high[2]
                    },
                ];
                let p = apply(&d.clip, corner);
                assert!(p[0].abs() <= 1.0 && p[1].abs() <= 1.0, "{step} {k} {p:?}");
                assert!(p[2] > 0.0 && p[2] < 1.0, "{step} {k} {p:?}");
            }
        }
    }

    /// **A Clan band's model across a seam is cut at its screen's edge**
    /// (`cut_doll`, a card on its way to its wing): its viewport kept to
    /// its screen in the atlas, each point of the model on the same pixel
    /// as the whole viewport puts it, so the two screens' shares meet; a
    /// model wholly off its screen is not drawn; one inside it is
    /// [`doll`]'s.
    #[test]
    fn a_model_across_a_seam_is_cut_at_its_screen() {
        let (lo, hi) = ([-310.0f32, 0.0, -220.0], [330.0f32, 1180.0, 260.0]);
        let corner = |k: usize| {
            [
                if k & 1 == 0 { lo[0] } else { hi[0] },
                if k & 2 == 0 { lo[1] } else { hi[1] },
                if k & 4 == 0 { lo[2] } else { hi[2] },
            ]
        };
        let triangles: Vec<_> = [[0, 1, 2], [3, 5, 6], [4, 7, 1]]
            .iter()
            .map(|f| (f.map(corner), 2u8))
            .collect();
        let model = crate::mech_silhouette::build(&triangles, 1).expect("a model");
        let sections = [mercs_render::hud::SectionState::default(); mercs_render::hud::SECTIONS];
        // The left wing in the Timber Wolf's atlas (its shoulder's rows
        // over its page's).
        let screen = [0, 1566, 512, 482];
        let tick = 1_234;
        let pixel = |d: &mercs_render::device::InteriorDoll<'_>, p: [f32; 3]| {
            let at: [f32; 2] = std::array::from_fn(|r| {
                (0..3).map(|c| d.clip[c * 4 + r] * p[c]).sum::<f32>() + d.clip[12 + r]
            });
            [
                d.x as f32 + (at[0] + 1.0) / 2.0 * d.width as f32,
                d.y as f32 + (1.0 - at[1]) / 2.0 * d.height as f32,
            ]
        };
        // Past the screen's right and foot.
        let at = [400.0, 400.0, 220.0, 167.0];
        let cut = cut_doll(&model, &sections, at, screen, tick).expect("on the screen");
        assert!(cut.x >= screen[0] && cut.x + cut.width == screen[0] + screen[2]);
        assert!(cut.y + cut.height == screen[1] + screen[3], "{cut:?}");
        let inset = DOLL_INSET * 482.0 / crate::enhanced_hud::PAGE_HEIGHT;
        let whole = doll_in(
            &model,
            &sections,
            [
                screen[0] + (at[0] + inset).round() as u32,
                screen[1] + (at[1] + inset).round() as u32,
                (at[2] - 2.0 * inset).round() as u32,
                (at[3] - 2.0 * inset).round() as u32,
            ],
            tick,
        );
        for k in 0..8 {
            let (a, b) = (pixel(&cut, corner(k)), pixel(&whole, corner(k)));
            assert!(
                (a[0] - b[0]).abs() < 1e-2 && (a[1] - b[1]).abs() < 1e-2,
                "{k}: {a:?} {b:?}"
            );
        }
        assert!(cut_doll(&model, &sections, [530.0, 10.0, 200.0, 150.0], screen, tick).is_none());
        let inside = [20.0, 40.0, 220.0, 167.0];
        let page = inside.map(|v| v * crate::enhanced_hud::PAGE_HEIGHT / 482.0);
        assert_eq!(
            cut_doll(&model, &sections, inside, screen, tick),
            Some(doll(&model, &sections, page, screen, tick))
        );
    }

    /// **The throttle's lever sits on the kit's scale**: full reverse at the
    /// scale's back, zero on the red gate, full ahead at its front.
    #[test]
    fn the_lever_follows_the_scale() {
        assert_eq!(throttle_angle(-1.0), THROTTLE_REVERSE);
        assert_eq!(throttle_angle(0.0), THROTTLE_ZERO);
        assert_eq!(throttle_angle(1.0), THROTTLE_FULL);
    }

    /// **A part turned about its pivot keeps the pivot**, and the rows are
    /// the turn when nothing moves.
    #[test]
    fn a_part_turns_about_its_pivot() {
        let turn = rotation([0.0, 1.0, 0.0], 0.7);
        let pivot = [52.0, -76.0, 20.0];
        let rows = about(turn, pivot, rotation([-1.0, 0.0, 0.0], 0.4));
        let placed: [f32; 3] = std::array::from_fn(|r| {
            (0..3).map(|k| rows[r][k] * pivot[k]).sum::<f32>() + rows[r][3]
        });
        let expected: [f32; 3] =
            std::array::from_fn(|r| (0..3).map(|k| turn[r][k] * pivot[k]).sum());
        for (a, b) in placed.iter().zip(expected) {
            assert!((a - b).abs() < 1e-3, "{placed:?} {expected:?}");
        }
    }

    /// **The controls move the way the pilot's hands would**, on the
    /// Catapult's own lever and grip: the lever's top ahead (+z) at full
    /// throttle and behind at full reverse, the grip's top to the left (+x)
    /// in a left turn and back (-z) with the torso tilted up.
    #[test]
    fn the_controls_move_the_right_way() {
        let dir = crate::remake::root().join("catapult");
        let interior = Arc::new(
            crate::remake_cockpit::load(&dir)
                .expect("it validates")
                .expect("it has one"),
        );
        let still: Matrix = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        // A part's topmost corner, placed.
        let top = |parts: &[[[f32; 4]; 3]; 4], part: u32| -> [f32; 3] {
            let v = interior
                .vertices
                .iter()
                .filter(|v| (v.word >> crate::hardware::interior::PART_SHIFT) & 3 == part)
                .max_by(|a, b| a.position[1].total_cmp(&b.position[1]))
                .expect("the part has corners");
            let rows = parts[part as usize];
            std::array::from_fn(|r| {
                (0..3).map(|k| rows[r][k] * v.position[k]).sum::<f32>() + rows[r][3]
            })
        };
        let mut instruments = CockpitInstruments::new(interior.clone());
        let ahead = top(&instruments.parts(still, 1.0), 1);
        let back = top(&instruments.parts(still, -1.0), 1);
        assert!(ahead[2] > back[2] + 5.0, "{ahead:?} {back:?}");
        let rest = top(&instruments.parts(still, 0.0), 2);
        instruments.lean = [STICK_SIDE, 0.0, 0.0];
        let left = top(&instruments.parts(still, 0.0), 2);
        assert!(left[0] > rest[0] + 0.5, "{left:?} {rest:?}");
        instruments.lean = [0.0, STICK_TILT, 0.0];
        let up = top(&instruments.parts(still, 0.0), 2);
        assert!(up[2] < rest[2] - 0.5, "{up:?} {rest:?}");
    }

    /// **The master lamps** (the Commando's overhead): dark at rest; MASTER
    /// CAUTION steady amber in the heat's warning band; MASTER WARNING
    /// flashing red, the caution dark, once a weapon runs dry or the Mech is
    /// shut down.
    #[test]
    fn the_master_lamps_follow_the_annunciators() {
        let lit = |l: [f32; 4]| l != OFF;
        let rest = HudState::default();
        assert_eq!(master_lamps(&rest, true), [OFF, OFF]);
        let warm = HudState {
            heat: HEAT_THRESHOLDS[1] + 1.0,
            ..HudState::default()
        };
        let [caution, warning] = master_lamps(&warm, false);
        assert!(lit(caution) && !lit(warning));
        let down = HudState {
            heat: HEAT_THRESHOLDS[1] + 1.0,
            lifecycle: Lifecycle::Shutdown,
            ..HudState::default()
        };
        let [caution, warning] = master_lamps(&down, true);
        assert!(!lit(caution) && lit(warning));
        assert!(!lit(master_lamps(&down, false)[1]), "it flashes");
    }

    /// **A mission's radio channel** is 100 to 199, the same each time it is
    /// flown and whatever the scene's name's case, and differs between
    /// missions (these three).
    #[test]
    fn a_missions_radio_channel_is_its_own() {
        let channels = ["bet1scn1", "tra3scn1", "out1scn1"].map(radio_channel);
        assert!(
            channels.iter().all(|c| (100..=199).contains(c)),
            "{channels:?}"
        );
        assert_eq!(radio_channel("BET1SCN1"), channels[0]);
        assert!(
            channels[0] != channels[1] && channels[1] != channels[2] && channels[0] != channels[2]
        );
    }

    /// **The heading display reads the compass's bearing**: the legs'
    /// heading and the torso's pan, negated, whole degrees, 0 to 359.
    #[test]
    fn the_heading_display_reads_the_compass() {
        let at = |legs: f32, torso: f32| {
            bearing(&HudState {
                heading_degrees: legs,
                torso_twist_degrees: torso,
                ..HudState::default()
            })
        };
        assert_eq!(at(0.0, 0.0), 0);
        assert_eq!(at(62.0, 0.0), 298);
        assert_eq!(at(50.0, 12.0), 298);
        assert_eq!(at(-90.0, 0.0), 90);
        assert_eq!(at(0.2, 0.0), 359);
        assert_eq!(at(-0.2, 0.0), 0);
    }

    /// Audit step: 7 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn every_cockpits_instruments_are_found() {
        // the_catapults_instruments_are_found
        // **The Catapult's instruments are all found** by the layout's names:
        // eight lamps on each panel, four on the stack, a full arc on each
        // gauge, the stick's lamp and the seven screens.
        {
            instruments_are_found("catapult", 7 + 20);
        }
        // the_commandos_instruments_are_found
        // **The Commando's too** (the plan's step 10, the second chassis): its
        // layout places the same instruments under the same names, and its
        // overhead's master lamps.
        {
            instruments_are_found("commando", 9 + 22);
            let dir = crate::remake::root().join("commando");
            let interior = Arc::new(
                crate::remake_cockpit::load(&dir)
                    .expect("it validates")
                    .expect("it has one"),
            );
            let instruments = CockpitInstruments::new(interior);
            assert!(
                instruments.master.iter().all(Option::is_some),
                "the_commandos_instruments_are_found"
            );
            assert!(
                instruments.screens.iter().any(|s| s.show == Show::Heading),
                "the_commandos_instruments_are_found"
            );
        }
        // the_jenners_instruments_are_found
        // **The Jenner's too** (the fourth chassis, 2026-11-22): its flat panel
        // places the same instruments under the same names, with the master
        // lamps under its one MFD and the heading strip.
        {
            instruments_are_found("isjenner", 9 + 22);
            let dir = crate::remake::root().join("isjenner");
            let interior = Arc::new(
                crate::remake_cockpit::load(&dir)
                    .expect("it validates")
                    .expect("it has one"),
            );
            let instruments = CockpitInstruments::new(interior);
            assert!(
                instruments.master.iter().all(Option::is_some),
                "the_jenners_instruments_are_found"
            );
            assert!(
                instruments.screens.iter().any(|s| s.show == Show::Heading),
                "the_jenners_instruments_are_found"
            );
            assert_eq!(
                instruments.jump_bar.len(),
                14,
                "the_jenners_instruments_are_found: the jump jets' bar gauge"
            );
            assert!(
                instruments.ppc_bar.is_empty(),
                "the_jenners_instruments_are_found: the Jenner has no PPC gauge"
            );
        }
        // the_atlas_instruments_are_found
        // **The Panther's too** (the fifth chassis, 2026-11-23): its map's
        // display in the brow over the visor and the two small displays on the
        // panel under it, under the same names; its master lamps; and its own
        // two bar gauges, the jump jets' and the PPC's charge. Nine displays
        // since its lower panel was filled (the owner, 2026-11-24): its
        // heading strip and its comms readout, as the Jenner's.
        // **The Atlas's too** (the sixth chassis, 2026-11-24): its three
        // displays in the column right of its window under the same names, its
        // heading strip and comms readout; its master lamps.
        {
            instruments_are_found("atlas", 9 + 22);
        }
        // the_panthers_instruments_are_found
        {
            instruments_are_found("panther", 9 + 22);
            let dir = crate::remake::root().join("panther");
            let interior = Arc::new(
                crate::remake_cockpit::load(&dir)
                    .expect("it validates")
                    .expect("it has one"),
            );
            let instruments = CockpitInstruments::new(interior);
            assert!(
                instruments.master.iter().all(Option::is_some),
                "the_panthers_instruments_are_found"
            );
            assert_eq!(
                instruments.jump_bar.len(),
                14,
                "the_panthers_instruments_are_found: the jump jets' bar gauge"
            );
            assert_eq!(
                instruments.ppc_bar.len(),
                14,
                "the_panthers_instruments_are_found: the PPC's charge gauge"
            );
        }
        // the_centurions_instruments_are_found
        // **The Centurion's too** (2026-12-04): its dash's radar and own Mech
        // displays, the target's, the compass and the radio overhead, under the
        // same names; its master lamps; and its two bars the ammunition's, the
        // LRM's on the left and the AC/10's on the right (no jump jets, no PPC).
        {
            instruments_are_found("centurio", 9 + 22);
            let dir = crate::remake::root().join("centurio");
            let interior = Arc::new(
                crate::remake_cockpit::load(&dir)
                    .expect("it validates")
                    .expect("it has one"),
            );
            let instruments = CockpitInstruments::new(interior);
            assert!(
                instruments.master.iter().all(Option::is_some),
                "the_centurions_instruments_are_found"
            );
            assert_eq!(
                instruments.missile_bar.len(),
                14,
                "the_centurions_instruments_are_found: the LRM's bar gauge"
            );
            assert_eq!(
                instruments.ballistic_bar.len(),
                14,
                "the_centurions_instruments_are_found: the AC/10's bar gauge"
            );
            assert!(
                instruments.jump_bar.is_empty() && instruments.ppc_bar.is_empty(),
                "the_centurions_instruments_are_found"
            );
        }
        // the_timber_wolfs_instruments_are_found
        // **The Timber Wolf's instruments are found** (its glass cockpit): the
        // band's three displays, the lance stack and its lamps, the keypad and
        // the stick's lamp; and no dash strip, weapons strip, master lamps or
        // round gauges, which the owner moved onto the band's pages
        // (2026-10-30).
        {
            let dir = crate::remake::root().join("timbrwlf");
            let interior = Arc::new(
                crate::remake_cockpit::load(&dir)
                    .expect("it validates")
                    .expect("it has one"),
            );
            let instruments = CockpitInstruments::new(interior);
            assert!(
                instruments.stack.iter().all(Option::is_some),
                "the_timber_wolfs_instruments_are_found"
            );
            assert!(
                instruments.stick_ready.is_some(),
                "the_timber_wolfs_instruments_are_found"
            );
            assert!(
                instruments.dash.iter().all(Option::is_none),
                "the_timber_wolfs_instruments_are_found"
            );
            assert!(
                instruments.weapons.iter().all(Option::is_none),
                "the_timber_wolfs_instruments_are_found"
            );
            assert!(
                instruments.master.iter().all(Option::is_none),
                "the_timber_wolfs_instruments_are_found"
            );
            assert!(
                instruments.heat_arc.is_empty() && instruments.speed_arc.is_empty(),
                "the_timber_wolfs_instruments_are_found"
            );
            // **Its screens show the Clan pages** (`"style": "clan"`), the
            // standby among them, and its stack's legends the blue lamps.
            let shows: Vec<Show> = instruments.screens.iter().map(|s| s.show).collect();
            use crate::clan_pages::Part;
            for show in [
                Show::ClanMfd,
                Show::ClanWing(Part::Left),
                Show::ClanWing(Part::Right),
                Show::ClanStandby,
                Show::ClanStack,
                Show::ClanPad,
            ] {
                assert!(
                    shows.contains(&show),
                    "the_timber_wolfs_instruments_are_found: {show:?}"
                );
            }
            assert!(
                (0..4).all(|i| shows.contains(&Show::ClanStackLegend(i))),
                "the_timber_wolfs_instruments_are_found"
            );
            assert_eq!(
                instruments.screens.len(),
                6 + 4,
                "the_timber_wolfs_instruments_are_found: {shows:?}"
            );
            // Every page key under the band and every backup key on the walls.
            let keys = &instruments.clan.as_ref().expect("the Clan's").keys;
            assert_eq!(
                keys.len(),
                5 + 8 + 5 + 10 + 10,
                "the_timber_wolfs_instruments_are_found: {keys:?}"
            );
        }
    }

    /// **The ammunition's bars read the two bins** ([`ammo_bins`]): the
    /// CN9-A's LRM 10 the missile bin and its AC/10 the other, its lasers
    /// neither; a destroyed launcher's bin is none, and so is a missing one.
    #[test]
    fn the_ammunition_bars_read_the_two_bins() {
        let weapon = |name: &str, rounds: Option<i32>| {
            let mut w = mercs_render::hud::WeaponState {
                present: true,
                rounds,
                ..Default::default()
            };
            w.name[..name.len()].copy_from_slice(name.as_bytes());
            w
        };
        let cn9 = [
            weapon("AC/10", Some(19)),
            weapon("LRM 10", Some(240)),
            weapon("M LASER", None),
            weapon("M LASER", None),
        ];
        assert_eq!(ammo_bins(&cn9), [Some(240), Some(19)]);
        let mut lost = cn9;
        lost[1].destroyed = true;
        assert_eq!(ammo_bins(&lost), [None, Some(19)]);
        assert_eq!(ammo_bins(&cn9[2..]), [None, None], "lasers draw on no bin");
    }

    /// **The Timber Wolf's light bar goes by its channel**
    /// (`clan_pages::BarWatch`): as the kit lit it all clear, red under
    /// MASTER WARNING and under the lamp test, and at the pilot's
    /// power-down by its own fade, not the keys' glow (0.73 at 0.25 s).
    #[test]
    fn the_timber_wolfs_light_bar_goes_by_its_channel() {
        let dir = crate::remake::root().join("timbrwlf");
        let interior = Arc::new(
            crate::remake_cockpit::load(&dir)
                .expect("it validates")
                .expect("it has one"),
        );
        let bar = interior
            .channels
            .iter()
            .position(|c| c == crate::clan_pages::BAR_CHANNEL)
            .expect("the bar's channel")
            + 1;
        let mut instruments = CockpitInstruments::new(interior);
        assert_eq!(instruments.clan.as_ref().and_then(|c| c.bar), Some(bar));
        let mechs = crate::enhanced_hud::Mechs::default();
        let turn = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut atlas = GlyphAtlas::new();
        let mut light = |r: &Readings, test: bool| {
            instruments
                .update(r, &mechs, turn, test, 1, &mut atlas)
                .channels[bar]
        };
        let mut r = readings(HudState::default());
        assert_eq!(light(&r, false), AUTHORED, "all clear");
        r.hud.heat = 85.0;
        r.tick += 1;
        let red = crate::clan_pages::bar_light(crate::clan_pages::Bar::Warning, 0.0, false, 1.0);
        assert_eq!(light(&r, false), red, "overheated");
        assert_eq!(light(&r, true), on(RED), "the lamp test");
        r.hud.heat = 0.0;
        r.hud.lifecycle = Lifecycle::Shutdown;
        r.boot = Some(crate::boot::shut_down(0.25, None, false));
        r.tick += 1;
        let fading = light(&r, false);
        assert!(
            fading[0] < 0.0 && (fading[3] - 0.5).abs() < 1e-6,
            "{fading:?}"
        );
        // The Catapult has no bar.
        let dir = crate::remake::root().join("catapult");
        let interior = Arc::new(crate::remake_cockpit::load(&dir).unwrap().unwrap());
        assert!(CockpitInstruments::new(interior).clan.is_none());
    }

    fn instruments_are_found(chassis: &str, screens: usize) {
        let dir = crate::remake::root().join(chassis);
        let interior = Arc::new(
            crate::remake_cockpit::load(&dir)
                .expect("it validates")
                .expect("it has one"),
        );
        let instruments = CockpitInstruments::new(interior);
        assert!(
            instruments.dash.iter().all(Option::is_some),
            "{chassis}: dash"
        );
        assert!(
            instruments.weapons.iter().all(Option::is_some),
            "{chassis}: weapons"
        );
        assert!(
            instruments.stack.iter().all(Option::is_some),
            "{chassis}: stack"
        );
        assert_eq!(instruments.heat_arc.len(), 27, "{chassis}: heat arc");
        assert_eq!(instruments.speed_arc.len(), 27, "{chassis}: speed arc");
        assert!(instruments.stick_ready.is_some(), "{chassis}: stick lamp");
        // Its displays and its driven lamps' legends: the Catapult's seven
        // and twenty; the Commando's nine (its heading display and comms
        // readout) and twenty-two (its master lamps).
        assert_eq!(
            instruments.screens.len(),
            screens,
            "{chassis}: screens and legends"
        );
        // Over its placeholder in the decals, opaque, not the empty rows.
        for screen in &instruments.screens {
            let [x, y, w, h] = screen.rect;
            let decals = &instruments.interior.decals;
            let opaque = (y..y + h)
                .flat_map(|py| (x..x + w).map(move |px| (px, py)))
                .filter(|&(px, py)| decals.get_pixel(px, py)[3] == 255)
                .count();
            assert_eq!(
                opaque as u32,
                w * h,
                "{chassis}: {:?} at {:?}",
                screen.show,
                screen.rect
            );
        }
        // Each screen its own rectangle.
        for (i, a) in instruments.screens.iter().enumerate() {
            for b in &instruments.screens[i + 1..] {
                let [ax, ay, aw, ah] = a.rect;
                let [bx, by, bw, bh] = b.rect;
                assert!(
                    ax + aw <= bx || bx + bw <= ax || ay + ah <= by || by + bh <= ay,
                    "{chassis}: {:?} and {:?} overlap",
                    a.show,
                    b.show
                );
            }
        }
    }

    /// A reading's change for [`every_reading_a_page_draws_is_in_its_key`]:
    /// its name and what it does to the readings and the cards.
    type Change = (
        &'static str,
        fn(&mut Readings, &mut crate::enhanced_hud::Mechs<'static>),
    );

    fn name_bytes<const N: usize>(words: &str) -> [u8; N] {
        let mut out = [0; N];
        for (slot, byte) in out.iter_mut().zip(words.bytes()) {
            *slot = byte;
        }
        out
    }

    /// Every reading the instruments are handed, changed one at a time: the
    /// HUD's state field by field, the readings beside it, and the cards.
    fn changes() -> Vec<Change> {
        use mercs_render::hud::{
            Contact, Inspection, LanceOrder, Lancemate, NavMark, Objective, ObjectiveStatus,
            Relation, TargetKind,
        };
        let mut out: Vec<Change> = vec![
            ("tick +1", |r, _| r.tick += 1),
            ("tick +37", |r, _| r.tick += 37),
            ("tick +500", |r, _| r.tick += 500),
            ("throttle", |r, _| {
                r.hud.throttle = (r.hud.throttle + 0.37) % 2.0 - 1.0
            }),
            ("throttle a hair", |r, _| r.hud.throttle += 0.001),
            ("heat", |r, _| r.hud.heat = (r.hud.heat + 13.7) % 110.0),
            ("heat a hair", |r, _| r.hud.heat += 0.01),
            ("heat negative", |r, _| r.hud.heat = -3.0),
            ("heat warning", |r, _| {
                r.hud.heat_warning = match r.hud.heat_warning {
                    HeatWarning::None => HeatWarning::Imminent,
                    HeatWarning::Imminent => HeatWarning::Overridden,
                    HeatWarning::Overridden => HeatWarning::None,
                }
            }),
            ("shutdown in", |r, _| {
                r.hud.shutdown_in_s = Some(r.hud.shutdown_in_s.unwrap_or(5.0) - 0.07)
            }),
            ("shutdown none", |r, _| r.hud.shutdown_in_s = None),
            ("heat rate", |r, _| {
                r.hud.heat_rate = -r.hud.heat_rate - 0.003
            }),
            ("heat rate zero", |r, _| r.hud.heat_rate = 0.0),
            ("heat sinks lost", |r, _| {
                r.hud.heat_sinks_lost = (r.hud.heat_sinks_lost + 1) % 4
            }),
            ("jump fuel", |r, _| {
                r.hud.jump_fuel = match r.hud.jump_fuel {
                    Some(f) if f < 0.9 => Some(f + 0.2),
                    Some(_) => None,
                    None => Some(0.1),
                }
            }),
            ("speed", |r, _| {
                r.hud.speed_kph = (r.hud.speed_kph + 7) % 90 - 20
            }),
            ("top speed", |r, _| r.hud.top_speed_kph += 3),
            ("reverse", |r, _| r.hud.reverse = !r.hud.reverse),
            ("altitude", |r, _| {
                r.hud.altitude_m = (r.hud.altitude_m + 9.3) % 40.0
            }),
            ("heading", |r, _| {
                r.hud.heading_degrees = (r.hud.heading_degrees + 11.0) % 360.0
            }),
            ("heading a hair", |r, _| r.hud.heading_degrees += 0.001),
            ("torso twist", |r, _| {
                r.hud.torso_twist_degrees = (r.hud.torso_twist_degrees + 17.0) % 90.0
            }),
            ("pitch", |r, _| r.hud.pitch_degrees += 3.0),
            ("masc", |r, _| r.hud.masc = !r.hud.masc),
            ("masc gauge", |r, _| {
                r.hud.masc_charge = (r.hud.masc_charge + 0.2) % 1.0;
                r.hud.masc_over = r.hud.masc_charge >= 0.75;
            }),
            ("autopilot", |r, _| r.hud.autopilot = !r.hud.autopilot),
            ("radar range", |r, _| {
                r.hud.radar_range = if r.hud.radar_range > 300_000.0 {
                    100_000.0
                } else {
                    r.hud.radar_range * 2.0
                }
            }),
            ("radar mode", |r, _| {
                r.hud.radar_mode = (r.hud.radar_mode + 1) % 5
            }),
            ("mission clock", |r, _| r.hud.mission_seconds += 1),
            ("deadline", |r, _| {
                r.hud.deadline_seconds = match r.hud.deadline_seconds {
                    None => Some(900),
                    Some(_) => None,
                }
            }),
            ("lock progress", |r, _| {
                r.hud.lock_progress = (r.hud.lock_progress + 0.3) % 1.0
            }),
            ("show weapons", |r, _| {
                r.hud.show_weapons = !r.hud.show_weapons
            }),
            ("player chassis", |r, _| r.hud.player_chassis[0] ^= 1),
            ("selected name", |r, _| r.hud.selected_name[0] ^= 1),
            ("reticle", |r, _| {
                r.hud.reticle = r.hud.reticle.map(|(x, y)| (x + 5, y))
            }),
            ("snow frame", |r, _| r.hud.snow_frame += 1),
            ("weapon present", |r, _| {
                r.hud.weapons[3].present = !r.hud.weapons[3].present
            }),
            ("weapon name", |r, _| r.hud.weapons[1].name[0] ^= 3),
            ("weapon slot order", |r, _| {
                r.hud.weapons[0].slot = (r.hud.weapons[0].slot + 7) % 12
            }),
            ("weapon rounds", |r, _| {
                r.hud.weapons[1].rounds = r.hud.weapons[1].rounds.map(|n| (n + 1) % 3)
            }),
            ("weapon destroyed", |r, _| {
                r.hud.weapons[2].destroyed = !r.hud.weapons[2].destroyed
            }),
            ("weapon recycle", |r, _| {
                r.hud.weapons[4].recycle_left_s = (r.hud.weapons[4].recycle_left_s + 0.3) % 2.0;
                r.hud.weapons[4].recycle_spent = (r.hud.weapons[4].recycle_spent + 0.2) % 1.0;
            }),
            ("weapon phase", |r, _| {
                r.hud.weapons[5].phase = match r.hud.weapons[5].phase {
                    WeaponPhase::Ready => WeaponPhase::Firing,
                    WeaponPhase::Firing => WeaponPhase::Recycling,
                    _ => WeaponPhase::Ready,
                }
            }),
            ("weapon selected", |r, _| {
                r.hud.weapons[0].selected = !r.hud.weapons[0].selected
            }),
            ("weapon band", |r, _| r.hud.weapons[0].band_m[1] += 30.0),
            ("weapon group", |r, _| {
                r.hud.weapons[2].group = (r.hud.weapons[2].group + 1) % 3
            }),
            ("section armour", |r, _| {
                let s = &mut r.hud.sections[2];
                s.armour = (s.armour + 0.13) % 1.0;
                s.front_armour = (s.front_armour + 3.0) % s.front_built.max(1.0);
            }),
            ("section armour a hair", |r, _| {
                r.hud.sections[1].front_armour -= 0.01
            }),
            ("section rear", |r, _| {
                let s = &mut r.hud.sections[3];
                s.rear_armour = (s.rear_armour + 2.0) % s.rear_built.max(1.0);
            }),
            ("section internal", |r, _| {
                r.hud.sections[5].internal = (r.hud.sections[5].internal + 0.21) % 1.0
            }),
            ("section destroyed", |r, _| {
                r.hud.sections[4].destroyed = !r.hud.sections[4].destroyed
            }),
            ("target none", |r, _| r.hud.target = None),
            ("target back", |r, _| {
                if r.hud.target.is_none() {
                    r.hud.target = Some(mercs_render::hud::TargetState {
                        relation: Relation::Enemy,
                        kind: TargetKind::Actor,
                        name: name_bytes("ATLAS"),
                        distance_units: 45_000.0,
                        screen: None,
                        sections: Some(
                            [mercs_render::hud::SectionState {
                                armour: 0.7,
                                internal: 1.0,
                                front_armour: 20.0,
                                front_built: 30.0,
                                rear_armour: 5.0,
                                rear_built: 10.0,
                                destroyed: false,
                                ..r.hud.sections[0]
                            }; mercs_render::hud::SECTIONS],
                        ),
                        destroyed: false,
                        identified: false,
                    });
                }
            }),
            ("target distance", |r, _| {
                if let Some(t) = r.hud.target.as_mut() {
                    t.distance_units = (t.distance_units + 1_370.0) % 120_000.0;
                }
            }),
            ("target distance a hair", |r, _| {
                if let Some(t) = r.hud.target.as_mut() {
                    t.distance_units += 1.0;
                }
            }),
            ("target screen", |r, _| {
                if let Some(t) = r.hud.target.as_mut() {
                    t.screen = Some(mercs_render::hud::TargetScreen::OffScreen {
                        x: r.tick % 100,
                        y: 3,
                    });
                }
            }),
            ("target identified", |r, _| {
                if let Some(t) = r.hud.target.as_mut() {
                    t.identified = !t.identified;
                }
            }),
            ("target destroyed", |r, _| {
                if let Some(t) = r.hud.target.as_mut() {
                    t.destroyed = !t.destroyed;
                }
            }),
            ("target relation", |r, _| {
                if let Some(t) = r.hud.target.as_mut() {
                    t.relation = match t.relation {
                        Relation::Enemy => Relation::Friendly,
                        Relation::Friendly => Relation::Neutral,
                        Relation::Neutral => Relation::Enemy,
                    };
                }
            }),
            ("target kind", |r, _| {
                if let Some(t) = r.hud.target.as_mut() {
                    t.kind = match t.kind {
                        TargetKind::Actor => TargetKind::Static,
                        TargetKind::Static => TargetKind::NavPoint,
                        TargetKind::NavPoint => TargetKind::Actor,
                    };
                }
            }),
            ("target name", |r, _| {
                if let Some(t) = r.hud.target.as_mut() {
                    t.name[1] ^= 1;
                }
            }),
            ("target sections", |r, _| {
                if let Some(s) = r.hud.target.as_mut().and_then(|t| t.sections.as_mut()) {
                    s[6].armour = (s[6].armour + 0.3) % 1.0;
                    s[6].destroyed = !s[6].destroyed;
                }
            }),
            ("inspection", |r, _| {
                r.hud.inspection = match r.hud.inspection {
                    None => Some(Inspection {
                        name: name_bytes("ATLAS"),
                        contents: name_bytes("J. KERENSKY"),
                        out_of_range: false,
                    }),
                    Some(i) if !i.out_of_range => Some(Inspection {
                        out_of_range: true,
                        ..i
                    }),
                    Some(i) if i.contents[0] != 0 => Some(Inspection {
                        contents: [0; 21],
                        ..i
                    }),
                    Some(_) => None,
                }
            }),
            ("contact moves", |r, _| {
                if let Some(c) = r.hud.contacts[0].as_mut() {
                    c.east += 1_000.0;
                }
            }),
            ("contact appears", |r, _| {
                r.hud.contacts[9] = match r.hud.contacts[9] {
                    None => Some(Contact {
                        east: 5_000.0,
                        north: -9_000.0,
                        relation: Relation::Enemy,
                        is_target: false,
                        kind: TargetKind::Actor,
                        facing_degrees: Some(30.0),
                        id: 9,
                    }),
                    Some(_) => None,
                }
            }),
            ("detected", |r, _| r.detected[9] = Some(r.tick)),
            ("nav point", |r, _| {
                r.hud.nav_points[0] = match r.hud.nav_points[0] {
                    None => Some(NavMark {
                        east: 80_000.0,
                        north: 40_000.0,
                        name: name_bytes("NAV ALPHA"),
                        reached: false,
                        is_target: false,
                    }),
                    Some(m) if !m.reached => Some(NavMark { reached: true, ..m }),
                    Some(_) => None,
                }
            }),
            ("nav point moves", |r, _| {
                if let Some(m) = r.hud.nav_points[0].as_mut() {
                    m.north -= 3_000.0;
                }
            }),
            ("objective", |r, _| {
                r.hud.objective_rows[0] = Some(Objective {
                    text: name_bytes("Destroy the convoy"),
                    primary: true,
                    status: match r.hud.objective_rows[0].map(|o| o.status) {
                        None | Some(ObjectiveStatus::Failed) => ObjectiveStatus::NotStarted,
                        Some(ObjectiveStatus::NotStarted) => ObjectiveStatus::InProgress,
                        Some(ObjectiveStatus::InProgress) => ObjectiveStatus::Complete,
                        Some(_) => ObjectiveStatus::Failed,
                    },
                    identify: None,
                });
            }),
            ("secondary objective", |r, _| {
                r.hud.objective_rows[1] = match r.hud.objective_rows[1] {
                    None => Some(Objective {
                        text: name_bytes("Spare the depot"),
                        primary: false,
                        status: ObjectiveStatus::InProgress,
                        identify: None,
                    }),
                    Some(_) => None,
                }
            }),
            ("lancemate", |r, _| {
                r.hud.lance[0] = match r.hud.lance[0] {
                    None => Some(Lancemate {
                        point: 2,
                        chassis: name_bytes("Kitfox"),
                        pilot: name_bytes("Fulton"),
                        health: 0.9,
                        order: LanceOrder::Formation,
                        engage_at_will: false,
                        destroyed: false,
                    }),
                    Some(_) => None,
                }
            }),
            ("lancemate health", |r, _| {
                if let Some(m) = r.hud.lance[0].as_mut() {
                    m.health = (m.health + 0.27) % 1.0;
                }
            }),
            ("lancemate order", |r, _| {
                if let Some(m) = r.hud.lance[0].as_mut() {
                    m.order = match m.order {
                        LanceOrder::Formation => LanceOrder::Attack,
                        LanceOrder::Attack => LanceOrder::Defend,
                        LanceOrder::Defend => LanceOrder::Disengage,
                        LanceOrder::Disengage => LanceOrder::Shutdown,
                        LanceOrder::Shutdown => LanceOrder::None,
                        LanceOrder::None => LanceOrder::Formation,
                    };
                }
            }),
            ("lancemate at will", |r, _| {
                if let Some(m) = r.hud.lance[0].as_mut() {
                    m.engage_at_will = !m.engage_at_will;
                }
            }),
            ("lancemate destroyed", |r, _| {
                if let Some(m) = r.hud.lance[0].as_mut() {
                    m.destroyed = !m.destroyed;
                }
            }),
            ("lancemate pilot", |r, _| {
                if let Some(m) = r.hud.lance[0].as_mut() {
                    m.pilot[0] ^= 1;
                    m.chassis[1] ^= 1;
                }
            }),
            ("lance orders", |r, _| {
                r.lance.rows = match r.lance.rows.len() {
                    0 => vec![(2, "FORMATION", "MOVING")],
                    1 => vec![(2, "ATTACK", "ENGAGING"), (3, "DEFEND", "HOLDING")],
                    _ => Vec::new(),
                };
                r.lance.points = r.lance.rows.len();
            }),
            ("log line", |r, _| {
                r.log.insert(
                    0,
                    crate::combat_log::Entry {
                        tick: r.tick,
                        words: format!("KILL {}", r.log.len()),
                        kind: crate::combat_log::Kind::Kill,
                    },
                );
                r.log.truncate(12);
            }),
            ("log cleared", |r, _| r.log.clear()),
            ("dim", |r, _| r.dim = !r.dim),
            ("ordnance feed", |r, _| r.ordnance_feed = !r.ordnance_feed),
            ("turn", |r, _| r.turn = (r.turn + 0.4) % 1.0),
            ("structure lost", |r, _| {
                r.structure_lost = (r.structure_lost + 0.05) % 0.2
            }),
            ("own card", |_, m| {
                m.own = match m.own.take() {
                    None => Some(card("CATAPULT", Some("CPLT-C1"))),
                    Some(_) => None,
                }
            }),
            ("own card tons", |_, m| {
                if let Some(c) = m.own.as_mut() {
                    c.tons = c.tons.map(|t| t + 5);
                }
            }),
            ("target card", |_, m| {
                m.target = match m.target.take() {
                    None => Some(card("ATLAS", Some("AS7-D"))),
                    Some(_) => None,
                }
            }),
            ("target card rank", |_, m| {
                if let Some(c) = m.target.as_mut() {
                    c.rank = Some(match c.rank {
                        Some(crate::factions::Rank::Elite) => crate::factions::Rank::of_skill(4),
                        _ => crate::factions::Rank::Elite,
                    });
                }
            }),
            ("target card weapons", |_, m| {
                if let Some(c) = m.target.as_mut() {
                    c.weapons
                        .push(("AC/20".to_owned(), c.weapons.len() % 2 == 0));
                    c.weapons.truncate(9);
                }
            }),
            ("target card faction", |_, m| {
                if let Some(c) = m.target.as_mut() {
                    c.faction = match c.faction {
                        None => Some("FREE RASALHAGUE REPUBLIC"),
                        Some(_) => None,
                    };
                }
            }),
            ("lance labels", |_, m| {
                m.lance = match m.lance.len() {
                    0 => vec![(2, "KFX-C".to_owned())],
                    _ => Vec::new(),
                }
            }),
            ("weapon figures", |_, m| {
                m.own_weapons = match m.own_weapons.len() {
                    0 => vec![crate::enhanced_hud::WeaponFigures {
                        slot: 1,
                        heat: 4.0,
                        damage: 7.5,
                        cycle_s: 2.0,
                        arm: Some(crate::enhanced_hud::Arm::Left),
                    }],
                    _ => Vec::new(),
                }
            }),
        ];
        // The dash's pages: each display stepped, and the mode switched.
        out.push(("left page", |r, _| step_page(r, 0)));
        out.push(("centre page", |r, _| step_page(r, 1)));
        out.push(("right page", |r, _| step_page(r, 2)));
        out.push(("mode", |r, _| {
            let next = match mode_of(r) {
                Some(Mode::Active) => Mode::Quiet,
                _ => Mode::Active,
            };
            r.pages = Some(dash_pages(next));
        }));
        out
    }

    use crate::cockpit_modes::{Display, Mode};

    fn dash_pages(mode: Mode) -> [(crate::cockpit_modes::Page, usize, usize); 3] {
        crate::cockpit_modes::DASH.map(|display| {
            let pages = crate::cockpit_modes::pages(mode, display);
            (pages[0], 0, pages.len())
        })
    }

    /// The mode the pages are of: the Quiet left display has a page fewer.
    fn mode_of(r: &Readings) -> Option<Mode> {
        let quiet = crate::cockpit_modes::pages(Mode::Quiet, Display::DashLeft).len();
        r.pages.map(|p| {
            if p[0].2 == quiet {
                Mode::Quiet
            } else {
                Mode::Active
            }
        })
    }

    fn step_page(r: &mut Readings, display: usize) {
        let Some(mode) = mode_of(r) else {
            return;
        };
        let all = crate::cockpit_modes::pages(mode, crate::cockpit_modes::DASH[display]);
        if let Some(pages) = r.pages.as_mut() {
            let (_, at, of) = pages[display];
            let at = (at + 1) % of;
            pages[display] = (all[at], at, of);
        }
    }

    fn card(name: &str, designation: Option<&str>) -> crate::enhanced_hud::Card<'static> {
        crate::enhanced_hud::Card {
            silhouette: None,
            posed: None,
            name: name.to_owned(),
            designation: designation.map(str::to_owned),
            tons: Some(65),
            range: None,
            weapons: vec![("LRM 15".to_owned(), false), ("M LASER".to_owned(), true)],
            faction: None,
            rank: None,
        }
    }

    pub(super) fn readings(hud: HudState) -> Readings {
        Readings {
            hud,
            ground: None,
            detected: [None; mercs_render::hud::CONTACTS],
            pages: Some(dash_pages(Mode::Active)),
            dim: false,
            log: Vec::new(),
            lance: LanceOrders::default(),
            turn: 0.0,
            torso_pan: 0.0,
            torso_tilt: 0.0,
            tick: 1_000,
            boot: None,
            switched_from: None,
            ordnance_feed: false,
            radio: Radio::default(),
            blanks: PageBlanks::default(),
            snow: None,
            hits: Vec::new(),
            structure_lost: 0.0,
            ppc_near: 0.0,
            band_steps: [0; 3],
            jets_firing: false,
            jets_spent_at: None,
            band_sweep: None,
            heat_shut_down: false,
            cook_off: false,
        }
    }

    /// **The screens' cache shows what a redraw shows, at every frame**
    /// (task B4): two sets of the Catapult's instruments, each with its own
    /// glyph atlas, are handed the same readings while every reading changes
    /// in turn (the HUD's state field by field, the readings beside it, the
    /// cards, the pages and the mode), held now and then for a few frames,
    /// and the atlas filled to its restart as the HUD can fill it. One
    /// caches, the other draws every screen every frame as before; each
    /// frame the screens handed to the device must be the same bytes. A page
    /// whose key misses a reading it draws fails here, named by the change.
    /// Under the Enhanced HUD's pages and without them (the stand-ins).
    ///
    /// And again with the right display as the status page (the
    /// Commando's two-display dash): the Catapult's interior, its right
    /// screen renamed.
    #[test]
    fn every_reading_a_page_draws_is_in_its_key() {
        let dir = crate::remake::root().join("catapult");
        let load = || {
            crate::remake_cockpit::load(&dir)
                .expect("it validates")
                .expect("it has one")
        };
        let mut status = load();
        let right = status
            .screens
            .remove("SCREEN_dash_right")
            .expect("its right display");
        status
            .screens
            .insert("SCREEN_dash_status".to_owned(), right);
        for interior in [load(), status] {
            cache_matches_redraw(Arc::new(interior));
        }
    }

    /// **And every reading the keystone's pages draw** (the Warhawk's, over
    /// its window: `clan_pages::overhead`), its cockpit's other screens left
    /// out.
    #[test]
    fn every_reading_the_keystone_draws_is_in_its_key() {
        let mut interior = crate::remake_cockpit::load(&crate::remake::root().join("warhawk"))
            .expect("it validates")
            .expect("it has one");
        interior
            .screens
            .retain(|name, _| name.starts_with("SCREEN_over_"));
        interior.legends.clear();
        let interior = Arc::new(interior);
        let shows: Vec<Show> = CockpitInstruments::new(interior.clone())
            .screens
            .iter()
            .map(|s| s.show)
            .collect();
        use crate::clan_pages::Part;
        assert_eq!(
            shows,
            [
                Show::OverArm(Part::Left),
                Show::OverScope,
                Show::OverArm(Part::Right)
            ]
        );
        cache_matches_redraw(interior);
    }

    fn cache_matches_redraw(interior: Arc<crate::remake_cockpit::Interior>) {
        let changes = changes();
        let named = |name: &str| {
            changes
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, change)| *change)
                .expect("a change of that name")
        };
        // **Everything a page can show, shown**: a lancemate, a nav point,
        // objectives, log lines, an inspection, a contact just detected, the
        // lance's orders, the cards' labels and the weapons' figures.
        let populated = |pages: Option<[(crate::cockpit_modes::Page, usize, usize); 3]>| {
            let hud = mercs_render::hud_cases::cases(1920, 1080)
                .into_iter()
                .find(|case| case.name == "populated")
                .expect("the populated HUD case")
                .state;
            let mut r = readings(hud);
            let mut mechs = crate::enhanced_hud::Mechs {
                own: Some(card("CATAPULT", Some("CPLT-C1"))),
                target: Some(card("ATLAS", Some("AS7-D"))),
                lance: Vec::new(),
                ground: None,
                own_weapons: Vec::new(),
            };
            for name in [
                "lancemate",
                "nav point",
                "objective",
                "secondary objective",
                "log line",
                "tick +37",
                "log line",
                "inspection",
                "contact appears",
                "detected",
                "lance orders",
                "lance labels",
                "weapon figures",
                "deadline",
                "heat warning",
                "shutdown in",
            ] {
                named(name)(&mut r, &mut mechs);
            }
            r.pages = pages;
            (r, mechs)
        };
        let turn = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        for enhanced in [true, false] {
            let mut cached = CockpitInstruments::new(interior.clone());
            let mut drawn = CockpitInstruments::new(interior.clone());
            cached.set_cache(CacheMode::On);
            drawn.set_cache(CacheMode::Off);
            let (mut atlas_cached, mut atlas_drawn) = (GlyphAtlas::new(), GlyphAtlas::new());
            let mut state = 0x9E37_79B9_7F4A_7C15u64;
            let mut restarts = 0;
            let mut frame = 0;
            let mut step = |r: &Readings,
                            mechs: &crate::enhanced_hud::Mechs<'static>,
                            last: &str,
                            frame: usize,
                            a: &mut GlyphAtlas,
                            b: &mut GlyphAtlas| {
                let one = cached.update(r, mechs, turn, false, 1, a);
                let other = drawn.update(r, mechs, turn, false, 1, b);
                // Each screen handed over by one set and not the same by the
                // other, by its rectangle.
                let differ: Vec<_> = one
                    .drawn
                    .iter()
                    .filter(|x| !other.drawn.contains(x))
                    .chain(other.drawn.iter().filter(|y| !one.drawn.contains(y)))
                    .map(|x| x.0)
                    .collect();
                assert!(
                    differ.is_empty(),
                    "enhanced {enhanced}: after \"{last}\" at frame {frame}, the cached screens differ from the redrawn ones at {differ:?}"
                );
                assert_eq!(
                    one.pixels, other.pixels,
                    "after \"{last}\" at frame {frame}"
                );
            };
            // **Each change alone**, on every arrangement of the dash's
            // pages: a frame of the populated readings, then a frame of them
            // with the one change, so the cache holds the first when the
            // second comes.
            let arrangements: Vec<_> = if enhanced {
                [Mode::Active, Mode::Quiet]
                    .into_iter()
                    .flat_map(|mode| {
                        let most = crate::cockpit_modes::DASH
                            .iter()
                            .map(|&d| crate::cockpit_modes::pages(mode, d).len())
                            .max()
                            .unwrap_or(1);
                        (0..most).map(move |k| {
                            Some(crate::cockpit_modes::DASH.map(|d| {
                                let all = crate::cockpit_modes::pages(mode, d);
                                let at = k % all.len();
                                (all[at], at, all.len())
                            }))
                        })
                    })
                    .collect()
            } else {
                vec![None]
            };
            for pages in &arrangements {
                for (name, change) in &changes {
                    if !enhanced && (name.ends_with("page") || *name == "mode") {
                        continue;
                    }
                    let (r, mechs) = populated(*pages);
                    frame += 1;
                    step(
                        &r,
                        &mechs,
                        "the populated readings",
                        frame,
                        &mut atlas_cached,
                        &mut atlas_drawn,
                    );
                    let (mut r, mut mechs) = populated(*pages);
                    change(&mut r, &mut mechs);
                    frame += 1;
                    step(&r, &mechs, name, frame, &mut atlas_cached, &mut atlas_drawn);
                }
            }
            // **Then a walk**: the changes at random, one on another, held
            // now and then, and the atlas filled to its restart.
            let (mut r, mut mechs) = populated(arrangements[0]);
            for round in 0..6 {
                for _ in 0..changes.len() {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    let (name, change) = changes[(state % changes.len() as u64) as usize];
                    // Pages only under the Enhanced HUD.
                    if r.pages.is_none() && name.ends_with("page") || name == "mode" && !enhanced {
                        continue;
                    }
                    change(&mut r, &mut mechs);
                    frame += 1;
                    step(&r, &mechs, name, frame, &mut atlas_cached, &mut atlas_drawn);
                    // Held a few frames now and then, the time going on.
                    if state % 5 == 0 {
                        for _ in 0..3 {
                            r.tick += 1;
                            frame += 1;
                            step(&r, &mechs, name, frame, &mut atlas_cached, &mut atlas_drawn);
                        }
                    }
                }
                // **The HUD fills the atlas** they share, to its restart:
                // the same glyphs asked of both, as the HUD asks them.
                for atlas in [&mut atlas_cached, &mut atlas_drawn] {
                    let before = atlas.restarts;
                    let mut size = 30.0 + round as f32;
                    while atlas.restarts == before {
                        let mut canvas = Canvas::new((4096, 4096), atlas);
                        canvas.text(
                            [10.0, 3000.0],
                            size,
                            "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
                            [255; 4],
                            Align::Left,
                        );
                        size += 0.5;
                    }
                }
                restarts += 1;
                frame += 1;
                let last = "the atlas filled";
                step(&r, &mechs, last, frame, &mut atlas_cached, &mut atlas_drawn);
            }
            assert_eq!(atlas_cached.restarts, restarts);
            assert_eq!(atlas_drawn.restarts, restarts);
            // The control: the cache served most screens, and the other set
            // none, so the comparison was not of two redraws.
            let (served, redrawn) = (cached.cache_tally(), drawn.cache_tally());
            assert_eq!(redrawn.served, 0);
            assert!(
                served.served > 10 * served.drawn,
                "enhanced {enhanced}: {served:?}"
            );
            assert!(frame > 400, "{frame} frames");
        }
    }
}
