//! **The Clan glass cockpit's pages** (the Timber Wolf's band, its standby,
//! its stack and keypad: `ADR 0044`, the
//! owner's specification and the overnight lane's mocks in
//! `imports/remake/timbrwlf/pages/`), drawn where a cockpit's package names
//! `"style": "clan"` (`remake_cockpit::Style::Clan`). The Inner Sphere
//! cockpits' pages are `enhanced_hud`'s and do not pass through here.
//!
//! **Each page is a view and a drawing**: a plain value of everything the
//! page shows, made from the readings (`*_view`), and a drawing made from
//! that value alone. The screens' cache keys a page by its view, so what it
//! draws and what its key holds cannot drift apart.
//!
//! The band's three parts each show a page from their own ring: the band
//! **chooses** one (the large MFD's TAC; on the lance's wing the lance while
//! the pilot has a lancemate, systems and weapons otherwise), and the
//! pilot **pins** another by stepping it (`F9` to `F11`, the dash's page
//! keys, as the Inner Sphere's), the page keys lit full for a pinned page,
//! dimmer for a chosen one.

pub mod overhead;

use crate::cockpit_instruments::Readings;
use crate::enhanced_hud::Mechs;
use crate::instrument::{Align, Canvas, Colour, Panel};
use mercs_render::hud::{HeatWarning, HudState, LanceOrder, Lifecycle, Relation, SECTIONS};

// ------------------------------------------------------------ the look

/// **The look's switches**: the owner's choices among the mocks'
/// alternatives (`imports/remake/timbrwlf/pages/`, sheets 2b, 3b and 4b),
/// each one line here. Tonight's picks are [`LOOK`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// The lance's page on the right wing (sheet 2b, A), else on the left.
    pub lance_on_right: bool,
    /// The heat yellow from 50% (sheet 3b, the owner's word), else the
    /// board's amber.
    pub heat_yellow: bool,
    /// The heat one thin bar along each wing, else one thicker bar. The
    /// owner's "pair of thin bars" is the two wings' (2026-11-01: the first
    /// build stacked two bars on each wing showing the same heat).
    pub heat_thin: bool,
    /// The jump jets' indicator on the left wing's inner end (sheet 4b, A),
    /// else in the large MFD's own column.
    pub jets_on_wing: bool,
    /// The MFD's 3D models intact in the band's blue, else the Inner
    /// Sphere pages' green (the owner, 2026-11-01: to be judged side by
    /// side; [`doll_colours`]).
    pub doll_blue: bool,
    /// The TAC page's arrangement, A's columns or one of B's ([`MfdLayout`]).
    /// The owner's, 2026-11-01: B1, the cards along the top, where they are
    /// read mid-combat without a glance down.
    pub mfd_layout: MfdLayout,
}

/// Tonight's picks (the overnight lane, 2026-11-01), for the owner's
/// morning choice.
pub const LOOK: Look = Look {
    lance_on_right: true,
    heat_yellow: true,
    heat_thin: true,
    jets_on_wing: true,
    doll_blue: true,
    mfd_layout: MfdLayout::CardsTop,
};

// The design board's blue (the kit's `FACE_INK`), sRGB.
const BACK: Colour = [3, 9, 18, 255];
/// **B's cards are a veil over the map** (the owner, 2026-11-01: "the map
/// details dulled 50% specifically behind the cards"): the page's ground at
/// half, so the map under a card shows at half its strength.
const VEIL: Colour = [BACK[0], BACK[1], BACK[2], 128];

/// **The MFD's 3D models' colours**: the Inner Sphere pages' bands
/// (`enhanced_hud::doll_colours`), intact in the band's blue where
/// [`Look::doll_blue`] (else their green), an untagged part dim in the
/// same. `MERCS_CLAN_DOLL_INK=green|blue` overrides it for a review.
#[must_use]
pub fn doll_colours(sections: &[mercs_render::hud::SectionState; SECTIONS]) -> [[f32; 4]; 12] {
    let blue = match std::env::var("MERCS_CLAN_DOLL_INK").ok().as_deref() {
        Some("green") => false,
        Some("blue") => true,
        _ => LOOK.doll_blue,
    };
    if blue {
        crate::enhanced_hud::doll_colours_in(sections, BLUE, [60, 160, 255, 97])
    } else {
        crate::enhanced_hud::doll_colours(sections)
    }
}
const FAINT: Colour = [8, 24, 44, 255];
const DIM: Colour = [16, 46, 88, 255];
const LINE: Colour = [40, 120, 230, 255];
const INK: Colour = [150, 210, 255, 255];
const WHITE: Colour = [225, 240, 255, 255];
const BLUE: Colour = [60, 160, 255, 255];
const AMBER: Colour = [255, 170, 50, 255];
const YELLOW: Colour = [255, 222, 70, 255];
const RED: Colour = [255, 70, 55, 255];
const GREEN: Colour = [70, 220, 120, 255];

/// `colour` at `k` of its strength, its alpha kept.
fn shade(colour: Colour, k: f32) -> Colour {
    let f = |v: u8| (f32::from(v) * k).round().clamp(0.0, 255.0) as u8;
    [f(colour[0]), f(colour[1]), f(colour[2]), colour[3]]
}

/// The Quiet cockpit's pages are dimmed, as the Inner Sphere's are.
fn lit(colour: Colour, dim: bool) -> Colour {
    if dim { shade(colour, 0.55) } else { colour }
}

const TICKS_PER_SECOND: f32 = 181.0;

/// **How long the jets' spent warning holds**, seconds (the owner: "turns
/// red and remaining on screen for a few seconds").
pub const JETS_SPENT_SECONDS: f32 = 3.0;

/// **The jump jets' fuel the warning takes over at**, a share of a full
/// charge: the original's `MECJFUEL` level (`0x1C4` of 1810).
#[must_use]
pub fn jets_low_share() -> f32 {
    mercs_sim::audio::JUMP_FUEL_WARNING_TICKS as f32
        / mercs_sim::movement::JUMP_FUEL_CAPACITY as f32
}

/// The heat's share of its scale (the recovered HUD's: the last of
/// `HEAT_THRESHOLDS`, 100).
fn heat_share(heat: f32) -> f32 {
    (heat / mercs_render::hud::HEAT_THRESHOLDS[3]).clamp(0.0, 1.0)
}

/// **The heat's colour** (the owner: blue, then yellow at 50%, red at 75%).
fn heat_colour(share: f32, look: Look) -> Colour {
    if share < 0.5 {
        BLUE
    } else if share < 0.75 {
        if look.heat_yellow { YELLOW } else { AMBER }
    } else {
        RED
    }
}

/// **The heat at its critical level** (the owner: "flashing at critical
/// level"): over the overheat threshold, where the simulation's latch runs
/// toward a shutdown.
fn heat_critical(heat: f32) -> bool {
    heat > mercs_sim::heat::OVERHEAT_THRESHOLD
}

fn armour_colour(share: f32) -> Colour {
    if share > 0.6 {
        BLUE
    } else if share > 0.25 {
        AMBER
    } else {
        RED
    }
}

/// A float as the views hold it, to the half percent: a reading moving
/// less than that does not draw the page again.
fn q(v: f32) -> i32 {
    (v * 200.0).round() as i32
}

fn text_of(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end])
        .trim()
        .to_ascii_uppercase()
}

/// The sections' names, in `HudState::sections`' order.
const SECTION_SHORT: [&str; SECTIONS] = ["HD", "LT", "CT", "RT", "LA", "RA", "LL", "RL"];
const SECTION_LONG: [&str; SECTIONS] = [
    "HEAD",
    "LEFT TORSO",
    "CENTRE TORSO",
    "RIGHT TORSO",
    "LEFT ARM",
    "RIGHT ARM",
    "LEFT LEG",
    "RIGHT LEG",
];

// ------------------------------------------------------- the band's pages

/// **The band's three parts**, in the dash's order (`F9`, `F10`, `F11`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Left,
    Centre,
    Right,
}

impl Part {
    pub const ALL: [Self; 3] = [Self::Left, Self::Centre, Self::Right];

    fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Centre => 1,
            Self::Right => 2,
        }
    }
}

/// **A page of the band**: the large MFD's combined page and its map, the
/// left wing's (the left page keys' words), the right wing's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Tac,
    Map,
    Sys,
    Heat,
    Dmg,
    Log,
    Msn,
    Lance,
    Tgt,
    Wpn,
    Insp,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Tac => "TACTICAL",
            Self::Map => "MAP",
            Self::Sys => "SYSTEMS",
            Self::Heat => "HEAT",
            Self::Dmg => "DAMAGE",
            Self::Log => "LOG",
            Self::Msn => "MISSION",
            Self::Lance => "LANCE",
            Self::Tgt => "TARGET",
            Self::Wpn => "WEAPONS",
            Self::Insp => "INSPECT",
        }
    }
}

/// **The pages a part steps through**, in order.
#[must_use]
pub fn ring(part: Part, look: Look) -> &'static [Page] {
    use Page::{Dmg, Heat, Insp, Lance, Log, Map, Msn, Sys, Tac, Tgt, Wpn};
    match (part, look.lance_on_right) {
        (Part::Centre, _) => &[Tac, Map],
        (Part::Left, true) => &[Sys, Heat, Dmg, Log, Msn],
        (Part::Left, false) => &[Lance, Sys, Heat, Dmg, Log, Msn],
        (Part::Right, true) => &[Lance, Tgt, Wpn, Insp],
        (Part::Right, false) => &[Tgt, Wpn, Insp],
    }
}

/// **Whether the pilot is in a lance of two or more** (the owner: the
/// lance's page "probably the default if the player is in a lance of two or
/// more mechs"): a lancemate standing.
#[must_use]
pub fn in_a_lance(hud: &HudState) -> bool {
    hud.lance.iter().flatten().any(|mate| !mate.destroyed)
}

/// **The page the band chooses** for a part, the pilot not having pinned
/// one: the lance on its wing while the pilot has a lancemate, else the
/// systems on the left and weapons on the right. The target stays on TAC.
#[must_use]
pub fn chosen(part: Part, hud: &HudState, look: Look) -> Page {
    let lance_here = look.lance_on_right == (part == Part::Right);
    match part {
        Part::Centre => Page::Tac,
        _ if lance_here && in_a_lance(hud) => Page::Lance,
        Part::Left => Page::Sys,
        Part::Right => Page::Wpn,
    }
}

/// **What a part shows after `step` presses of its key**: the band's
/// choice at none, else pinned, `step` on round its ring from the choice;
/// where it stands among its ring's pages and how many there are.
#[must_use]
pub fn shown(part: Part, step: u8, hud: &HudState, look: Look) -> Shown {
    let ring = ring(part, look);
    let auto = chosen(part, hud, look);
    let from = ring.iter().position(|&p| p == auto).unwrap_or(0);
    let at = (from + usize::from(step)) % ring.len();
    Shown {
        page: ring[at],
        pinned: step != 0,
        at,
        of: ring.len(),
    }
}

/// A part's page as [`shown`] finds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    pub page: Page,
    pub pinned: bool,
    pub at: usize,
    pub of: usize,
}

/// The band's three pages from the readings.
#[must_use]
pub fn band_pages(r: &Readings, look: Look) -> [Shown; 3] {
    Part::ALL.map(|part| shown(part, r.band_steps[part.index()], &r.hud, look))
}

// ------------------------------------------------------ the band's frame

/// **The band's three screens in one frame** (the owner, 2026-11-01: the
/// map across the whole band, its seams lined up): each screen's canvas as
/// `[x0, y0, x1, y1]` in the large MFD's own pixels; the left wing, the
/// MFD, the right wing.
///
/// The band is one sheet round the eye, 66 from it
/// (`cockpit_kit.clan_band`): the MFD 52 degrees across (-26 to 26) and 20
/// high (-36 to -16), each wing 24 across and 16 high (-36 to -20), its
/// top stepped 4 under the MFD's and its foot level with it. Each screen's
/// pixels are even in azimuth and elevation (`about_eye`'s UVs), so a
/// wing's 512 pixels across its 24 degrees are 0.923 of the MFD's 1024 to
/// 52, and its rows 0.908 of the MFD's 438 to 20.
///
/// **A wing's canvas reaches the MFD's top** (the owner, 2026-11-01: the
/// map "on these corners too, with that angled cut to the side panels"):
/// its screen climbs into the band's shoulder, the glass's step from the
/// MFD's top corner down to the wing's top over 2.4 degrees out from the
/// seam, and its canvas is taller by the shoulder's rows (the Timber
/// Wolf's 482 against the page's 386, 20 degrees against 16). The page
/// keeps its rows below them ([`WING_STEP`], [`wing`]); only the shoulder
/// of the rows above shows. `tests::the_band_frame_meets_at_its_seams`
/// measures it all from the package.
pub const BAND: [[f32; 4]; 3] = [
    [-WING_REACH, 0.0, 0.0, MFD_H],
    [0.0, 0.0, MFD_W, MFD_H],
    [MFD_W, 0.0, MFD_W + WING_REACH, MFD_H],
];
/// A wing across, in the band's frame: 24 of the MFD's 52 degrees.
const WING_REACH: f32 = MFD_W * 24.0 / 52.0;
/// A wing's top under the MFD's, in the band's frame: 4 of its 20 degrees.
/// Its page stands below it, the shoulder over it.
const WING_STEP: f32 = MFD_H * 4.0 / 20.0;

/// **The band as it shows**, `[x0, y0, x1, y1]` in its frame: [`BAND`]'s
/// screens, each wing's from its top down (its page). Its shoulder is
/// nearer the MFD's foot's middle than the wing's far top corner, so the
/// map's reach ([`band_shown`]) is theirs.
const SHOWN: [[f32; 4]; 3] = [
    [-WING_REACH, WING_STEP, 0.0, MFD_H],
    [0.0, 0.0, MFD_W, MFD_H],
    [MFD_W, WING_STEP, MFD_W + WING_REACH, MFD_H],
];

/// **Where a wing's page begins on its canvas of `size`**, in its
/// pixels: the wing's top ([`WING_STEP`]) to the row, the shoulder's
/// rows above it.
fn page_top(part: Part, size: (u32, u32)) -> f32 {
    band_rect_on(part, size, [0.0, WING_STEP, 0.0, 0.0])[1].round()
}

/// **A part's canvas of `size` from the band's frame** (`crate::radar_map`'s
/// affine): the band's pixels to the canvas's.
fn band_frame(part: Part, size: (u32, u32)) -> crate::radar_map::Frame {
    let [x0, y0, x1, y1] = BAND[part.index()].map(f64::from);
    let sx = f64::from(size.0) / (x1 - x0);
    let sy = f64::from(size.1) / (y1 - y0);
    [sx, 0.0, -x0 * sx, 0.0, sy, -y0 * sy]
}

/// [`band_frame`] as the plane a canvas draws on.
fn band_panel(part: Part, size: (u32, u32)) -> Panel {
    let f = band_frame(part, size).map(|v| v as f32);
    Panel::from_forward([f[0], f[1], f[2], f[3], f[4], f[5], 0.0, 0.0, 1.0])
}

/// A rectangle `[x, y, width, height]` of the band's frame on a part's
/// canvas of `size`.
fn band_rect_on(part: Part, size: (u32, u32), r: [f32; 4]) -> [f32; 4] {
    let f = band_frame(part, size);
    let [x, y, w, h] = r.map(f64::from);
    [f[0] * x + f[2], f[4] * y + f[5], f[0] * w, f[4] * h].map(|v| v as f32)
}

/// **Draw in the band's frame** on a part's canvas: `draw` with a pen whose
/// unit is the MFD's pixel, on the plane taking it to the canvas; the plane
/// and its affine handed to it, for a drawing that leaves the plane (the
/// contours' map) and comes back.
fn in_band(
    p: &mut Pen<'_, '_>,
    part: Part,
    draw: impl FnOnce(&mut Pen<'_, '_>, &(crate::radar_map::Frame, Panel)),
) {
    let frame = band_frame(part, p.c.size);
    let panel = band_panel(part, p.c.size);
    p.c.enter(panel);
    let mut band = Pen {
        c: &mut *p.c,
        u: 1.0,
        dim: p.dim,
        down: 0.0,
    };
    draw(&mut band, &(frame, panel));
    p.c.flat();
}

// ------------------------------------------------- the cards' handover

/// **The card a wing's page takes over** (the owner, 2026-11-01: "When the
/// player has their own mech status visible on the left wing display, the
/// own mech status card should disappear from the map screen until the
/// left wing display switches to something else. The same goes for the
/// target status card on the right wing display"): the left wing's DMG the
/// own Mech's (0), the right wing's TGT and INSP the target's (1).
#[must_use]
pub fn carries(part: Part, page: Page) -> Option<usize> {
    match (part, page) {
        (Part::Left, Page::Dmg) => Some(0),
        (Part::Right, Page::Tgt | Page::Insp) => Some(1),
        _ => None,
    }
}

/// Whether each card, the own Mech's then the target's, is its wing's.
#[must_use]
pub fn with_wings(pages: &[Shown; 3]) -> [bool; 2] {
    [
        carries(Part::Left, pages[0].page) == Some(0),
        carries(Part::Right, pages[2].page) == Some(1),
    ]
}

/// **How long a card takes across** (the owner's choice, 2026-11-01: the
/// card slides across, about 0.4 s, eased), and the steps the views hold
/// its way in (their keys with them).
pub const SWEEP_SECONDS: f32 = 0.4;
const SWEEP_STEPS: u8 = 48;

/// **The cards' ways across, latched** by the instruments, as
/// [`JetsWatch`] is: each card's share of the way from its MFD corner (0)
/// to its wing (1), moving toward where its wing's page puts it by one over
/// [`SWEEP_SECONDS`] a second; at once the first time.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sweep {
    at: Option<[f32; 2]>,
    tick: i32,
}

impl Sweep {
    /// This frame's pages: the ways after them (or [`held_sweep`]'s).
    pub fn step(&mut self, pages: &[Shown; 3], tick: i32) -> [f32; 2] {
        let goal = with_wings(pages).map(|w| if w { 1.0 } else { 0.0 });
        let at = match self.at {
            Some(at) => {
                let most = (tick - self.tick).max(0) as f32 / TICKS_PER_SECOND / SWEEP_SECONDS;
                std::array::from_fn(|i| at[i] + (goal[i] - at[i]).clamp(-most, most))
            }
            None => goal,
        };
        self.at = Some(at);
        self.tick = tick;
        held_sweep().map_or(at, |held| [held; 2])
    }
}

/// **`MERCS_CLAN_SWEEP_AT=<0..1>`**: both cards held that far across, for a
/// review of the sweep mid-way.
fn held_sweep() -> Option<f32> {
    std::env::var("MERCS_CLAN_SWEEP_AT")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, 1.0))
}

/// **A card's way across as the views hold it**: how far, in
/// [`SWEEP_STEPS`], and whether its wing's page has it (it goes out to it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Passage {
    at: u8,
    out: bool,
}

impl Passage {
    /// Where its wing's page puts it: home on the MFD, or with its wing.
    fn settled(self) -> bool {
        self.at == if self.out { SWEEP_STEPS } else { 0 }
    }

    /// With its wing, the MFD's corner empty.
    fn gone(self) -> bool {
        self.out && self.settled()
    }

    /// Its share of the way, as the time runs.
    fn share(self) -> f32 {
        f32::from(self.at) / f32::from(SWEEP_STEPS)
    }

    /// Its share of the way, eased.
    fn eased(self) -> f32 {
        smooth(self.share())
    }
}

/// `t` eased in and out, held to `0..=1`.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// **The drop's share of a card's way** (the owner, 2026-11-01: "having
/// the card drop and then slide might look better"): it first falls to its
/// landing's height on the MFD, then slides across, so it crosses the seam
/// low enough to stay on the glass (a straight path left its name above the
/// wing's top between 2.4 and 10 degrees out). Back from its wing, the
/// slide first, then the rise.
const DROP: f32 = 0.35;

/// The cards' ways from the readings (settled where nothing latched them).
fn passages(r: &Readings, pages: &[Shown; 3]) -> [Passage; 2] {
    let with = with_wings(pages);
    let at = r
        .band_sweep
        .unwrap_or(with.map(|w| if w { 1.0 } else { 0.0 }));
    std::array::from_fn(|i| Passage {
        at: (at[i].clamp(0.0, 1.0) * f32::from(SWEEP_STEPS)).round() as u8,
        out: with[i],
    })
}

/// **Where a card's model lands on its wing**, `[x, y, width, height]` in
/// the band's frame: B1's size, where the wing's page carries the model
/// (the own Mech's on DMG left of its sections, the target's on TGT and
/// INSP under its name).
const LANDING: [[f32; 4]; 2] = [[-455.0, 195.0, 204.0, 152.0], [1039.0, 238.0, 204.0, 188.0]];

/// **A card on its way**, `t` of it (as the time runs, [`Passage::share`]):
/// its rectangle `[x0, y0, x1, y1]` and its model's `[x, y, width, height]`,
/// the band's frame, from its MFD corner (`g`'s) to its wing, the card moved
/// with its model: down to its landing's height over the first [`DROP`] of
/// the way, then across, each eased.
fn on_its_way(g: &Cards, which: usize, t: f32) -> ([f32; 4], [f32; 4]) {
    let (card, home) = if which == 0 {
        (g.own, g.own_doll)
    } else {
        (g.target, g.target_doll)
    };
    let land = LANDING[which];
    let down = smooth(t / DROP);
    let across = smooth((t - DROP) / (1.0 - DROP));
    let doll: [f32; 4] = std::array::from_fn(|k| {
        let e = if k == 1 { down } else { across };
        home[k] + (land[k] - home[k]) * e
    });
    let (dx, dy) = (doll[0] - home[0], doll[1] - home[1]);
    (
        [card[0] + dx, card[1] + dy, card[2] + dx, card[3] + dy],
        doll,
    )
}

/// **A card's frame and words on its way**: whole until three quarters
/// across, then fading as the wing's page takes its model.
fn chrome(e: f32) -> f32 {
    let t = ((e - 0.75) / 0.25).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// **The 3D models a band screen carries** (the dash's E5 models drawn over
/// the page, `cockpit_instruments`): each its Mech, the own (0) or the
/// target (1), and its rectangle `[x, y, width, height]` on the screen's
/// canvas of `size`, which may reach past the canvas (a card on its way
/// across a seam: the instruments cut the model at the screen's edge). The
/// MFD's in its cards (A: its columns) while each is home or on its way; a
/// wing's on its way, or on the page that has it.
#[must_use]
pub fn band_dolls(part: Part, r: &Readings, size: (u32, u32)) -> Vec<(usize, [f32; 4])> {
    band_dolls_in(part, r, size, mfd_layout())
}

/// [`band_dolls`] in the arrangement `layout`.
fn band_dolls_in(
    part: Part,
    r: &Readings,
    size: (u32, u32),
    layout: MfdLayout,
) -> Vec<(usize, [f32; 4])> {
    let pages = band_pages(r, LOOK);
    let ways = passages(r, &pages);
    let g = cards(layout).filter(|_| pages[1].page != Page::Map);
    let on = |d: [f32; 4]| band_rect_on(part, size, d);
    match part {
        Part::Centre if pages[1].page == Page::Map => Vec::new(),
        Part::Centre => match g {
            None => vec![(0, on(OWN_DOLL)), (1, on(TARGET_DOLL))],
            Some(g) => (0..2)
                .filter(|&k| !ways[k].gone())
                .map(|k| (k, on(on_its_way(&g, k, ways[k].share()).1)))
                .collect(),
        },
        wing => {
            let k = usize::from(wing == Part::Right);
            let way = ways[k];
            let has = carries(wing, pages[wing.index()].page) == Some(k);
            match g {
                Some(g) if !way.settled() => vec![(k, on(on_its_way(&g, k, way.share()).1))],
                _ if has => vec![(k, on(LANDING[k]))],
                _ => Vec::new(),
            }
        }
    }
}

// -------------------------------------------------------------- the alerts

/// **The jump jets' state** (the owner: "the jump jet indicator displays
/// green while jumpjets are active, flashes amber when jump jet fuel is low
/// while jumping and turns red and remaining on screen for a few seconds
/// when jump jet fuel is depleted").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jets {
    Off,
    Firing,
    Low,
    Spent,
}

/// The jets' state from the readings: spent while the fuel ran out under
/// the jets within [`JETS_SPENT_SECONDS`] (the instruments latch the tick,
/// [`JetsWatch`]); low while firing under [`jets_low_share`]; firing.
#[must_use]
pub fn jets(r: &Readings) -> Jets {
    let Some(fuel) = r.hud.jump_fuel else {
        return Jets::Off;
    };
    let hold = (JETS_SPENT_SECONDS * TICKS_PER_SECOND) as i32;
    if r.jets_spent_at
        .is_some_and(|at| (0..hold).contains(&(r.tick - at)))
    {
        Jets::Spent
    } else if r.jets_firing && fuel < jets_low_share() {
        Jets::Low
    } else if r.jets_firing {
        Jets::Firing
    } else {
        Jets::Off
    }
}

/// **The jets' spent edge, latched** (the instruments keep one): the tick
/// the fuel ran out while the jets fired, held until they fire again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JetsWatch {
    firing: bool,
    spent_at: Option<i32>,
}

impl JetsWatch {
    /// This frame's readings: the latch after them.
    pub fn step(&mut self, jets_firing: bool, fuel: Option<f32>, tick: i32) -> Option<i32> {
        if jets_firing {
            self.spent_at = None;
        } else if self.firing && fuel.is_some_and(|f| f <= 0.0) {
            self.spent_at = Some(tick);
        }
        self.firing = jets_firing;
        self.spent_at
    }
}

// ------------------------------------------------------- the master bar

/// **The band's light bar's channel** (`cockpit_kit.clan_band`'s `band
/// light`, placed with the band's middle).
pub const BAR_CHANNEL: &str = "dash_centre/band_light";

/// **What the band's light bar shows** (the owner, 2026-11-01: "the blue
/// light bar that runs along the top of the band display [could] double as
/// a master warning indicator"), highest first: the first that holds is
/// shown ([`bar_state`]). The pilot's own power-down stands above them all
/// as the bar's power ([`bar_power`]): it fades whatever the bar shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bar {
    /// **Shut down by the heat**: steady red until the heat falls and the
    /// Mech restarts (his answer). Above the critical flash and the rest:
    /// "steady" is his word, and a shut-down Mech can act on none of them.
    HeatShutdown,
    /// **A new critical hit**, internal structure struck or a section lost:
    /// red, flashing, for [`CRITICAL_SECONDS`] from each new one.
    Critical,
    /// **The heat override's cook-off can come** ([`cook_off_due`]): a red
    /// flash, slower than a hit's.
    CookOff,
    /// **Missiles coming at the player** (`HudState::incoming`): a quick
    /// pulse, amber to red.
    Incoming,
    /// **MASTER WARNING** (`cockpit_instruments::master_state`, the
    /// Commando's rule): steady red. Overheated is among it.
    Warning,
    /// **The jets' fuel ran out under them** ([`Jets::Spent`], held
    /// [`JETS_SPENT_SECONDS`]): steady red.
    JetsDry,
    /// **The jets low while jumping** ([`Jets::Low`]): a yellow pulse.
    JetsLow,
    /// **An enemy holds a missile lock on the player**
    /// (`HudState::locked_on`): a slow amber pulse.
    LockedOn,
    /// **MASTER CAUTION**: steady yellow.
    Caution,
    /// All clear: the band's blue, as the kit lit it.
    Clear,
    /// Dark: the pilot's power-down, held for a review ([`held_bar`]). The
    /// game's own goes by [`bar_power`].
    Dark,
}

impl Bar {
    /// Every state, highest first, the review's dark last.
    pub const ALL: [Bar; 11] = [
        Bar::HeatShutdown,
        Bar::Critical,
        Bar::CookOff,
        Bar::Incoming,
        Bar::Warning,
        Bar::JetsDry,
        Bar::JetsLow,
        Bar::LockedOn,
        Bar::Caution,
        Bar::Clear,
        Bar::Dark,
    ];

    /// Its name, as [`held_bar`] reads it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Bar::HeatShutdown => "heat-shutdown",
            Bar::Critical => "critical",
            Bar::CookOff => "cook-off",
            Bar::Incoming => "incoming",
            Bar::Warning => "warning",
            Bar::JetsDry => "jets-dry",
            Bar::JetsLow => "jets-low",
            Bar::LockedOn => "locked-on",
            Bar::Caution => "caution",
            Bar::Clear => "clear",
            Bar::Dark => "dark",
        }
    }
}

/// **How long a critical hit flashes the bar**, seconds (the owner: "about
/// 3 s per new critical hit").
pub const CRITICAL_SECONDS: f32 = 3.0;
const CRITICAL_TICKS: i32 = (CRITICAL_SECONDS * TICKS_PER_SECOND) as i32;
/// A section's structure falling by more than this share is struck.
const STRUCK: f32 = 1e-4;
/// The flashes a second: a hit's, and the cook-off's slower one; the share
/// of each lit, and the level between.
const CRITICAL_HZ: f32 = 4.0;
const COOK_OFF_HZ: f32 = 2.0;
const FLASH_LIT: f32 = 0.5;
const FLASH_LOW: f32 = 0.08;
/// The pulses' periods, seconds: incoming's quick, the jets' low, the
/// enemy's lock slow; and the least of each pulse's level.
const INCOMING_PERIOD: f32 = 0.4;
const JETS_LOW_PERIOD: f32 = 0.7;
const LOCKED_ON_PERIOD: f32 = 1.6;
const PULSE_LOW: f32 = 0.3;
/// Under less flashing a flash holds at this level, and a pulse at its
/// middle.
const CALM_FLASH: f32 = 0.8;
/// **How long the bar fades at the pilot's power-down**, seconds (the
/// owner: about half a second).
pub const BAR_FADE_SECONDS: f32 = 0.5;

/// **Shut down by the heat**: the simulation's flag, or a review's held
/// shutdown with a hold to run (`MERCS_SHUT_AT` without
/// `MERCS_SHUT_MANUAL`).
fn heat_down(r: &Readings) -> bool {
    r.heat_shut_down
        || r.boot
            .is_some_and(|b| b.hud.shutdown && b.hud.hold.is_some())
}

/// **Powered down by the pilot**: shut down, or off before the first
/// start-up, and not by the heat.
fn pilot_down(r: &Readings) -> bool {
    !heat_down(r)
        && (r.hud.lifecycle == Lifecycle::Shutdown || r.boot.is_some_and(|b| b.hud.shutdown))
}

/// **What the bar shows**, `struck` while a new critical hit's flash runs
/// ([`BarWatch`]). The pilot's own shutdown calls no MASTER WARNING here:
/// the bar fades out in what it showed before.
#[must_use]
pub fn bar_state(r: &Readings, struck: bool) -> Bar {
    if heat_down(r) {
        return Bar::HeatShutdown;
    }
    let mut hud = r.hud;
    if pilot_down(r) {
        hud.lifecycle = Lifecycle::Running;
    }
    let [caution, warning] = crate::cockpit_instruments::master_state(&hud);
    if struck {
        Bar::Critical
    } else if r.cook_off {
        Bar::CookOff
    } else if r.hud.incoming[0].is_some() {
        Bar::Incoming
    } else if warning {
        Bar::Warning
    } else {
        match jets(r) {
            Jets::Spent => Bar::JetsDry,
            Jets::Low => Bar::JetsLow,
            _ if r.hud.locked_on.is_some() => Bar::LockedOn,
            _ if caution => Bar::Caution,
            _ => Bar::Clear,
        }
    }
}

/// **The bar's power**, 0 dark to 1 lit: fading out over
/// [`BAR_FADE_SECONDS`] at the pilot's power-down and dark while it holds;
/// glowing on at the start-up with the band's large MFD, as its tube opens
/// (`boot::Screen::DashCentre`); lit through a heat shutdown and the
/// restart after it (`heat_last`: the last shutdown was the heat's); with
/// the keys' glow as the Mech dies.
#[must_use]
pub fn bar_power(r: &Readings, heat_last: bool) -> f32 {
    match r.boot.as_ref() {
        Some(b) if b.hud.failure.is_some() => b.lamps.keys,
        Some(b) if b.switch.is_some() => 1.0,
        Some(b) if b.hud.shutdown => {
            if heat_down(r) {
                1.0
            } else {
                1.0 - crate::boot::ramp(b.t, 0.0, BAR_FADE_SECONDS)
            }
        }
        Some(_) if heat_last => 1.0,
        Some(b) => {
            let mfd = b.screen(crate::boot::Screen::DashCentre);
            if mfd.dark { 0.0 } else { mfd.open }
        }
        None if pilot_down(r) => 0.0,
        None => 1.0,
    }
}

/// A colour of the band's palette in linear light, as a channel takes it.
fn linear(c: Colour) -> [f32; 3] {
    let f = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    [f(c[0]), f(c[1]), f(c[2])]
}

/// **The bar's light** in a state, `seconds` into its flash or pulse (lit
/// at 0), at `power`: the channel's `[r, g, b, level]`, the colour negative
/// for the kit's own blue. Its colours are the band's palette ([`RED`],
/// [`AMBER`], [`YELLOW`]); under less flashing the flashes hold steady and
/// the pulses at their middle.
#[must_use]
pub fn bar_light(bar: Bar, seconds: f32, less_flashing: bool, power: f32) -> [f32; 4] {
    let pulse = |period: f32| {
        if less_flashing {
            0.5
        } else {
            0.5 + 0.5 * (std::f32::consts::TAU * seconds / period).cos()
        }
    };
    let flash = |hz: f32| {
        if less_flashing {
            CALM_FLASH
        } else if (seconds * hz).rem_euclid(1.0) < FLASH_LIT {
            1.0
        } else {
            FLASH_LOW
        }
    };
    let (colour, level) = match bar {
        Bar::Clear => (None, 1.0),
        Bar::Dark => (None, 0.0),
        Bar::HeatShutdown | Bar::Warning | Bar::JetsDry => (Some(linear(RED)), 1.0),
        Bar::Caution => (Some(linear(YELLOW)), 1.0),
        Bar::Critical => (Some(linear(RED)), flash(CRITICAL_HZ)),
        Bar::CookOff => (Some(linear(RED)), flash(COOK_OFF_HZ)),
        Bar::Incoming => {
            let p = pulse(INCOMING_PERIOD);
            let [a, r] = [linear(AMBER), linear(RED)];
            (
                Some(std::array::from_fn(|k| a[k] + (r[k] - a[k]) * p)),
                PULSE_LOW + (1.0 - PULSE_LOW) * p,
            )
        }
        Bar::JetsLow => (
            Some(linear(YELLOW)),
            PULSE_LOW + (1.0 - PULSE_LOW) * pulse(JETS_LOW_PERIOD),
        ),
        Bar::LockedOn => (
            Some(linear(AMBER)),
            PULSE_LOW + (1.0 - PULSE_LOW) * pulse(LOCKED_ON_PERIOD),
        ),
    };
    let [r, g, b] = colour.unwrap_or([-1.0; 3]);
    [r, g, b, level * power.clamp(0.0, 1.0)]
}

/// **The bar's latches** (the instruments keep one, as [`JetsWatch`]):
/// each section's structure as last seen, the tick of the last new
/// critical hit, and whether the last shutdown was the heat's.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BarWatch {
    seen: Option<[(f32, bool); SECTIONS]>,
    struck_at: Option<i32>,
    heat_last: bool,
}

impl BarWatch {
    /// This frame's readings: the bar's state, how far into its flash or
    /// pulse (seconds), and its power ([`held_bar`]'s where one is held).
    /// **A hit is new** where a section's structure fell, or a section was
    /// lost, since the last frame; what the first frame finds was already
    /// seen and does not flash.
    pub fn look(&mut self, r: &Readings) -> (Bar, f32, f32) {
        let now = r.hud.sections.map(|s| (s.internal, s.destroyed));
        if let Some(seen) = self.seen {
            if now
                .iter()
                .zip(&seen)
                .any(|(n, s)| n.0 < s.0 - STRUCK || (n.1 && !s.1))
            {
                self.struck_at = Some(r.tick);
            }
        }
        self.seen = Some(now);
        if heat_down(r) {
            self.heat_last = true;
        } else if pilot_down(r) || (r.boot.is_none() && r.hud.lifecycle == Lifecycle::Running) {
            self.heat_last = false;
        }
        if let Some((bar, at)) = held_bar() {
            return (bar, at, 1.0);
        }
        let since = self
            .struck_at
            .map(|at| r.tick - at)
            .filter(|t| (0..CRITICAL_TICKS).contains(t));
        let bar = bar_state(r, since.is_some());
        // A hit's flash from its own first moment, lit; the rest by the
        // mission clock.
        let seconds = match (bar, since) {
            (Bar::Critical, Some(t)) => t as f32 / TICKS_PER_SECOND,
            _ => r.tick as f32 / TICKS_PER_SECOND,
        };
        (bar, seconds, bar_power(r, self.heat_last))
    }

    /// This frame's light for the bar's channel ([`bar_light`]).
    pub fn step(&mut self, r: &Readings) -> [f32; 4] {
        let (bar, seconds, power) = self.look(r);
        bar_light(
            bar,
            seconds,
            crate::graphics_settings::reduce_flashing(),
            power,
        )
    }
}

/// **`MERCS_CLAN_BAR_HOLD=<state>[,<seconds>]`**: the bar held in a state
/// ([`Bar::name`]) at full power, that far into its flash or pulse (0, lit,
/// by default), for a still.
fn held_bar() -> Option<(Bar, f32)> {
    held_bar_of(&std::env::var("MERCS_CLAN_BAR_HOLD").ok()?)
}

fn held_bar_of(given: &str) -> Option<(Bar, f32)> {
    let mut parts = given.split(',');
    let name = parts.next()?.trim().to_ascii_lowercase();
    let bar = Bar::ALL.into_iter().find(|b| b.name() == name)?;
    let at = parts
        .next()
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.0);
    Some((bar, at))
}

/// **Whether the heat override's cook-off can come**, the severe band as
/// the rules in force run it (`MissionRuntime::severe_heat_band`): over
/// `heat::SEVERE_THRESHOLD` (100) with the shutdown overridden and a live
/// ammunition bin aboard, under the shipped rule
/// (`HeatOverridePenalty::CentreTorso`, `shipped_rule`): an episode every
/// `heat::OVERRIDE_EPISODE_TICKS` (7.4 s) cooks off the first live bin.
/// Under `MERCS_HEAT_OVERRIDE=classic` the module's draw wins at no update
/// delta from 1 to 6 and the runtime steps at 1, so nothing can cook off;
/// not overriding, the band destroys the Mech after twenty seconds and
/// cooks off nothing. Both read as no risk.
#[must_use]
pub fn cook_off_due(heat: f32, overriding: bool, shipped_rule: bool, live_bin: bool) -> bool {
    heat > mercs_sim::heat::SEVERE_THRESHOLD && overriding && shipped_rule && live_bin
}

/// Whether a weapon wants a lock (`WeaponClass::guided`), by its name.
fn guided(name: &[u8]) -> bool {
    mercs_sim::weapon_catalog::index_of(&text_of_raw(name))
        .and_then(mercs_sim::weapon_catalog::class)
        .is_some_and(|class| class.guided)
}

fn text_of_raw(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// **The missile lock as the guided weapons show it** (the owner: "missile
/// lock is indicated via green flashing of the relevant weapon systems"):
/// its share while it is being earned, flashing once made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockShow {
    None,
    /// Being earned: its share, in [`q`]'s steps.
    Earning(i32),
    /// Made: the flash's phase.
    Made(bool),
}

fn lock_show(r: &Readings, blink: bool) -> LockShow {
    let p = r.hud.lock_progress;
    if p >= 1.0 {
        LockShow::Made(blink)
    } else if p > 0.0 {
        LockShow::Earning(q(p))
    } else {
        LockShow::None
    }
}

fn blink_of(r: &Readings) -> bool {
    crate::enhanced_hud::blinking(r.tick as f32 / TICKS_PER_SECOND)
}

// --------------------------------------------------------------- drawing

/// The pen: a canvas, the page's unit (its pixels per the mock's) and how
/// far down the canvas the page begins, in its pixels (a wing's under its
/// shoulder, [`page_top`]).
struct Pen<'p, 'a> {
    c: &'p mut Canvas<'a>,
    u: f32,
    dim: bool,
    down: f32,
}

impl Pen<'_, '_> {
    fn ink(&self, colour: Colour) -> Colour {
        lit(colour, self.dim)
    }

    /// A point of the page on the canvas.
    fn at(&self, a: [f32; 2]) -> [f32; 2] {
        [a[0] * self.u, a[1] * self.u + self.down]
    }

    /// A rectangle `[x0, y0, x1, y1]` of the page on the canvas.
    fn on(&self, r: [f32; 4]) -> [f32; 4] {
        let ([x0, y0], [x1, y1]) = (self.at([r[0], r[1]]), self.at([r[2], r[3]]));
        [x0, y0, x1, y1]
    }

    fn text(&mut self, at: [f32; 2], size: f32, words: &str, colour: Colour, align: Align) {
        let colour = self.ink(colour);
        let at = self.at(at);
        self.c.text(at, size * self.u, words, colour, align);
    }

    /// Text shrunk to fit `room`, in the mock's units.
    fn fitted(
        &mut self,
        at: [f32; 2],
        size: f32,
        words: &str,
        room: f32,
        colour: Colour,
        align: Align,
    ) {
        let width = self.c.atlas.width(size * self.u, words) / self.u;
        let size = if width > room {
            size * room / width
        } else {
            size
        };
        self.text(at, size, words, colour, align);
    }

    fn width(&self, size: f32, words: &str) -> f32 {
        self.c.atlas.width(size * self.u, words) / self.u
    }

    fn fill(&mut self, r: [f32; 4], radius: f32, colour: Colour) {
        if r[2] <= r[0] || r[3] <= r[1] {
            return;
        }
        let colour = self.ink(colour);
        let r = self.on(r);
        self.c.fill_rect(r, radius * self.u, colour);
    }

    fn frame(&mut self, r: [f32; 4], width: f32, radius: f32, colour: Colour) {
        let colour = self.ink(colour);
        let r = self.on(r);
        self.c
            .stroke_rect(r, width * self.u, radius * self.u, colour);
    }

    fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, colour: Colour) {
        let colour = self.ink(colour);
        let (a, b) = (self.at(a), self.at(b));
        self.c.line(a, b, width * self.u, colour);
    }

    fn poly(&mut self, points: &[[f32; 2]], width: f32, colour: Colour, closed: bool) {
        let colour = self.ink(colour);
        let points: Vec<[f32; 2]> = points.iter().map(|&p| self.at(p)).collect();
        self.c.polyline(&points, width * self.u, colour, closed);
    }

    fn triangle(&mut self, a: [f32; 2], b: [f32; 2], c: [f32; 2], colour: Colour) {
        let colour = self.ink(colour);
        let (a, b, c) = (self.at(a), self.at(b), self.at(c));
        self.c.triangle(a, b, c, colour);
    }

    fn arc(
        &mut self,
        centre: [f32; 2],
        radius: f32,
        width: f32,
        start: f32,
        sweep: f32,
        colour: Colour,
    ) {
        let colour = self.ink(colour);
        let centre = self.at(centre);
        self.c.arc(
            centre,
            radius * self.u,
            width * self.u,
            start,
            sweep,
            colour,
        );
    }

    /// The corner marks of a rectangle.
    fn corners(&mut self, r: [f32; 4], n: f32, width: f32) {
        let [x0, y0, x1, y1] = r;
        for (cx, cy, sx, sy) in [
            (x0, y0, 1.0, 1.0),
            (x1, y0, -1.0, 1.0),
            (x0, y1, 1.0, -1.0),
            (x1, y1, -1.0, -1.0),
        ] {
            self.poly(
                &[[cx + n * sx, cy], [cx, cy], [cx, cy + n * sy]],
                width,
                LINE,
                false,
            );
        }
    }

    /// A bar: its frame, and its share filled in `colour`.
    fn bar(&mut self, r: [f32; 4], share: f32, colour: Colour) {
        self.frame(r, 1.2, 1.5, DIM);
        let share = share.clamp(0.0, 1.0);
        if share > 0.0 {
            self.fill(
                [
                    r[0] + 2.0,
                    r[1] + 2.0,
                    r[0] + 2.0 + (r[2] - r[0] - 4.0) * share,
                    r[3] - 2.0,
                ],
                1.0,
                colour,
            );
        }
    }
}

fn pen<'p, 'a>(c: &'p mut Canvas<'a>, width: f32, dim: bool) -> Pen<'p, 'a> {
    let u = c.size.0 as f32 / width;
    let (w, h) = (c.size.0 as f32, c.size.1 as f32);
    c.fill_rect([0.0, 0.0, w, h], 0.0, BACK);
    Pen {
        c,
        u,
        dim,
        down: 0.0,
    }
}

/// The section boxes of a Mech's schematic (the MFD mock's), seen from
/// behind: its left on the left, in `HudState::sections`' order, each
/// `[x0, y0, x1, y1]` of a unit tall figure about its middle.
const SCHEMATIC: [[f32; 4]; SECTIONS] = [
    [-0.12, 0.0, 0.12, 0.13],
    [-0.42, 0.17, -0.2, 0.5],
    [-0.18, 0.15, 0.18, 0.55],
    [0.2, 0.17, 0.42, 0.5],
    [-0.6, 0.15, -0.44, 0.7],
    [0.44, 0.15, 0.6, 0.7],
    [-0.26, 0.58, -0.04, 1.0],
    [0.04, 0.58, 0.26, 1.0],
];

/// A Mech's front schematic, each section filled by its armour, `marked`
/// edged white; a lost section an outline.
fn schematic(
    p: &mut Pen<'_, '_>,
    x: f32,
    y: f32,
    s: f32,
    armour: &[i32; SECTIONS],
    marked: Option<usize>,
) {
    for (k, b) in SCHEMATIC.iter().enumerate() {
        let r = [x + b[0] * s, y + b[1] * s, x + b[2] * s, y + b[3] * s];
        let v = armour[k] as f32 / 200.0;
        if v <= 0.0 {
            p.frame(r, 1.2, 1.0, DIM);
            continue;
        }
        let colour = armour_colour(v);
        p.fill(r, 1.5, shade(colour, 0.22 + 0.4 * v));
        p.frame(r, 1.4, 1.5, colour);
        if marked == Some(k) {
            p.frame(
                [r[0] - 3.0, r[1] - 3.0, r[2] + 3.0, r[3] + 3.0],
                1.5,
                2.0,
                WHITE,
            );
        }
    }
}

/// The heat bars along a wing's top (the owner: "a pair of thin bars along
/// the tops of each of the stepped wings"), filling from the band's outer
/// end toward the large MFD, ticked at 50% and 75%.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeatBars {
    share: i32,
    colour: Colour,
    /// Shown this frame: off on a critical flash's dark half.
    shown: bool,
}

fn heat_bars_view(r: &Readings, look: Look) -> HeatBars {
    let share = heat_share(r.hud.heat);
    let critical = heat_critical(r.hud.heat);
    HeatBars {
        share: q(share),
        colour: if critical {
            RED
        } else {
            heat_colour(share, look)
        },
        shown: !critical || blink_of(r),
    }
}

fn heat_bars(p: &mut Pen<'_, '_>, w: f32, left: bool, bars: HeatBars, thin: bool) {
    let [y0, y1] = if thin { [12.0, 18.0] } else { [9.0, 19.0] };
    p.frame([14.0, y0, w - 14.0, y1], 1.0, 1.0, shade(DIM, 0.9));
    if bars.shown {
        let span = (w - 32.0) * bars.share as f32 / 200.0;
        let r = if left {
            [16.0, y0 + 1.5, 16.0 + span, y1 - 1.5]
        } else {
            [w - 16.0 - span, y0 + 1.5, w - 16.0, y1 - 1.5]
        };
        p.fill(r, 1.0, bars.colour);
    }
    for t in [0.5, 0.75] {
        let x = if left {
            16.0 + (w - 32.0) * t
        } else {
            w - 16.0 - (w - 32.0) * t
        };
        p.line([x, y0 - 3.0], [x, y1 + 3.0], 1.0, shade(INK, 0.5));
    }
}

/// The jets' indicator in `r`: its word over its fuel.
fn jets_badge(p: &mut Pen<'_, '_>, r: [f32; 4], jets: Jets, fuel: i32, blink: bool) {
    let (colour, words) = match jets {
        Jets::Off => return,
        Jets::Firing => (GREEN, "JETS"),
        Jets::Low => (AMBER, "JETS LOW"),
        Jets::Spent => (RED, "JETS DRY"),
    };
    let on = blink || jets != Jets::Low;
    p.fill(r, 4.0, shade(colour, if on { 0.24 } else { 0.08 }));
    p.frame(r, 2.4, 4.0, shade(colour, if on { 1.0 } else { 0.45 }));
    p.text(
        [r[0] + 12.0, r[3] - 18.0],
        23.0,
        words,
        if on { WHITE } else { shade(colour, 0.6) },
        Align::Left,
    );
    let fb = [r[0] + 12.0, r[3] - 12.0, r[2] - 12.0, r[3] - 6.0];
    p.fill(fb, 1.0, BACK);
    if fuel > 0 {
        p.fill(
            [
                fb[0],
                fb[1],
                fb[0] + (fb[2] - fb[0]) * fuel as f32 / 200.0,
                fb[3],
            ],
            1.0,
            if on { colour } else { shade(colour, 0.5) },
        );
    }
}

// --------------------------------------------------------- the large MFD

/// **A contact on the map**: where (the map's pixels from its own Mech),
/// hostile, its name.
#[derive(Debug, Clone, PartialEq)]
struct Mark {
    at: [i32; 2],
    hostile: bool,
    target: bool,
    name: String,
}

/// **The moment's call-out** (the owner's brief: the overlay "draws
/// attention to the most important details from moment to moment"): the
/// own Mech's breached section first, then the target's weakest when it is
/// nearly through, then the target destroyed.
#[derive(Debug, Clone, PartialEq)]
pub struct CallOut {
    head: String,
    line: String,
    colour: Colour,
    /// The target's section it points at.
    points_at: Option<usize>,
}

fn call_out(r: &Readings) -> Option<CallOut> {
    let hud = &r.hud;
    // A section breached and still standing: a lost one (no structure
    // left) is the damage page's, not the moment's (the first self-test
    // held a lost arm over every other item).
    if let Some(k) = (0..SECTIONS).find(|&k| {
        hud.sections[k].armour <= 0.0
            && hud.sections[k].internal > 0.0
            && hud.sections[k].internal < 1.0
    }) {
        return Some(CallOut {
            head: format!("OWN {} BREACHED", SECTION_LONG[k]),
            line: format!(
                "STRUCTURE {}%",
                (hud.sections[k].internal * 100.0).round() as i32
            ),
            colour: RED,
            points_at: None,
        });
    }
    let target = hud.target.as_ref()?;
    if target.destroyed {
        return Some(CallOut {
            head: format!("{} DESTROYED", text_of(&target.name)),
            line: "NEXT TARGET: T".to_owned(),
            colour: GREEN,
            points_at: None,
        });
    }
    let sections = target.sections?;
    let (k, weakest) = sections
        .iter()
        .enumerate()
        .filter(|(_, s)| s.internal > 0.0)
        .map(|(k, s)| (k, s.armour))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    (weakest < 0.25).then(|| {
        let aim = hud
            .weapons
            .iter()
            .find(|w| w.selected)
            .map(|w| {
                format!(
                    "AIM: {} {}",
                    crate::cockpit_instruments::weapon_label(&w.name),
                    if w.ready { "READY" } else { "RECYCLING" }
                )
            })
            .unwrap_or_else(|| "AIM FOR IT".to_owned());
        CallOut {
            head: format!("{}  {}%", SECTION_LONG[k], (weakest * 100.0).round() as i32),
            line: aim,
            colour: AMBER,
            points_at: Some(k),
        }
    })
}

/// A weapon on the MFD's foot and the WPN page.
#[derive(Debug, Clone, PartialEq)]
struct Gun {
    name: String,
    ready: bool,
    spent: i32,
    rounds: Option<i32>,
    destroyed: bool,
    guided: bool,
}

fn guns(hud: &HudState) -> Vec<Gun> {
    hud.weapons
        .iter()
        .filter(|w| w.present)
        .map(|w| Gun {
            name: crate::cockpit_instruments::weapon_label(&w.name),
            ready: w.ready,
            spent: if w.ready { 200 } else { q(w.recycle_spent) },
            rounds: w.rounds,
            destroyed: w.destroyed,
            guided: guided(&w.name),
        })
        .collect()
}

/// **What a B card shows**, wherever it stands (in its MFD corner, or on
/// its way to its wing): the own Mech's name, sections, heat and armour; or
/// the target's name, range and sections, the mission's lines without one.
#[derive(Debug, Clone, PartialEq)]
enum Face {
    Own {
        name: String,
        sections: [i32; SECTIONS],
        heat: i32,
        heat_colour: Colour,
        armour: i32,
    },
    Target {
        target: Option<TargetLine>,
        mission: Vec<(String, Colour)>,
    },
}

/// The target's name, its range and relation, its sections' armour.
type TargetLine = (String, String, Option<[i32; SECTIONS]>);

fn own_name(r: &Readings, mechs: &Mechs<'_>) -> String {
    mechs.own.as_ref().map_or_else(
        || text_of(&r.hud.player_chassis),
        |c| c.short_label().to_ascii_uppercase(),
    )
}

/// **The own Mech's sections as its figure shows them**, each by the worse of
/// its armour and its structure (`enhanced_hud::own_figure`): its card's boxes,
/// and the DMG page's with the per cent beside each, so the two agree.
fn own_condition(hud: &HudState) -> [i32; SECTIONS] {
    crate::enhanced_hud::own_figure(&hud.sections).map(|s| q(s.armour))
}

/// The own Mech's card.
fn own_face(r: &Readings, mechs: &Mechs<'_>, look: Look) -> Face {
    let hud = &r.hud;
    Face::Own {
        name: own_name(r, mechs),
        sections: own_condition(hud),
        heat: q(heat_share(hud.heat)),
        heat_colour: heat_colour(heat_share(hud.heat), look),
        armour: q(hud.sections.iter().map(|s| s.armour).sum::<f32>() / SECTIONS as f32),
    }
}

/// The target's card.
fn target_face(r: &Readings) -> Face {
    let hud = &r.hud;
    Face::Target {
        target: hud.target.as_ref().map(|t| {
            let relation = match t.relation {
                Relation::Enemy => "ENEMY",
                Relation::Friendly => "FRIENDLY",
                Relation::Neutral => "NEUTRAL",
            };
            (
                text_of(&t.name),
                format!(
                    "RNG {} M   {}",
                    (t.distance_units / 100.0).round() as i32,
                    relation
                ),
                t.sections.map(|s| s.map(|s| q(s.armour))),
            )
        }),
        mission: objective_rows(hud),
    }
}

/// **The band's map** (the large MFD's, carried on across the wings, the
/// owner, 2026-11-01): the torso's twist, the reach, the contacts, nav
/// points and incoming missiles in the torso's frame
/// (`enhanced_hud::torso_frame`), as the Inner Sphere's radar has them,
/// and the ground under it.
#[derive(Debug, Clone, PartialEq)]
struct BandMap {
    /// The torso's twist on the legs, whole degrees, positive to the left:
    /// the map stands up on the torso, so the legs point this far clockwise
    /// of its up.
    twist: i32,
    reach_m: i32,
    marks: Vec<Mark>,
    navs: Vec<Mark>,
    incoming: Vec<[i32; 2]>,
    /// The ground under the map, for its contours ([`MapGround`]).
    ground: Option<MapGround>,
    /// It spans the band (B's TAC and the MAP page), else A's middle column
    /// alone.
    wide: bool,
}

/// The map's own Mech, at the foot's middle of the large MFD.
const MAP_CENTRE: [f32; 2] = [MFD_W / 2.0, MFD_H - 86.0];

/// **Where a map stands on its page** ([`map`]), the page's units: its own
/// Mech's place, its reach's `radius` from it, the page's `top` and `foot`
/// (the grid's rows between them; a contact or nav point is drawn 6 under
/// the top and `keep` over the foot), and how far the view's cone runs.
/// The band's is [`BAND_MAP`], as the map was drawn before the brow had one
/// ([`BROW_TAC`]): a contact's place, made in the band's reach
/// ([`MAP_RADIUS`]), is scaled by `radius` over that, by exactly one on the
/// band.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MapPlace {
    centre: [f32; 2],
    radius: f32,
    top: f32,
    foot: f32,
    keep: f32,
    cone: f32,
}

const BAND_MAP: MapPlace = MapPlace {
    centre: MAP_CENTRE,
    radius: MAP_RADIUS,
    top: 0.0,
    foot: MFD_H,
    keep: 40.0,
    cone: 372.0,
};

/// **Whether the band's map spans the band**: the MAP page and B's TAC
/// cover the large MFD, so its wings carry it on; A's is its middle column.
fn map_wide(page: Page, layout: MfdLayout) -> bool {
    page == Page::Map || cards(layout).is_some()
}

/// The band's map from the readings.
fn band_map(r: &Readings, wide: bool) -> BandMap {
    let hud = &r.hud;
    // **The map stands up on the torso** (the owner, 2026-11-01: "the whole
    // radar/map view should rotate with the player's torso rotation", as
    // the Catapult's and the Commando's radars do): the contacts and nav
    // points turned by the twist, the incoming missiles the same way.
    let turned = crate::enhanced_hud::torso_frame(hud);
    let (sin, cos) = hud.torso_twist_degrees.to_radians().sin_cos();
    let torso = |east: f32, north: f32| (east * cos + north * sin, north * cos - east * sin);
    let reach = (hud.radar_range / 2.0).max(1.0);
    let place = |east: f32, north: f32| {
        [
            (east / reach * MAP_RADIUS).round() as i32,
            (-north / reach * MAP_RADIUS).round() as i32,
        ]
    };
    let marks = turned
        .contacts
        .iter()
        .flatten()
        .map(|c| Mark {
            at: place(c.east, c.north),
            hostile: c.relation == Relation::Enemy,
            target: c.is_target,
            name: if c.is_target {
                "T".to_owned()
            } else {
                String::new()
            },
        })
        .collect();
    let navs = turned
        .nav_points
        .iter()
        .flatten()
        .filter(|n| !n.reached)
        .map(|n| Mark {
            at: place(n.east, n.north),
            hostile: false,
            target: n.is_target,
            name: format!(
                "{}  {:.1} KM",
                text_of(&n.name),
                n.east.hypot(n.north) / 100_000.0
            ),
        })
        .collect();
    let mut incoming: Vec<_> = hud
        .incoming
        .iter()
        .flatten()
        .map(|m| {
            let (east, north) = torso(m.east, m.north);
            [east.round() as i32, north.round() as i32]
        })
        .collect();
    incoming.truncate(8);
    BandMap {
        twist: hud.torso_twist_degrees.round() as i32,
        reach_m: (reach / 100.0).round() as i32,
        marks,
        navs,
        incoming,
        ground: r.ground.clone().map(|ground| MapGround {
            ground,
            twist: hud.torso_twist_degrees,
            reach,
        }),
        wide,
    }
}

/// **The large MFD's view** (`SCREEN_dash_centre`): its page, the own
/// Mech's column, the map, the target's column or the mission's, the
/// weapons along the foot, the alerts at its top.
#[derive(Debug, Clone, PartialEq)]
pub struct MfdView {
    page: Shown,
    dim: bool,
    /// The own Mech's card, then the target's ([`Face`]); A's columns draw
    /// from them too.
    faces: [Face; 2],
    /// Each card's way to its wing ([`Passage`]).
    ways: [Passage; 2],
    speed: i32,
    top_speed: i32,
    heading: i32,
    map: BandMap,
    call: Option<CallOut>,
    clock: i32,
    lance: Vec<(String, String, Colour)>,
    guns: Vec<Gun>,
    lock: LockShow,
    incoming_m: i32,
    shutdown: Option<i32>,
    jets: Option<(Jets, i32)>,
    blink: bool,
    /// The own Mech's and the target's 3D models stand in their cards or
    /// columns (`cockpit_instruments::clan_models`): the flat schematic is
    /// not drawn under one.
    models: [bool; 2],
    layout: MfdLayout,
}

/// **The ground under the band's map** (the owner, 2026-11-01: the
/// topographic map, as the Inner Sphere's radar page has it): the readings'
/// ground and the torso's twist on it, the twist exact so the contours turn
/// with the contacts. Keyed by where the player stands, which way the legs
/// point and which heights, not by the heights themselves.
#[derive(Clone)]
struct MapGround {
    ground: crate::topography::Ground,
    twist: f32,
    /// The map's reach, world units: [`MAP_RADIUS`] pixels from its own Mech.
    reach: f32,
}

impl MapGround {
    fn id(&self) -> (usize, [u32; 2], [u32; 2], u32, u32) {
        (
            std::sync::Arc::as_ptr(&self.ground.heights) as usize,
            self.ground.at.map(f32::to_bits),
            self.ground.forward.map(f32::to_bits),
            self.twist.to_bits(),
            self.reach.to_bits(),
        )
    }
}

impl PartialEq for MapGround {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl std::fmt::Debug for MapGround {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MapGround{:?}", self.id())
    }
}

/// The map's radius, the mock's pixels, and its own Mech's place.
const MAP_RADIUS: f32 = 345.0;
/// **The map's contours** ([`map_contours`]): the band's blue, the minor
/// lines dim and every fifth level stronger; the grid they are traced
/// through, one sample every this many of the MFD's pixels.
const CONTOUR: Colour = [60, 160, 255, 40];
const CONTOUR_STRONG: Colour = [60, 160, 255, 90];
const CONTOUR_MAJOR: i32 = 5;
const CONTOUR_STEP: f32 = 8.0;
/// The legs' dashed bearing's ink: soft.
const LEGS: Colour = [60, 160, 255, 120];
const MFD_W: f32 = 1024.0;
const MFD_H: f32 = 438.0;
const COLUMN: f32 = 280.0;

/// **Where the TAC page's 3D models stand** (the dash's E5 models, as the
/// Catapult's and the Commando's target and status pages carry them; the
/// owner, 2026-11-01): the own Mech's in its column, between its name and
/// its rows, and the target's in its, between its range and the call-out.
/// `[x, y, width, height]` in the MFD's own pixels.
const OWN_DOLL: [f32; 4] = [14.0, 44.0, COLUMN - 28.0, 192.0];
const TARGET_DOLL: [f32; 4] = [MFD_W - COLUMN + 14.0, 64.0, COLUMN - 28.0, 240.0];
/// **The TAC page's arrangement**: A, the three columns (the owner's
/// `mfd-mock.png`), or B, the map across the whole display with the own
/// Mech and the target as cards over it, in three placings to judge side
/// by side (the owner, 2026-11-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MfdLayout {
    /// A: the own Mech's column, the map, the target's column.
    Columns,
    /// B1: the cards over the map's top corners (the first mock's B).
    CardsTop,
    /// B2: the cards over its bottom corners, behind the own Mech's
    /// flanks, where the map shows least that matters; the call-out over
    /// the target's card.
    CardsLow,
    /// B3: slim cards docked low, a small model beside the bars, the most
    /// map left.
    Strips,
}

/// The arrangement in force: [`Look::mfd_layout`], or
/// `MERCS_CLAN_MFD_LAYOUT=a|b1|b2|b3` for a review.
#[must_use]
pub fn mfd_layout() -> MfdLayout {
    match std::env::var("MERCS_CLAN_MFD_LAYOUT").ok().as_deref() {
        Some("a") => MfdLayout::Columns,
        Some("b1") => MfdLayout::CardsTop,
        Some("b2") => MfdLayout::CardsLow,
        Some("b3") => MfdLayout::Strips,
        _ => LOOK.mfd_layout,
    }
}

/// **Where B's pieces stand**, in the MFD's pixels: each card
/// `[x0, y0, x1, y1]`, each model's `[x, y, width, height]` inside its
/// card, the call-out `[x0, y0, x1, y1]`, the page's TACTICAL and HDG
/// words' x, and the weapons' foot between the cards.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cards {
    own: [f32; 4],
    own_doll: [f32; 4],
    target: [f32; 4],
    target_doll: [f32; 4],
    call: [f32; 4],
    titles: [f32; 2],
    foot: [f32; 2],
    /// The cards are strips: the model at the card's left, the words and
    /// bars beside it.
    slim: bool,
}

fn cards(layout: MfdLayout) -> Option<Cards> {
    Some(match layout {
        MfdLayout::Columns => return None,
        MfdLayout::CardsTop => Cards {
            own: [16.0, 16.0, 236.0, 262.0],
            own_doll: [24.0, 44.0, 204.0, 152.0],
            target: [788.0, 16.0, 1008.0, 262.0],
            target_doll: [796.0, 66.0, 204.0, 188.0],
            call: [740.0, 280.0, 1008.0, 356.0],
            titles: [252.0, 772.0],
            foot: [244.0, 780.0],
            slim: false,
        },
        MfdLayout::CardsLow => Cards {
            own: [16.0, 140.0, 236.0, 424.0],
            own_doll: [24.0, 168.0, 204.0, 176.0],
            target: [788.0, 140.0, 1008.0, 424.0],
            target_doll: [796.0, 188.0, 204.0, 228.0],
            call: [740.0, 54.0, 1008.0, 130.0],
            titles: [24.0, MFD_W - 24.0],
            foot: [244.0, 780.0],
            slim: false,
        },
        MfdLayout::Strips => Cards {
            own: [16.0, 316.0, 316.0, 424.0],
            own_doll: [22.0, 322.0, 96.0, 96.0],
            target: [708.0, 316.0, 1008.0, 424.0],
            target_doll: [714.0, 322.0, 96.0, 96.0],
            call: [708.0, 236.0, 1008.0, 306.0],
            titles: [24.0, MFD_W - 24.0],
            foot: [324.0, 700.0],
            slim: true,
        },
    })
}

fn lance_rows(hud: &HudState) -> Vec<(String, String, Colour)> {
    hud.lance
        .iter()
        .flatten()
        .map(|m| {
            let (order, colour) = if m.destroyed {
                ("DESTROYED", RED)
            } else {
                match m.order {
                    LanceOrder::Attack => ("ATTACK", AMBER),
                    LanceOrder::Formation => ("FORM ON ME", GREEN),
                    LanceOrder::Defend => ("DEFEND", BLUE),
                    LanceOrder::Disengage => ("DISENGAGE", INK),
                    LanceOrder::Shutdown => ("SHUT DOWN", DIM),
                    LanceOrder::None if m.engage_at_will => ("AT WILL", AMBER),
                    LanceOrder::None => ("STANDING BY", INK),
                }
            };
            (
                format!("LM{}  {}", m.point, text_of(&m.chassis)),
                order.to_owned(),
                colour,
            )
        })
        .collect()
}

fn objective_rows(hud: &HudState) -> Vec<(String, Colour)> {
    use mercs_render::hud::ObjectiveStatus;
    hud.objective_rows
        .iter()
        .flatten()
        .enumerate()
        .map(|(k, o)| {
            let colour = match o.status {
                ObjectiveStatus::Complete => GREEN,
                ObjectiveStatus::Failed => RED,
                _ => WHITE,
            };
            (format!("{}  {}", k + 1, text_of(&o.text)), colour)
        })
        .collect()
}

/// The torso's heading, whole degrees clockwise of north, as the MFD and
/// the brow's scope name it.
fn heading_of(hud: &HudState) -> i32 {
    (-(hud.heading_degrees + hud.torso_twist_degrees))
        .rem_euclid(360.0)
        .round() as i32
        % 360
}

/// The nearest incoming missile's distance, metres; nought with none.
fn incoming_m_of(hud: &HudState) -> i32 {
    hud.incoming
        .iter()
        .flatten()
        .map(|m| (m.distance / 100.0).round() as i32)
        .min()
        .unwrap_or(0)
}

/// **The shutdown's alert**, tenths of a second: the countdown flashing
/// while the Mech runs; once shut down, a steady SHUT DOWN (-1) rather than
/// a countdown held at nought (the self-tests' overheated Mech).
fn shutdown_show(hud: &HudState, blink: bool) -> Option<i32> {
    if hud.lifecycle == Lifecycle::Shutdown {
        Some(-1)
    } else {
        (hud.heat_warning == HeatWarning::Imminent && blink)
            .then(|| (hud.shutdown_in_s.unwrap_or(0.0) * 10.0).round() as i32)
    }
}

/// The MFD's view from the readings.
#[must_use]
pub fn mfd_view(r: &Readings, mechs: &Mechs<'_>, look: Look) -> MfdView {
    let hud = &r.hud;
    let pages = band_pages(r, look);
    let page = pages[1];
    let layout = mfd_layout();
    let blink = blink_of(r);
    let incoming_m = incoming_m_of(hud);
    MfdView {
        page,
        dim: r.dim,
        faces: [own_face(r, mechs, look), target_face(r)],
        ways: passages(r, &pages),
        speed: hud.speed_kph,
        top_speed: hud.top_speed_kph,
        heading: heading_of(hud),
        map: band_map(r, map_wide(page.page, layout)),
        call: call_out(r),
        clock: hud.mission_seconds,
        lance: lance_rows(hud),
        guns: guns(hud),
        lock: lock_show(r, blink),
        incoming_m,
        shutdown: shutdown_show(hud, blink),
        jets: (!look.jets_on_wing)
            .then(|| (jets(r), hud.jump_fuel.map_or(0, q)))
            .filter(|(j, _)| *j != Jets::Off),
        blink,
        models: crate::cockpit_instruments::clan_models(r, mechs),
        layout,
    }
}

/// **The large MFD** (the owner's brief and the mock, A: three columns).
pub fn mfd(c: &mut Canvas<'_>, v: &MfdView) {
    let mut p = pen(c, MFD_W, v.dim);
    let b = cards(v.layout).filter(|_| v.page.page != Page::Map);
    let (left, right) = if v.page.page == Page::Map || b.is_some() {
        (0.0, MFD_W)
    } else {
        (COLUMN, MFD_W - COLUMN)
    };
    // The map kept to its own column (the first self-test's view cone
    // crossed the own Mech's).
    p.c.push_clip([left * p.u, 0.0, right * p.u, MFD_H * p.u]);
    map(&mut p, &v.map, [left, 0.0, right, MFD_H], None, &BAND_MAP);
    p.c.pop_clip();
    if v.page.page == Page::Map {
        p.corners([8.0, 8.0, MFD_W - 8.0, MFD_H - 8.0], 18.0, 1.8);
        p.text([24.0, 30.0], 16.0, "MAP", INK, Align::Left);
    } else if let Some(g) = &b {
        p.corners([8.0, 8.0, MFD_W - 8.0, MFD_H - 8.0], 18.0, 1.8);
        p.text([g.titles[0], 30.0], 16.0, "TACTICAL", INK, Align::Left);
        // **The cards hand over to the wings** (the owner, 2026-11-01): a
        // card whose wing has it is gone from its corner; one on its way
        // slides out across the seam (or back), over the rest.
        for k in [0, 1].into_iter().filter(|&k| v.ways[k].settled()) {
            if !v.ways[k].gone() {
                let (card, doll) = on_its_way(g, k, 0.0);
                draw_card(&mut p, &v.faces[k], card, doll, g.slim, v.models[k]);
            }
        }
        if let Some(call) = &v.call {
            call_box(&mut p, g.call, call);
        }
        for k in [0, 1].into_iter().filter(|&k| !v.ways[k].settled()) {
            card_on_its_way(&mut p, &v.faces[k], g, k, v.ways[k], v.models[k]);
        }
    } else {
        for x in [left, right] {
            p.line([x, 22.0], [x, MFD_H - 22.0], 1.2, DIM);
        }
        for (a, b) in [(0.0, left), (left, right), (right, MFD_W)] {
            p.corners([a + 8.0, 8.0, b - 8.0, MFD_H - 8.0], 15.0, 1.8);
        }
        p.text([left + 14.0, 30.0], 16.0, "TACTICAL", INK, Align::Left);
        own_column(&mut p, v, left);
        other_column(&mut p, v, right);
    }
    let (heading_x, foot) = b
        .as_ref()
        .map_or((right - 14.0, [left + 4.0, right - 4.0]), |g| {
            (g.titles[1], g.foot)
        });
    p.text(
        [heading_x, 30.0],
        16.0,
        &format!("HDG {:03}", v.heading),
        INK,
        Align::Right,
    );
    page_marks(&mut p, [heading_x, 44.0], v.page);
    weapons_foot(&mut p, v, foot[0], foot[1]);
    // The alerts at the top: incoming missiles first, then the shutdown.
    let mut top = 6.0;
    if !v.map.incoming.is_empty() {
        let on = v.blink;
        let r = [MFD_W / 2.0 - 140.0, top, MFD_W / 2.0 + 140.0, top + 44.0];
        p.fill(r, 3.0, shade(RED, if on { 0.22 } else { 0.1 }));
        p.frame(r, 2.6, 3.0, if on { RED } else { shade(RED, 0.6) });
        p.text(
            [MFD_W / 2.0, top + 32.0],
            30.0,
            &format!("INCOMING  {}   {} M", v.map.incoming.len(), v.incoming_m),
            if on { WHITE } else { shade(RED, 0.9) },
            Align::Centre,
        );
        top += 50.0;
    }
    if let Some(tenths) = v.shutdown {
        let r = [MFD_W / 2.0 - 140.0, top, MFD_W / 2.0 + 140.0, top + 40.0];
        p.fill(r, 3.0, shade(RED, 0.2));
        p.frame(r, 2.6, 3.0, RED);
        p.text(
            [MFD_W / 2.0, top + 30.0],
            28.0,
            &if tenths < 0 {
                "SHUT DOWN".to_owned()
            } else {
                format!("SHUTDOWN  {}.{}", tenths / 10, tenths % 10)
            },
            WHITE,
            Align::Centre,
        );
    }
}

/// **A card on its way** to its wing or back, in the band's frame (the
/// pen's unit the MFD's pixel): its frame and words fading as it lands
/// ([`chrome`]); its model is the instruments' ([`band_dolls`]).
fn card_on_its_way(
    p: &mut Pen<'_, '_>,
    face: &Face,
    g: &Cards,
    which: usize,
    way: Passage,
    modelled: bool,
) {
    let (card, doll) = on_its_way(g, which, way.share());
    let mark = p.c.mark();
    draw_card(p, face, card, doll, g.slim, modelled);
    let k = chrome(way.eased());
    if k < 1.0 {
        p.c.fade_since(mark, k);
    }
}

/// A B card's veil and frame, over the map ([`VEIL`]: the map shows
/// through it at half its strength).
fn card(p: &mut Pen<'_, '_>, r: [f32; 4]) {
    p.fill(r, 3.0, VEIL);
    p.frame(r, 1.4, 3.0, shade(LINE, 0.8));
}

/// A B card's heat and armour bars from `y` down, between `x0` and `x1`.
fn card_rows(p: &mut Pen<'_, '_>, heat: (i32, Colour), armour: i32, x0: f32, x1: f32, y: f32) {
    let rows = [
        (
            "HEAT",
            format!("{}%", heat.0 / 2),
            heat.0 as f32 / 200.0,
            heat.1,
        ),
        (
            "ARMOUR",
            format!("{}%", armour / 2),
            armour as f32 / 200.0,
            BLUE,
        ),
    ];
    for (i, (label, value, share, colour)) in rows.into_iter().enumerate() {
        let y = y + i as f32 * 26.0;
        p.text([x0, y + 12.0], 12.0, label, INK, Align::Left);
        p.bar([x0 + 58.0, y + 2.0, x1 - 40.0, y + 14.0], share, colour);
        p.text([x1, y + 13.0], 13.0, &value, WHITE, Align::Right);
    }
}

/// **A B card** at `r`, its model's rectangle `doll` (the flat schematic
/// there where it has no 3D model): the own Mech's name, heat and armour;
/// or the target's name and range over its model, or with no target the
/// mission's first lines.
fn draw_card(
    p: &mut Pen<'_, '_>,
    face: &Face,
    r: [f32; 4],
    doll: [f32; 4],
    slim: bool,
    modelled: bool,
) {
    card(p, r);
    let [dx, dy, dw, dh] = doll;
    let x = if slim { dx + dw + 10.0 } else { r[0] + 10.0 };
    let room = r[2] - x - 10.0;
    match face {
        Face::Own {
            name,
            sections,
            heat,
            heat_colour,
            armour,
        } => {
            p.fitted([x, r[1] + 22.0], 16.0, name, room, WHITE, Align::Left);
            if !modelled {
                schematic(p, dx + dw / 2.0, dy, dh, sections, None);
            }
            let top = if slim { r[1] + 48.0 } else { dy + dh + 14.0 };
            card_rows(p, (*heat, *heat_colour), *armour, x, r[2] - 10.0, top);
        }
        Face::Target { target, mission } => {
            if let Some((name, range, sections)) = target {
                p.fitted([x, r[1] + 22.0], 16.0, name, room, WHITE, Align::Left);
                p.fitted([x, r[1] + 40.0], 12.0, range, room, INK, Align::Left);
                if let Some(sections) = sections.as_ref().filter(|_| !modelled) {
                    schematic(p, dx + dw / 2.0, dy, dh, sections, None);
                }
            } else {
                p.text(
                    [x, r[1] + 22.0],
                    16.0,
                    "NO TARGET",
                    shade(INK, 0.6),
                    Align::Left,
                );
                let lines = if slim { 2 } else { 5 };
                for (i, (line, colour)) in mission.iter().take(lines).enumerate() {
                    let y = r[1] + 50.0 + i as f32 * 20.0;
                    p.fitted([x, y], 12.0, line, room, *colour, Align::Left);
                }
            }
        }
    }
}

/// The moment's call-out in its box `r`, its head sized to the box.
fn call_box(p: &mut Pen<'_, '_>, r: [f32; 4], call: &CallOut) {
    let h = r[3] - r[1];
    let room = r[2] - r[0] - 24.0;
    p.fill(r, 2.0, shade(call.colour, 0.14));
    p.frame(r, 2.6, 2.0, call.colour);
    p.fitted(
        [r[0] + 12.0, r[1] + h * 0.46],
        (h * 0.32).min(26.0),
        &call.head,
        room,
        call.colour,
        Align::Left,
    );
    p.fitted(
        [r[0] + 12.0, r[1] + h * 0.8],
        14.0,
        &call.line,
        room,
        WHITE,
        Align::Left,
    );
}

fn page_marks(p: &mut Pen<'_, '_>, at: [f32; 2], page: Shown) {
    for i in 0..page.of {
        let x = at[0] - (page.of - 1 - i) as f32 * 12.0;
        let on = i == page.at;
        let r = [x - 3.5, at[1] - 3.5, x + 3.5, at[1] + 3.5];
        if on {
            p.fill(r, 3.5, if page.pinned { BLUE } else { shade(BLUE, 0.6) });
        } else {
            p.frame(r, 1.0, 3.5, DIM);
        }
    }
}

/// **The farthest the band's map shows from its own Mech**, the MFD's
/// pixels: the farthest corner of the band's three screens as they show
/// ([`SHOWN`]). The three screens ask for one map with it.
fn band_shown() -> f32 {
    SHOWN
        .iter()
        .flat_map(|r| [[r[0], r[1]], [r[2], r[1]], [r[0], r[3]], [r[2], r[3]]])
        .map(|c| (c[0] - MAP_CENTRE[0]).hypot(c[1] - MAP_CENTRE[1]))
        .fold(0.0, f32::max)
}

/// **The band's map** over `field` (`[x0, y0, x1, y1]`, the band's frame:
/// the MFD's pixels), its own Mech at the MFD's foot's middle, standing up
/// on the torso: the ground's contours under it all ([`map_contours`]), the
/// grid, the range's arcs, the view cone straight up, the legs' bearing
/// dashed, the nav points, the contacts, and each incoming missile's
/// chevron. On a wing (`band`: the pen in the band's frame, on the plane
/// [`in_band`] hands it) the same map carried on, its grid and marks
/// meeting the MFD's at the seam.
fn map(
    p: &mut Pen<'_, '_>,
    m: &BandMap,
    field: [f32; 4],
    band: Option<&(crate::radar_map::Frame, Panel)>,
    place: &MapPlace,
) {
    let [mx, my] = place.centre;
    if let Some(ground) = &m.ground {
        let shown = if m.wide {
            band_shown()
        } else {
            [field[0], field[2]]
                .into_iter()
                .flat_map(|x| [field[1], field[3]].map(|y| (x - mx).hypot(y - my)))
                .fold(0.0f32, f32::max)
        };
        map_contours(p, ground, field, shown, band, place);
    }
    // The grid on the band's: from the MFD's left edge, so it meets at the
    // seams (A's from its column's).
    let origin = if m.wide { 0.0 } else { field[0] };
    let mut x = origin + ((field[0] - origin) / 37.0).ceil() * 37.0;
    while x < field[2] {
        p.line([x, place.top], [x, place.foot], 0.6, FAINT);
        x += 37.0;
    }
    let mut y = place.top;
    while y < place.foot {
        p.line([field[0], y], [field[2], y], 0.6, FAINT);
        y += 37.0;
    }
    let tau = std::f32::consts::TAU;
    for k in 1..=3 {
        let radius = place.radius * k as f32 / 3.0;
        p.arc(
            [mx, my],
            radius,
            1.2,
            -tau * 70.0 / 360.0,
            tau * 140.0 / 360.0,
            DIM,
        );
        let a = (-62.0f32).to_radians();
        p.text(
            [mx + radius * a.cos() + 4.0, my + radius * a.sin() + 12.0],
            11.5,
            &format!("{}", m.reach_m * k / 3),
            DIM,
            Align::Left,
        );
    }
    // The torso's view cone, straight up: the map stands on the torso.
    for side in [-1.0f32, 1.0] {
        let a = side * 0.535;
        p.line(
            [mx, my],
            [mx + place.cone * a.sin(), my - place.cone * a.cos()],
            1.3,
            shade(LINE, 0.6),
        );
    }
    // **The legs' bearing** (the Inner Sphere radar's `legs_mark`): dashed
    // out from the own Mech, the twist clockwise of up, an arrowhead at its
    // end; the own Mech's arrow turned to them, as that radar turns its.
    let legs = (m.twist as f32).to_radians();
    let (ux, uy) = (legs.sin(), -legs.cos());
    let along = |d: f32| [mx + ux * d, my + uy * d];
    let (from, to) = (24.0, place.radius * 0.8);
    let mut at = from;
    while at < to - 2.0 {
        let end = (at + 7.0).min(to);
        p.line(along(at), along(end), 1.5, LEGS);
        at = end + 5.0;
    }
    let tip = along(to);
    for side in [-1.0f32, 1.0] {
        let back = legs + std::f32::consts::PI + side * 30f32.to_radians();
        p.line(
            tip,
            [tip[0] + 9.0 * back.sin(), tip[1] - 9.0 * back.cos()],
            1.5,
            LEGS,
        );
    }
    let turn = |dx: f32, dy: f32| {
        let (sin, cos) = legs.sin_cos();
        [mx + dx * cos - dy * sin, my + dx * sin + dy * cos]
    };
    let (nose, left, right, waist) = (
        turn(0.0, -18.0),
        turn(-13.0, 13.0),
        turn(13.0, 13.0),
        turn(0.0, 6.0),
    );
    p.triangle(nose, left, waist, WHITE);
    p.triangle(nose, waist, right, WHITE);
    // A contact or nav point anywhere on the band's map (each screen drawing
    // what of it falls on its own); A's within its column.
    let (lo, hi) = if m.wide {
        (BAND[0][0], BAND[2][2])
    } else {
        (field[0], field[2])
    };
    let zoom = place.radius / MAP_RADIUS;
    let inside = |at: [i32; 2]| {
        let (x, y) = (mx + at[0] as f32 * zoom, my + at[1] as f32 * zoom);
        (x > lo + 6.0 && x < hi - 6.0 && y > place.top + 6.0 && y < place.foot - place.keep)
            .then_some((x, y))
    };
    for nav in &m.navs {
        if let Some((x, y)) = inside(nav.at) {
            p.poly(
                &[[x, y - 8.0], [x + 8.0, y], [x, y + 8.0], [x - 8.0, y]],
                1.6,
                INK,
                true,
            );
            p.text([x + 14.0, y + 5.0], 13.0, &nav.name, INK, Align::Left);
        }
    }
    for mark in &m.marks {
        let Some((x, y)) = inside(mark.at) else {
            continue;
        };
        let colour = if mark.hostile { RED } else { BLUE };
        p.poly(
            &[[x, y - 9.0], [x - 8.0, y + 7.0], [x + 8.0, y + 7.0]],
            2.0,
            colour,
            true,
        );
        if mark.target {
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                p.poly(
                    &[
                        [x + 10.0 * sx, y + 18.0 * sy],
                        [x + 18.0 * sx, y + 18.0 * sy],
                        [x + 18.0 * sx, y + 10.0 * sy],
                    ],
                    2.2,
                    AMBER,
                    false,
                );
            }
        }
    }
    // Each incoming missile's bearing, a chevron round the own arrow.
    for missile in &m.incoming {
        let a = (missile[0] as f32).atan2(missile[1] as f32);
        let (ux, uy) = (a.sin(), -a.cos());
        let (cx, cy) = (mx + 42.0 * ux, my + 42.0 * uy);
        let (px, py) = (-uy, ux);
        p.triangle(
            [cx + ux * 10.0, cy + uy * 10.0],
            [cx + px * 8.0, cy + py * 8.0],
            [cx - px * 8.0, cy - py * 8.0],
            RED,
        );
    }
}

/// **The ground's contours under the band's map** (the owner, 2026-11-01:
/// "the topographical map ... as we have it on the other map MFD design"),
/// the Inner Sphere radar's (`enhanced_hud::ground_contours`) in the band's
/// blue, dim lines and every fifth stronger, standing up on the torso as
/// the map does; no pulse. Drawn once into the world-fixed map and moved
/// where the device draws maps (`crate::radar_map`: on the Timber Wolf no
/// other screen draws it), else, or until it is ready, traced as lines.
/// `field` and `shown` in the band's frame (the MFD's pixels): every screen
/// of the band asks for the one map, its look in the MFD's pixels, a wing's
/// canvas being `band`'s frame of it.
fn map_contours(
    p: &mut Pen<'_, '_>,
    ground: &MapGround,
    field: [f32; 4],
    shown: f32,
    band: Option<&(crate::radar_map::Frame, Panel)>,
    place: &MapPlace,
) {
    let u = p.u;
    let look = crate::radar_map::Look {
        centre: place.centre.map(|x| x * u),
        shown: shown * u,
        per_pixel: ground.reach / (place.radius * u),
        twist: ground.twist,
        step: CONTOUR_STEP * u,
        width: 1.2 * u,
        major: CONTOUR_MAJOR,
        minor_colour: p.ink(CONTOUR),
        major_colour: p.ink(CONTOUR_STRONG),
        pulse_alpha: CONTOUR[3],
        pulse_reach: 1.0,
    };
    let Some((frame, panel)) = band else {
        let field = field.map(|x| x * u);
        if p.c.maps
            && crate::radar_map::on()
            && crate::radar_map::draw(p.c, field, &ground.ground, None, &look)
        {
            return;
        }
        p.c.push_clip(field);
        crate::radar_map::lines(p.c, field, &ground.ground, None, &look);
        p.c.pop_clip();
        return;
    };
    // On a wing: its canvas's share of the field, drawn on the canvas's own
    // plane (the map's panel takes the band's frame on), then back.
    let (w, h) = (p.c.size.0 as f32, p.c.size.1 as f32);
    let at = |x: f32, y: f32| {
        [
            (frame[0] * f64::from(x) + frame[2]) as f32,
            (frame[4] * f64::from(y) + frame[5]) as f32,
        ]
    };
    let [x0, y0] = at(field[0], field[1]);
    let [x1, y1] = at(field[2], field[3]);
    let field = [x0.max(0.0), y0.max(0.0), x1.min(w), y1.min(h)];
    p.c.flat();
    let drawn = p.c.maps
        && crate::radar_map::on()
        && crate::radar_map::draw_in(p.c, field, &ground.ground, None, &look, Some(*frame));
    if !drawn {
        p.c.push_clip(field);
        crate::radar_map::lines_in(p.c, field, &ground.ground, None, &look, Some(*frame));
        p.c.pop_clip();
    }
    p.c.enter(*panel);
}

fn own_column(p: &mut Pen<'_, '_>, v: &MfdView, x1: f32) {
    let Face::Own {
        name,
        sections,
        heat,
        heat_colour,
        armour,
    } = &v.faces[0]
    else {
        return;
    };
    let (heat, heat_colour, armour) = (*heat, *heat_colour, *armour);
    p.fitted([14.0, 32.0], 19.0, name, x1 - 28.0, WHITE, Align::Left);
    if !v.models[0] {
        schematic(p, x1 / 2.0, 52.0, 208.0, sections, None);
    }
    let speed_share = if v.top_speed > 0 {
        v.speed.abs() as f32 / v.top_speed as f32
    } else {
        0.0
    };
    let rows = [
        (
            "HEAT",
            format!("{}%", heat / 2),
            heat as f32 / 200.0,
            heat_colour,
        ),
        (
            "ARMOUR",
            format!("{}%", armour / 2),
            armour as f32 / 200.0,
            BLUE,
        ),
        (
            "SPEED",
            format!("{}", v.speed),
            speed_share,
            if v.speed < 0 { AMBER } else { BLUE },
        ),
    ];
    for (i, (label, value, share, colour)) in rows.into_iter().enumerate() {
        let y = 288.0 + i as f32 * 34.0;
        p.text([16.0, y + 16.0], 14.0, label, INK, Align::Left);
        p.bar([88.0, y + 4.0, x1 - 54.0, y + 18.0], share, colour);
        p.text([x1 - 14.0, y + 17.0], 15.0, &value, WHITE, Align::Right);
    }
    if let Some((jets, fuel)) = v.jets {
        jets_badge(p, [88.0, 240.0, 266.0, 284.0], jets, fuel, v.blink);
    }
}

fn other_column(p: &mut Pen<'_, '_>, v: &MfdView, x0: f32) {
    let room = MFD_W - x0 - 28.0;
    let Face::Target { target, mission } = &v.faces[1] else {
        return;
    };
    if let Some((name, range, sections)) = target {
        p.fitted([x0 + 14.0, 32.0], 19.0, name, room, WHITE, Align::Left);
        p.text([x0 + 15.0, 54.0], 14.0, range, INK, Align::Left);
        let mid = (x0 + MFD_W) / 2.0;
        // Under the 3D model the call-out names its section and points at
        // no box: the model turns, and its sections with it.
        let points = v
            .call
            .as_ref()
            .and_then(|c| c.points_at)
            .filter(|_| !v.models[1]);
        if let Some(sections) = sections.as_ref().filter(|_| !v.models[1]) {
            schematic(p, mid, 68.0, 200.0, sections, points);
        }
        if let Some(call) = &v.call {
            let r = [x0 + 18.0, 312.0, MFD_W - 16.0, 400.0];
            p.fill(r, 2.0, shade(call.colour, 0.14));
            p.frame(r, 2.6, 2.0, call.colour);
            p.fitted(
                [r[0] + 12.0, r[1] + 36.0],
                26.0,
                &call.head,
                r[2] - r[0] - 24.0,
                call.colour,
                Align::Left,
            );
            p.fitted(
                [r[0] + 12.0, r[1] + 68.0],
                15.0,
                &call.line,
                r[2] - r[0] - 24.0,
                WHITE,
                Align::Left,
            );
            if let Some(k) = points {
                let b = SCHEMATIC[k];
                p.line(
                    [r[0] + 170.0, r[1]],
                    [mid + (b[0] + b[2]) / 2.0 * 200.0, 68.0 + b[3] * 200.0],
                    2.0,
                    call.colour,
                );
            }
        }
        return;
    }
    p.text(
        [x0 + 14.0, 32.0],
        19.0,
        "NO TARGET",
        shade(INK, 0.6),
        Align::Left,
    );
    if let Some(call) = &v.call {
        let r = [x0 + 18.0, 312.0, MFD_W - 16.0, 400.0];
        p.fill(r, 2.0, shade(call.colour, 0.14));
        p.frame(r, 2.6, 2.0, call.colour);
        p.fitted(
            [r[0] + 12.0, r[1] + 36.0],
            26.0,
            &call.head,
            r[2] - r[0] - 24.0,
            call.colour,
            Align::Left,
        );
        p.fitted(
            [r[0] + 12.0, r[1] + 68.0],
            15.0,
            &call.line,
            r[2] - r[0] - 24.0,
            WHITE,
            Align::Left,
        );
        return;
    }
    p.text([x0 + 14.0, 84.0], 14.0, "MISSION", INK, Align::Left);
    for (k, (words, colour)) in mission.iter().take(4).enumerate() {
        p.fitted(
            [x0 + 14.0, 108.0 + k as f32 * 24.0],
            15.0,
            words,
            room,
            *colour,
            Align::Left,
        );
    }
    p.text([x0 + 14.0, 216.0], 14.0, "TIME", INK, Align::Left);
    p.text(
        [x0 + 14.0, 248.0],
        30.0,
        &format!("{:02}:{:02}", v.clock / 60, v.clock % 60),
        WHITE,
        Align::Left,
    );
    p.text([x0 + 14.0, 286.0], 14.0, "LANCE", INK, Align::Left);
    if v.lance.is_empty() {
        p.text(
            [x0 + 14.0, 310.0],
            15.0,
            "NONE",
            shade(INK, 0.6),
            Align::Left,
        );
    }
    for (k, (who, order, colour)) in v.lance.iter().take(3).enumerate() {
        let y = 310.0 + k as f32 * 22.0;
        p.fitted([x0 + 14.0, y], 15.0, who, room * 0.6, WHITE, Align::Left);
        p.text([MFD_W - 18.0, y], 14.0, order, *colour, Align::Right);
    }
}

fn weapons_foot(p: &mut Pen<'_, '_>, v: &MfdView, x0: f32, x1: f32) {
    let n = v.guns.len().clamp(1, 10);
    let pitch = (x1 - x0 - 24.0) / n as f32;
    for (i, g) in v.guns.iter().take(n).enumerate() {
        let x = x0 + 12.0 + i as f32 * pitch;
        let r = [x, MFD_H - 34.0, x + pitch - 7.0, MFD_H - 12.0];
        let mid = (r[0] + r[2]) / 2.0;
        let room = r[2] - r[0] - 6.0;
        if g.guided && v.lock != LockShow::None {
            match v.lock {
                LockShow::Made(true) => {
                    p.fill(r, 2.0, shade(GREEN, 0.25));
                    p.frame(r, 2.0, 2.0, GREEN);
                    p.fitted([mid, r[3] - 6.0], 13.0, &g.name, room, WHITE, Align::Centre);
                }
                LockShow::Earning(share) => {
                    p.frame(r, 1.6, 2.0, shade(GREEN, 0.7));
                    p.fill(
                        [
                            r[0] + 2.0,
                            r[3] - 4.0,
                            r[0] + 2.0 + (r[2] - r[0] - 4.0) * share as f32 / 200.0,
                            r[3] - 2.0,
                        ],
                        0.0,
                        GREEN,
                    );
                    p.fitted(
                        [mid, r[3] - 6.0],
                        13.0,
                        &g.name,
                        room,
                        shade(GREEN, 0.9),
                        Align::Centre,
                    );
                }
                _ => {
                    p.frame(r, 1.6, 2.0, shade(GREEN, 0.45));
                    p.fitted(
                        [mid, r[3] - 6.0],
                        13.0,
                        &g.name,
                        room,
                        shade(GREEN, 0.6),
                        Align::Centre,
                    );
                }
            }
            continue;
        }
        let colour = if g.destroyed {
            RED
        } else if g.ready {
            BLUE
        } else {
            DIM
        };
        p.frame(r, 1.6, 2.0, colour);
        if !g.ready && !g.destroyed {
            p.fill(
                [
                    r[0] + 2.0,
                    r[3] - 4.0,
                    r[0] + 2.0 + (r[2] - r[0] - 4.0) * g.spent as f32 / 200.0,
                    r[3] - 2.0,
                ],
                0.0,
                BLUE,
            );
        }
        let ink = if g.destroyed {
            shade(RED, 0.8)
        } else if g.ready {
            WHITE
        } else {
            shade(INK, 0.5)
        };
        p.fitted([mid, r[3] - 6.0], 13.0, &g.name, room, ink, Align::Centre);
    }
}

// --------------------------------------------------------------- the wings

const WING_W: f32 = 512.0;
const WING_TOP: f32 = 30.0;

/// A lancemate's row: its key or point, its label, its pilot, its order
/// and the order's colour, its health ([`q`]'s steps), destroyed.
type LanceRow = (String, String, String, String, Colour, i32, bool);

/// The target's page: its name, its range, its sections' armour and the
/// section the call-out points at.
type TargetRow = (String, String, Option<[i32; SECTIONS]>, Option<usize>);

/// **A wing's page**, each mode's rows.
#[derive(Debug, Clone, PartialEq)]
enum Body {
    /// Label, share, colour, value, a note under it.
    Bars(Vec<(String, i32, Colour, String, String)>),
    Heat {
        heat: i32,
        colour: Colour,
        rate: String,
        sinks: String,
        weapons: Vec<(String, i32, i32)>,
    },
    Damage(Box<[i32; SECTIONS]>),
    Lines(Vec<(String, String, Colour)>),
    Lance(Vec<LanceRow>),
    Target(Option<TargetRow>),
    Guns(Vec<Gun>, LockShow),
    Inspect(Option<(String, String, Colour)>),
}

/// **A wing's view** (`SCREEN_dash_left`, `SCREEN_dash_right`).
#[derive(Debug, Clone, PartialEq)]
pub struct WingView {
    left: bool,
    page: Shown,
    dim: bool,
    heat: HeatBars,
    thin: bool,
    body: Body,
    jets: Option<(Jets, i32)>,
    locked_on: bool,
    blink: bool,
    /// **The band's map under the page** ([`BandMap`]), where the large
    /// MFD's spans the band.
    map: Option<BandMap>,
    /// **A card on its way** across this wing (to it or back from it): its
    /// way, what it shows and B's placing it comes from.
    on_its_way: Option<(Passage, Face, Cards)>,
    /// The own Mech's and the target's 3D models stand on DMG, TGT and INSP
    /// (`cockpit_instruments::clan_models`), and on a card on its way.
    models: [bool; 2],
}

/// A wing's view from the readings.
#[must_use]
pub fn wing_view(part: Part, r: &Readings, mechs: &Mechs<'_>, look: Look) -> WingView {
    let hud = &r.hud;
    let pages = band_pages(r, look);
    let page = pages[part.index()];
    let layout = mfd_layout();
    let models = crate::cockpit_instruments::clan_models(r, mechs);
    // The card that passes this wing, the own Mech's on the left: on its
    // way while B's TAC shows the cards.
    let k = usize::from(part == Part::Right);
    let way = passages(r, &pages)[k];
    let on_its_way = cards(layout)
        .filter(|_| pages[1].page != Page::Map && !way.settled())
        .map(|g| {
            let face = if k == 0 {
                own_face(r, mechs, look)
            } else {
                target_face(r)
            };
            (way, face, g)
        });
    let blink = blink_of(r);
    let body = match page.page {
        Page::Sys => {
            let reactor = match hud.lifecycle {
                Lifecycle::Running => ("ON", 200, BLUE),
                Lifecycle::Starting => ("START", 100, AMBER),
                Lifecycle::Shutdown => ("OFF", 0, RED),
                Lifecycle::Dead => ("DEAD", 0, RED),
            };
            let lost = hud.heat_sinks_lost;
            let fuel = hud.jump_fuel;
            let jets_colour = match jets(r) {
                Jets::Firing => GREEN,
                Jets::Low => AMBER,
                Jets::Spent => RED,
                Jets::Off => BLUE,
            };
            Body::Bars(vec![
                (
                    "REACTOR".into(),
                    reactor.1,
                    reactor.2,
                    reactor.0.into(),
                    String::new(),
                ),
                (
                    "COOLANT".into(),
                    if lost > 0 { 160 } else { 200 },
                    if lost > 0 { AMBER } else { BLUE },
                    if lost > 0 {
                        format!("-{lost}")
                    } else {
                        "OK".into()
                    },
                    if hud.water_cooling > 0.0 {
                        format!("WATER +{}%", (hud.water_cooling * 100.0).round() as i32)
                    } else if lost > 0 {
                        format!("{lost} HEAT SINKS LOST")
                    } else {
                        String::new()
                    },
                ),
                match fuel {
                    Some(f) => (
                        "JUMP JETS".into(),
                        q(f),
                        jets_colour,
                        format!("{}%", (f * 100.0).round() as i32),
                        String::new(),
                    ),
                    None => ("JUMP JETS".into(), 0, DIM, "--".into(), "NOT FITTED".into()),
                },
                // The MASC (`RULE` 147): lit while it is engaged; not fitted
                // on a Mech without one, or under rules it does not work by.
                // Its bar is the gauge under the rule that has one (148).
                match (hud.masc_fitted, hud.masc) {
                    (true, on) if hud.masc_charge > 0.0 => (
                        "MASC".into(),
                        q(hud.masc_charge),
                        match (on, hud.masc_over) {
                            (true, true) => RED,
                            (true, false) => AMBER,
                            (false, _) => BLUE,
                        },
                        format!("{}%", (hud.masc_charge * 100.0).floor() as i32),
                        match (on, hud.masc_over) {
                            (true, true) => "LEG DAMAGE".into(),
                            (true, false) => "ENGAGED".into(),
                            (false, _) => "DRAINING".into(),
                        },
                    ),
                    (true, true) => ("MASC".into(), 200, AMBER, "ON".into(), "ENGAGED".into()),
                    (true, false) => ("MASC".into(), 0, BLUE, "OFF".into(), String::new()),
                    (false, _) if hud.masc_lost => {
                        ("MASC".into(), 0, RED, "--".into(), "DESTROYED".into())
                    }
                    (false, _) => ("MASC".into(), 0, DIM, "--".into(), "NOT FITTED".into()),
                },
            ])
        }
        Page::Heat => Body::Heat {
            heat: q(heat_share(hud.heat)),
            colour: heat_colour(heat_share(hud.heat), look),
            rate: format!("{:+.1} / S", hud.heat_rate * TICKS_PER_SECOND),
            sinks: if hud.heat_sinks_lost > 0 {
                format!("{} SINKS LOST", hud.heat_sinks_lost)
            } else {
                "SINKS WHOLE".into()
            },
            weapons: {
                let mut rows: Vec<(String, i32, i32)> = mechs
                    .own_weapons
                    .iter()
                    .filter_map(|f| {
                        let w = hud
                            .weapons
                            .iter()
                            .find(|w| w.present && usize::from(w.slot) == usize::from(f.slot))?;
                        Some((
                            crate::cockpit_instruments::weapon_label(&w.name),
                            f.heat.round() as i32,
                            0,
                        ))
                    })
                    .collect();
                let most = rows.iter().map(|r| r.1).max().unwrap_or(1).max(1);
                for row in &mut rows {
                    row.2 = row.1 * 200 / most;
                }
                rows.truncate(6);
                rows
            },
        },
        Page::Dmg => Body::Damage(Box::new(own_condition(hud))),
        Page::Log => Body::Lines(
            r.log
                .iter()
                .take(6)
                .map(|e| {
                    let at = e.tick.max(0) / TICKS_PER_SECOND as i32;
                    let colour = match e.kind {
                        crate::combat_log::Kind::Kill => GREEN,
                        crate::combat_log::Kind::Warning => AMBER,
                        crate::combat_log::Kind::Loss => RED,
                    };
                    (
                        format!("{:02}:{:02}", at / 60, at % 60),
                        e.words.to_ascii_uppercase(),
                        colour,
                    )
                })
                .collect(),
        ),
        Page::Msn => Body::Lines(
            objective_rows(hud)
                .into_iter()
                .map(|(words, colour)| (String::new(), words, colour))
                .chain(std::iter::once((
                    String::new(),
                    format!(
                        "TIME  {:02}:{:02}{}",
                        hud.mission_seconds / 60,
                        hud.mission_seconds % 60,
                        hud.deadline_seconds.map_or(String::new(), |d| format!(
                            "   LIMIT  {:02}:{:02}",
                            d / 60,
                            d % 60
                        ))
                    ),
                    INK,
                )))
                .collect(),
        ),
        Page::Lance => Body::Lance(
            hud.lance
                .iter()
                .flatten()
                .zip(lance_rows(hud))
                .map(|(m, (_, order, colour))| {
                    let label = mechs
                        .lance
                        .iter()
                        .find(|(point, _)| *point == m.point)
                        .map_or_else(|| text_of(&m.chassis), |(_, l)| l.to_ascii_uppercase());
                    (
                        format!("LM{}", m.point),
                        label,
                        text_of(&m.pilot),
                        order,
                        colour,
                        q(m.health),
                        m.destroyed,
                    )
                })
                .collect(),
        ),
        Page::Tgt => Body::Target(hud.target.as_ref().map(|t| {
            (
                text_of(&t.name),
                format!(
                    "{} M   {}",
                    (t.distance_units / 100.0).round() as i32,
                    if t.destroyed { "DESTROYED" } else { "" }
                ),
                t.sections.map(|s| s.map(|s| q(s.armour))),
                call_out(r).and_then(|c| c.points_at),
            )
        })),
        Page::Wpn => Body::Guns(guns(hud), lock_show(r, blink)),
        Page::Insp => Body::Inspect(hud.target.as_ref().and_then(|t| {
            let (verdict, colour) = inspected(hud, "CONTENTS")?;
            Some((text_of(&t.name), verdict, colour))
        })),
        Page::Tac | Page::Map => Body::Lines(Vec::new()),
    };
    WingView {
        left: part == Part::Left,
        page,
        dim: r.dim,
        heat: heat_bars_view(r, look),
        thin: look.heat_thin,
        body,
        jets: (look.jets_on_wing && part == Part::Left)
            .then(|| (jets(r), hud.jump_fuel.map_or(0, q)))
            .filter(|(j, _)| *j != Jets::Off),
        locked_on: part == Part::Right && hud.locked_on.is_some(),
        blink,
        map: map_wide(pages[1].page, layout).then(|| band_map(r, true)),
        on_its_way,
        models,
    }
}

/// **A wing** (the mock's sheet 2): the band's map under it where the
/// MFD's spans the band, the heat bar along its top, its page over the map
/// on veils where the words need a ground, and a card on its way across.
/// The map and a card on its way reach up into its shoulder; the page
/// stands below it ([`page_top`]), as it stood before the wing had one.
pub fn wing(c: &mut Canvas<'_>, v: &WingView) {
    let mut p = pen(c, WING_W, v.dim);
    let size = p.c.size;
    let w = WING_W;
    let part = if v.left { Part::Left } else { Part::Right };
    let k = usize::from(!v.left);
    // **The band's map carried on** (the owner, 2026-11-01: "could we also
    // have the map extend out to the two wing sides of the display"): the
    // MFD's, in the band's frame, under the page.
    if let Some(m) = &v.map {
        in_band(&mut p, part, |b, band| {
            map(b, m, BAND[part.index()], Some(band), &BAND_MAP)
        });
    }
    let veiled = v.map.is_some();
    // **The page under the shoulder**: its rows from the wing's top down.
    p.down = page_top(part, size);
    let h = (size.1 as f32 - p.down) / p.u;
    heat_bars(&mut p, w, v.left, v.heat, v.thin);
    p.corners([6.0, WING_TOP + 2.0, w - 6.0, h - 6.0], 13.0, 1.6);
    // **The page drawn in behind a card on its way** (the owner's choice:
    // "the wing's page drawing in behind it"): only on the side the card
    // has left, the rest the map's.
    let behind = v.on_its_way.as_ref().map(|(way, _, g)| {
        let (card, _) = on_its_way(g, k, way.share());
        let f = band_frame(part, size);
        let x = |b: f32| (f[0] * f64::from(b) + f[2]) as f32;
        // Out to the left wing is leftward; back from it rightward.
        if way.out == v.left {
            [x(card[2]), 0.0, size.0 as f32, size.1 as f32]
        } else {
            [0.0, 0.0, x(card[0]), size.1 as f32]
        }
    });
    if let Some(r) = behind {
        p.c.push_clip(r);
    }
    let title = v.page.page.title();
    if veiled {
        let right = 16.0 + p.width(22.0, title) + 10.0;
        ground(&mut p, [8.0, WING_TOP + 8.0, right, WING_TOP + 40.0]);
    }
    p.text([16.0, WING_TOP + 30.0], 22.0, title, INK, Align::Left);
    page_marks(&mut p, [w - 18.0, WING_TOP + 20.0], v.page);
    let top = WING_TOP + 48.0;
    // The page's model, where it carries one ([`LANDING`]), its pen's units.
    let [mx, my, mw, mh] = band_rect_on(part, size, LANDING[k]);
    let model = [mx, my - p.down, mw, mh].map(|x| x / p.u);
    let veil = |p: &mut Pen<'_, '_>, r: [f32; 4]| {
        if veiled {
            ground(p, r);
        }
    };
    match &v.body {
        Body::Bars(rows) => {
            for (i, (label, share, colour, value, note)) in rows.iter().enumerate() {
                let y = top + 8.0 + i as f32 * 72.0;
                let pitch = 56.0;
                let foot = if note.is_empty() {
                    pitch * 0.66
                } else {
                    pitch * 1.05
                };
                veil(&mut p, [8.0, y + 6.0, w - 8.0, y + foot + 8.0]);
                p.text(
                    [16.0, y + pitch * 0.6],
                    23.0,
                    label,
                    if *share > 0 { INK } else { DIM },
                    Align::Left,
                );
                p.bar(
                    [150.0, y + pitch * 0.3, w - 80.0, y + pitch * 0.66],
                    *share as f32 / 200.0,
                    *colour,
                );
                p.text(
                    [w - 16.0, y + pitch * 0.66],
                    23.0,
                    value,
                    WHITE,
                    Align::Right,
                );
                if !note.is_empty() {
                    p.text(
                        [150.0, y + pitch * 1.05],
                        16.0,
                        note,
                        shade(INK, 0.75),
                        Align::Left,
                    );
                }
            }
        }
        Body::Heat {
            heat,
            colour,
            rate,
            sinks,
            weapons,
        } => {
            veil(&mut p, [8.0, top + 4.0, w - 8.0, top + 84.0]);
            let words = format!("{}", heat / 2);
            p.text([16.0, top + 70.0], 76.0, &words, *colour, Align::Left);
            let x = 16.0 + p.width(76.0, &words) + 6.0;
            p.text([x, top + 70.0], 34.0, "%", INK, Align::Left);
            // Rising amber, falling blue.
            let rising = !rate.starts_with('-');
            p.text(
                [200.0, top + 34.0],
                26.0,
                rate,
                if rising { AMBER } else { BLUE },
                Align::Left,
            );
            p.text([200.0, top + 66.0], 22.0, sinks, INK, Align::Left);
            veil(&mut p, [8.0, top + 88.0, w - 8.0, top + 114.0]);
            p.text(
                [16.0, top + 108.0],
                18.0,
                "WEAPONS BY HEAT",
                INK,
                Align::Left,
            );
            for (i, (name, heat, share)) in weapons.iter().enumerate() {
                let y = top + 116.0 + i as f32 * 38.0;
                if y + 30.0 > h - 8.0 {
                    break;
                }
                veil(&mut p, [8.0, y + 4.0, w - 8.0, y + 34.0]);
                p.fitted([16.0, y + 26.0], 22.0, name, 88.0, WHITE, Align::Left);
                p.bar(
                    [110.0, y + 12.0, w - 60.0, y + 28.0],
                    *share as f32 / 200.0,
                    BLUE,
                );
                p.text(
                    [w - 16.0, y + 27.0],
                    22.0,
                    &format!("{heat}"),
                    INK,
                    Align::Right,
                );
            }
        }
        Body::Damage(sections) => {
            // **The own Mech's 3D model** (the owner, 2026-11-01: the
            // dash's turning blue model in place of the section boxes),
            // where the own card lands; the boxes where there is none.
            if !v.models[0] {
                let [x, y, mw, mh] = model;
                schematic(&mut p, x + mw / 2.0, y, mh.min(mw / 1.2), sections, None);
            }
            veil(
                &mut p,
                [284.0, top + 6.0, w - 8.0, top + 30.0 + 7.0 * 36.0 + 10.0],
            );
            for (i, v) in sections.iter().enumerate() {
                let y = top + 30.0 + i as f32 * 36.0;
                p.text([296.0, y], 22.0, SECTION_SHORT[i], INK, Align::Left);
                p.text(
                    [w - 16.0, y],
                    22.0,
                    &format!("{}%", v / 2),
                    armour_colour(*v as f32 / 200.0),
                    Align::Right,
                );
            }
        }
        Body::Lines(lines) => {
            if lines.is_empty() {
                veil(
                    &mut p,
                    [
                        w / 2.0 - 110.0,
                        h / 2.0 - 22.0,
                        w / 2.0 + 110.0,
                        h / 2.0 + 22.0,
                    ],
                );
                p.text(
                    [w / 2.0, h / 2.0 + 10.0],
                    26.0,
                    "NOTHING YET",
                    shade(INK, 0.5),
                    Align::Centre,
                );
            }
            for (k, (time, words, colour)) in lines.iter().enumerate() {
                let y = top + 34.0 + k as f32 * 46.0;
                if y > h - 10.0 {
                    break;
                }
                veil(&mut p, [8.0, y - 26.0, w - 8.0, y + 10.0]);
                let x = if time.is_empty() { 16.0 } else { 84.0 };
                if !time.is_empty() {
                    p.text([16.0, y], 20.0, time, shade(INK, 0.6), Align::Left);
                }
                p.fitted(
                    [x, y],
                    24.0,
                    words,
                    w - x - 16.0,
                    shade(*colour, if k == 0 { 1.0 } else { 0.8 }),
                    Align::Left,
                );
            }
        }
        Body::Lance(rows) => {
            if rows.is_empty() {
                veil(
                    &mut p,
                    [
                        w / 2.0 - 130.0,
                        h / 2.0 - 24.0,
                        w / 2.0 + 130.0,
                        h / 2.0 + 22.0,
                    ],
                );
                p.text(
                    [w / 2.0, h / 2.0 + 10.0],
                    30.0,
                    "NO LANCEMATES",
                    shade(INK, 0.5),
                    Align::Centre,
                );
            }
            for (k, (lm, chassis, pilot, order, colour, health, dead)) in rows.iter().enumerate() {
                let y = top + 2.0 + k as f32 * 100.0;
                let r = [10.0, y, w - 10.0, y + 92.0];
                p.fill(r, 3.0, if veiled { VEIL } else { shade(FAINT, 0.7) });
                p.frame(r, 1.0, 3.0, shade(DIM, 0.8));
                p.text(
                    [22.0, y + 34.0],
                    28.0,
                    lm,
                    if *dead { DIM } else { BLUE },
                    Align::Left,
                );
                p.fitted(
                    [84.0, y + 34.0],
                    28.0,
                    chassis,
                    w - 84.0 - 180.0,
                    if *dead { shade(INK, 0.4) } else { WHITE },
                    Align::Left,
                );
                p.fitted(
                    [84.0, y + 60.0],
                    20.0,
                    pilot,
                    w - 84.0 - 30.0,
                    shade(INK, if *dead { 0.4 } else { 0.8 }),
                    Align::Left,
                );
                p.text([w - 22.0, y + 34.0], 24.0, order, *colour, Align::Right);
                if !dead {
                    let share = *health as f32 / 200.0;
                    p.bar(
                        [84.0, y + 70.0, w - 84.0, y + 84.0],
                        share,
                        armour_colour(share),
                    );
                    p.text(
                        [w - 22.0, y + 84.0],
                        20.0,
                        &format!("{}%", health / 2),
                        WHITE,
                        Align::Right,
                    );
                }
            }
        }
        Body::Target(target) => match target {
            None => no_target(&mut p, w, h, veiled),
            Some((name, range, sections, marked)) => {
                veil(&mut p, [8.0, top + 2.0, w - 8.0, top + 64.0]);
                p.fitted([16.0, top + 30.0], 30.0, name, w - 32.0, WHITE, Align::Left);
                p.text([16.0, top + 56.0], 20.0, range, INK, Align::Left);
                if let Some(sections) = sections {
                    // **The target's 3D model** (the owner, 2026-11-01),
                    // where its card lands; the boxes where it has none.
                    if !v.models[1] {
                        let [x, y, mw, mh] = model;
                        schematic(&mut p, x + mw / 2.0, y, mh.min(mw / 1.2), sections, *marked);
                    }
                    veil(
                        &mut p,
                        [284.0, top + 74.0, w - 8.0, top + 94.0 + 7.0 * 28.5 + 10.0],
                    );
                    for (i, v) in sections.iter().enumerate() {
                        let y = top + 94.0 + i as f32 * 28.5;
                        p.text([296.0, y], 21.0, SECTION_SHORT[i], INK, Align::Left);
                        p.text(
                            [w - 16.0, y],
                            21.0,
                            &format!("{}%", v / 2),
                            armour_colour(*v as f32 / 200.0),
                            Align::Right,
                        );
                    }
                }
            }
        },
        Body::Guns(guns, lock) => {
            for (i, g) in guns.iter().enumerate() {
                let y = top - 2.0 + i as f32 * 38.0;
                if y + 36.0 > h - 6.0 {
                    break;
                }
                veil(&mut p, [8.0, y + 2.0, w - 8.0, y + 36.0]);
                let mut colour = if g.destroyed {
                    RED
                } else if g.ready {
                    BLUE
                } else {
                    shade(BLUE, 0.6)
                };
                let mut label = if g.destroyed { shade(RED, 0.8) } else { WHITE };
                if g.guided && *lock != LockShow::None {
                    colour = GREEN;
                    let on = *lock == LockShow::Made(true);
                    let share = match lock {
                        LockShow::Earning(s) => *s as f32 / 200.0,
                        _ => 1.0,
                    };
                    label = if on { WHITE } else { shade(GREEN, 0.75) };
                    let r = [8.0, y + 2.0, w - 8.0, y + 36.0];
                    p.fill(
                        [r[0], r[1], r[0] + (r[2] - r[0]) * share, r[3]],
                        2.0,
                        shade(GREEN, if on { 0.2 } else { 0.07 }),
                    );
                    p.frame(r, 1.8, 2.0, shade(GREEN, if on { 1.0 } else { 0.45 }));
                }
                p.fitted([18.0, y + 28.0], 24.0, &g.name, 96.0, label, Align::Left);
                let share = if g.destroyed {
                    0.0
                } else {
                    g.spent as f32 / 200.0
                };
                p.bar([120.0, y + 12.0, w - 96.0, y + 26.0], share, colour);
                match (g.destroyed, g.rounds) {
                    (true, _) => p.text([w - 18.0, y + 28.0], 21.0, "LOST", RED, Align::Right),
                    (false, Some(n)) => p.text(
                        [w - 18.0, y + 28.0],
                        23.0,
                        &format!("{n}"),
                        if n == 0 {
                            RED
                        } else if n > 10 {
                            INK
                        } else {
                            AMBER
                        },
                        Align::Right,
                    ),
                    (false, None) => p.text(
                        [w - 18.0, y + 28.0],
                        21.0,
                        if g.ready { "RDY" } else { "..." },
                        if g.ready { GREEN } else { DIM },
                        Align::Right,
                    ),
                }
            }
        }
        Body::Inspect(found) => match found {
            None => no_target(&mut p, w, h, veiled),
            Some((name, verdict, colour)) => {
                // The scan's words over the target's 3D model (the owner,
                // 2026-11-01: INSP also takes the target's card), which
                // stands where TGT's does.
                veil(&mut p, [8.0, top + 6.0, w - 8.0, top + 86.0]);
                p.fitted([16.0, top + 36.0], 30.0, name, w - 32.0, WHITE, Align::Left);
                p.fitted(
                    [16.0, top + 76.0],
                    24.0,
                    verdict,
                    w - 32.0,
                    *colour,
                    Align::Left,
                );
            }
        },
    }
    if behind.is_some() {
        p.c.pop_clip();
    }
    // The card on its way, over the page.
    if let Some((way, face, g)) = &v.on_its_way {
        in_band(&mut p, part, |b, _| {
            card_on_its_way(b, face, g, k, *way, v.models[k]);
        });
    }
    if let Some((jets, fuel)) = v.jets {
        jets_badge(
            &mut p,
            [w - 176.0, WING_TOP + 6.0, w - 8.0, WING_TOP + 52.0],
            jets,
            fuel,
            v.blink,
        );
    }
    if v.locked_on {
        let r = [w - 200.0, WING_TOP - 2.0, w - 6.0, WING_TOP + 32.0];
        p.fill(r, 3.0, shade(RED, if v.blink { 0.22 } else { 0.1 }));
        p.frame(r, 2.2, 3.0, RED);
        p.text(
            [(r[0] + r[2]) / 2.0, r[3] - 9.0],
            22.0,
            "LOCKED ON",
            WHITE,
            Align::Centre,
        );
    }
}

/// A wing page's NO TARGET, on a veil over the map where there is one.
fn no_target(p: &mut Pen<'_, '_>, w: f32, h: f32, veiled: bool) {
    if veiled {
        ground(
            p,
            [
                w / 2.0 - 110.0,
                h / 2.0 - 24.0,
                w / 2.0 + 110.0,
                h / 2.0 + 22.0,
            ],
        );
    }
    p.text(
        [w / 2.0, h / 2.0 + 10.0],
        30.0,
        "NO TARGET",
        shade(INK, 0.5),
        Align::Centre,
    );
}

/// **A ground for a wing's words over the map** (the owner, 2026-11-01:
/// the map not obstructed behind the wings' foreground), the cards' veil:
/// the map at half under them.
fn ground(p: &mut Pen<'_, '_>, r: [f32; 4]) {
    p.fill(r, 3.0, VEIL);
}

// ------------------------------------------- the standby, stack and keypad

/// **The standby's view** (`SCREEN_standby`; the owner: "radio use
/// monitoring and our status info feed"): the channel, RX and TX, the line
/// heard (the message bar's newest: nothing names the speaker) or the
/// clock, over the log.
#[derive(Debug, Clone, PartialEq)]
pub struct StandbyView {
    dim: bool,
    channel: u16,
    rx: bool,
    tx: bool,
    heard: String,
    clock: i32,
    log: Vec<(String, String, Colour)>,
}

#[must_use]
pub fn standby_view(r: &Readings) -> StandbyView {
    let heard = (0..mercs_render::hud::MESSAGE_LINES)
        .rev()
        .find_map(|slot| r.hud.messages.line(slot))
        .map(|line| text_of(line))
        .filter(|_| r.radio.receiving || r.radio.transmitting)
        .unwrap_or_default();
    StandbyView {
        dim: r.dim,
        channel: r.radio.channel,
        rx: r.radio.receiving,
        tx: r.radio.transmitting,
        heard,
        clock: r.hud.mission_seconds,
        log: r
            .log
            .iter()
            .take(4)
            .map(|e| {
                let at = e.tick.max(0) / TICKS_PER_SECOND as i32;
                let colour = match e.kind {
                    crate::combat_log::Kind::Kill => GREEN,
                    crate::combat_log::Kind::Warning => AMBER,
                    crate::combat_log::Kind::Loss => RED,
                };
                (
                    format!("{:02}:{:02}", at / 60, at % 60),
                    e.words.to_ascii_uppercase(),
                    colour,
                )
            })
            .collect(),
    }
}

pub fn standby(c: &mut Canvas<'_>, v: &StandbyView) {
    let mut p = pen(c, 576.0, v.dim);
    let w = 576.0;
    p.text([14.0, 38.0], 16.0, "CH", INK, Align::Left);
    p.text(
        [40.0, 42.0],
        32.0,
        &format!("{}", v.channel),
        WHITE,
        Align::Left,
    );
    for (k, (word, colour, on)) in [("RX", GREEN, v.rx), ("TX", AMBER, v.tx)]
        .into_iter()
        .enumerate()
    {
        let r = [112.0 + k as f32 * 52.0, 12.0, 156.0 + k as f32 * 52.0, 44.0];
        p.fill(r, 4.0, shade(colour, if on { 0.3 } else { 0.07 }));
        p.frame(r, 2.0, 4.0, shade(colour, if on { 1.0 } else { 0.4 }));
        p.text(
            [(r[0] + r[2]) / 2.0, r[3] - 8.0],
            19.0,
            word,
            if on { WHITE } else { shade(colour, 0.5) },
            Align::Centre,
        );
    }
    if v.heard.is_empty() {
        p.text(
            [w - 14.0, 38.0],
            19.0,
            &format!("{:02}:{:02}", v.clock / 60, v.clock % 60),
            shade(INK, 0.7),
            Align::Right,
        );
    } else {
        p.fitted(
            [w - 14.0, 38.0],
            19.0,
            &v.heard,
            w - 240.0,
            if v.tx { AMBER } else { GREEN },
            Align::Right,
        );
    }
    p.line([12.0, 56.0], [w - 12.0, 56.0], 1.2, DIM);
    for (k, (time, words, colour)) in v.log.iter().enumerate() {
        let y = 86.0 + k as f32 * 32.0;
        p.text([14.0, y], 17.0, time, shade(INK, 0.55), Align::Left);
        p.fitted(
            [76.0, y],
            19.0,
            words,
            w - 90.0,
            shade(*colour, if k == 0 { 1.0 } else { 0.75 }),
            Align::Left,
        );
    }
}

/// **The stack's lance page** (`SCREEN_stack`), in the blue style.
#[derive(Debug, Clone, PartialEq)]
pub struct StackView {
    dim: bool,
    rows: Vec<LanceRow>,
}

#[must_use]
pub fn stack_view(r: &Readings, mechs: &Mechs<'_>) -> StackView {
    let hud = &r.hud;
    StackView {
        dim: r.dim,
        rows: hud
            .lance
            .iter()
            .flatten()
            .zip(lance_rows(hud))
            .map(|(m, (_, order, colour))| {
                let label = mechs
                    .lance
                    .iter()
                    .find(|(point, _)| *point == m.point)
                    .map_or_else(|| text_of(&m.chassis), |(_, l)| l.to_ascii_uppercase());
                (
                    format!("F{}", m.point),
                    label,
                    text_of(&m.pilot),
                    order,
                    colour,
                    q(m.health),
                    m.destroyed,
                )
            })
            .collect(),
    }
}

pub fn stack(c: &mut Canvas<'_>, v: &StackView) {
    let mut p = pen(c, 512.0, v.dim);
    let (w, h) = (512.0, p.c.size.1 as f32 / p.u);
    p.corners([6.0, 6.0, w - 6.0, h - 6.0], 12.0, 1.6);
    p.text([14.0, 30.0], 19.0, "LANCE", INK, Align::Left);
    p.text(
        [w - 14.0, 30.0],
        15.0,
        "F1  ORDER ALL",
        shade(INK, 0.7),
        Align::Right,
    );
    if v.rows.is_empty() {
        p.text(
            [w / 2.0, h / 2.0 + 14.0],
            24.0,
            "NO LANCEMATES",
            shade(INK, 0.5),
            Align::Centre,
        );
    }
    for (k, (key, chassis, pilot, order, colour, health, dead)) in v.rows.iter().enumerate() {
        let y = 70.0 + k as f32 * 58.0;
        p.text([14.0, y], 18.0, key, BLUE, Align::Left);
        p.fitted(
            [52.0, y],
            20.0,
            chassis,
            100.0,
            if *dead { shade(INK, 0.4) } else { WHITE },
            Align::Left,
        );
        p.fitted(
            [160.0, y],
            17.0,
            pilot,
            180.0,
            shade(INK, if *dead { 0.4 } else { 0.8 }),
            Align::Left,
        );
        p.text([w - 14.0, y], 17.0, order, *colour, Align::Right);
        if !dead {
            let share = *health as f32 / 200.0;
            p.bar(
                [52.0, y + 10.0, w - 70.0, y + 20.0],
                share,
                armour_colour(share),
            );
            p.text(
                [w - 14.0, y + 22.0],
                14.0,
                &format!("{}%", health / 2),
                WHITE,
                Align::Right,
            );
        }
    }
}

/// **What inspecting the held target has found**, in words and their colour:
/// what it carries (or who flies it) after `found` once it is scanned.
fn inspected(hud: &HudState, found: &str) -> Option<(String, Colour)> {
    let target = hud.target.as_ref()?;
    Some(match &hud.inspection {
        _ if target.kind == mercs_render::hud::TargetKind::NavPoint => (
            if target.identified {
                "REACHED"
            } else {
                "NAV POINT"
            }
            .to_owned(),
            GREEN,
        ),
        Some(i) if i.out_of_range => ("OUT OF RANGE".to_owned(), RED),
        _ if !target.identified => ("NOT SCANNED".to_owned(), AMBER),
        Some(i) => (format!("{found}  {}", text_of(&i.contents)), GREEN),
        None => ("SCANNED".to_owned(), GREEN),
    })
}

/// **The keypad's scratchpad** (`SCREEN_keypad`): the target and what
/// inspecting it found.
#[derive(Debug, Clone, PartialEq)]
pub struct PadView {
    dim: bool,
    target: Option<(String, String, String, Colour)>,
}

#[must_use]
pub fn pad_view(r: &Readings) -> PadView {
    let hud = &r.hud;
    PadView {
        dim: r.dim,
        target: hud.target.as_ref().and_then(|t| {
            let (verdict, colour) = inspected(hud, "SCANNED ")?;
            Some((
                text_of(&t.name),
                format!("{} M", (t.distance_units / 100.0).round() as i32),
                verdict,
                colour,
            ))
        }),
    }
}

pub fn pad(c: &mut Canvas<'_>, v: &PadView) {
    let mut p = pen(c, 360.0, v.dim);
    let (w, h) = (360.0, p.c.size.1 as f32 / p.u);
    p.fill([4.0, 4.0, w - 4.0, h - 4.0], 6.0, shade(BACK, 1.5));
    p.frame([4.0, 4.0, w - 4.0, h - 4.0], 1.4, 6.0, DIM);
    match &v.target {
        None => p.text(
            [14.0, 52.0],
            26.0,
            "NO TARGET",
            shade(INK, 0.5),
            Align::Left,
        ),
        Some((name, range, verdict, colour)) => {
            p.fitted([14.0, 38.0], 26.0, name, w - 120.0, WHITE, Align::Left);
            p.text([w - 14.0, 38.0], 22.0, range, INK, Align::Right);
            p.fitted([14.0, 72.0], 19.0, verdict, w - 28.0, *colour, Align::Left);
        }
    }
}

/// **The stack's legends** in the blue style: the four orders, lit while a
/// lancemate holds one.
pub const STACK_WORDS: [&[&str]; 4] = [&["ENGAGE", "AT WILL"], &["ATTACK"], &["DEFEND"], &["FORM"]];

pub fn stack_legend(c: &mut Canvas<'_>, i: usize, held: bool, dim: bool) {
    let mut p = pen(c, 128.0, dim);
    let (w, h) = (128.0, p.c.size.1 as f32 / p.u);
    let r = [5.0, 7.0, w - 5.0, h - 7.0];
    if held {
        p.fill(r, 10.0, shade(BLUE, 0.28));
        p.frame(r, 3.4, 10.0, BLUE);
    } else {
        p.fill(r, 10.0, shade(BLUE, 0.06));
        p.frame(r, 2.5, 10.0, shade(BLUE, 0.3));
    }
    let lines = STACK_WORDS[i.min(3)];
    let size: f32 = if lines.len() == 1 { 30.0 } else { 24.0 };
    for (k, line) in lines.iter().enumerate() {
        let y = h / 2.0 + (k as f32 - (lines.len() - 1) as f32 / 2.0) * size * 0.95 + size * 0.35;
        p.fitted(
            [w / 2.0, y],
            size,
            line,
            w - 24.0,
            if held { WHITE } else { shade(BLUE, 0.45) },
            Align::Centre,
        );
    }
}

// ------------------------------------------------------------ the page keys

/// **A page key's light**: full for the page the pilot pinned, dimmer for
/// the band's choice, dark for another page, as authored for a key that is
/// a command rather than a page (the owner, 2026-10-31).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyLight {
    Pinned,
    Chosen,
    Off,
    Command,
}

/// The page keys' words, by the key rails' parts (the kit's `PAGE_KEYS`).
pub const KEY_WORDS: [&[&str]; 3] = [
    &["SYS", "HEAT", "DMG", "LOG", "MSN"],
    &["TAC", "MAP", "RNG-", "RNG+", "NAV", "LAMP", "ENH", "AUTO"],
    &["TGT", "NEXT", "PREV", "ALLY", "INSP"],
];

/// The wall's backup keys' words (the layout's `keys_wall_left` and
/// `keys_wall_right`), in their keys' order (`fkey_<row><key>`, five a
/// row): those naming a page mirror its key under the band.
pub const WALL_WORDS: [&[&str]; 2] = [
    &[
        "SYS", "HEAT", "DMG", "RADAR", "NAV", "GRP1", "GRP2", "GRP3", "CHAIN", "ALPHA",
    ],
    &[
        "TGT", "NEXT", "PREV", "ALLY", "INSP", "LAMP", "ENH", "AUTO", "COMMS", "RESET",
    ],
];

/// **A page key's level** for its light: the authored colour at it.
#[must_use]
pub fn key_level(light: KeyLight) -> f32 {
    match light {
        KeyLight::Pinned => 1.0,
        KeyLight::Chosen => 0.55,
        KeyLight::Off | KeyLight::Command => 0.25,
    }
}

/// The page a key's word shows, where it is a page's key.
fn page_of_word(word: &str) -> Option<Page> {
    Some(match word {
        "SYS" => Page::Sys,
        "HEAT" => Page::Heat,
        "DMG" => Page::Dmg,
        "LOG" => Page::Log,
        "MSN" => Page::Msn,
        "TAC" => Page::Tac,
        "MAP" => Page::Map,
        "TGT" => Page::Tgt,
        "ALLY" => Page::Lance,
        "INSP" => Page::Insp,
        _ => return None,
    })
}

/// **A page key's light** from the band's pages: the key of a page any
/// part shows lit, pinned or chosen.
#[must_use]
pub fn key_light(word: &str, pages: &[Shown; 3]) -> KeyLight {
    let Some(page) = page_of_word(word) else {
        return KeyLight::Command;
    };
    match pages.iter().find(|s| s.page == page) {
        Some(s) if s.pinned => KeyLight::Pinned,
        Some(_) => KeyLight::Chosen,
        None => KeyLight::Off,
    }
}

// ---------------------------------------------------------------- the brow

/// **The Kit Fox's brow display** (`remake_cockpit::ClanDisplay::Brow`; the
/// owner, 2026-12-01: "a smaller curved top-mounted display that is better
/// suited and sized to that specific role", then of the mock's strip, "go
/// ahead with the runtime pages"): a strip over the window, 86 units long
/// and 10 high (`cockpit_kit.clan_brow`), the scope in its middle 34 across
/// and a pane either side 26 across. Each screen's page in its own units,
/// 20 to the kit's one, so its lettering stands as large to the eye as the
/// band's (the band's MFD has 21.9 of its pixels to a degree).
pub const BROW_SCOPE: [f32; 2] = [680.0, 200.0];
/// A pane's page: the own Mech's on the left, the target's on the right.
pub const BROW_PANE: [f32; 2] = [520.0, 200.0];
/// **The scope's map**: TAC's own Mech at the foot's middle, the ground
/// ahead filling the page; MAP's at the page's middle, the ground all round
/// it at about half the scale (what is behind shows).
const BROW_TAC: MapPlace = MapPlace {
    centre: [BROW_SCOPE[0] / 2.0, 172.0],
    radius: 150.0,
    top: 0.0,
    foot: BROW_SCOPE[1],
    keep: 8.0,
    cone: 162.0,
};
const BROW_ALL_ROUND: MapPlace = MapPlace {
    centre: [BROW_SCOPE[0] / 2.0, 104.0],
    radius: 86.0,
    top: 0.0,
    foot: BROW_SCOPE[1],
    keep: 8.0,
    cone: 93.0,
};
/// **Where a pane's 3D model stands** (the band's own, `band_dolls`), the
/// target's on the right pane `[x, y, width, height]` in the pane's units,
/// by the scope; the own Mech's on the left pane is its mirror.
const BROW_DOLL: [f32; 4] = [18.0, 12.0, 170.0, 176.0];
/// Where a pane's words begin from its model, and end short of its outer
/// edge.
const BROW_WORDS: [f32; 2] = [205.0, 22.0];

fn brow_doll(part: Part) -> [f32; 4] {
    let [x, y, w, h] = BROW_DOLL;
    if part == Part::Right {
        BROW_DOLL
    } else {
        [BROW_PANE[0] - x - w, y, w, h]
    }
}

/// **The 3D model a brow screen carries**, as [`band_dolls`] gives the
/// band's: the own Mech's (0) on the left pane, the target's (1) on the
/// right while there is one, each with its rectangle on the screen's canvas
/// of `size`; the scope carries none.
#[must_use]
pub fn brow_dolls(part: Part, r: &Readings, size: (u32, u32)) -> Vec<(usize, [f32; 4])> {
    let u = size.0 as f32 / BROW_PANE[0];
    let at = brow_doll(part).map(|v| v * u);
    match part {
        Part::Centre => Vec::new(),
        Part::Left => vec![(0, at)],
        Part::Right if r.hud.target.is_some() => vec![(1, at)],
        Part::Right => Vec::new(),
    }
}

/// **The scope's view** (`SCREEN_dash_centre` of a brow): its page (TAC or
/// MAP, the middle's ring), the heading, the map, and the alerts at its top.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowScopeView {
    page: Shown,
    dim: bool,
    heading: i32,
    map: BandMap,
    incoming_m: i32,
    shutdown: Option<i32>,
    blink: bool,
}

/// The scope's view from the readings.
#[must_use]
pub fn brow_scope_view(r: &Readings, look: Look) -> BrowScopeView {
    let hud = &r.hud;
    let blink = blink_of(r);
    BrowScopeView {
        page: band_pages(r, look)[1],
        dim: r.dim,
        heading: heading_of(hud),
        map: band_map(r, false),
        incoming_m: incoming_m_of(hud),
        shutdown: shutdown_show(hud, blink),
        blink,
    }
}

/// **The brow's scope**: the band's map on a page a third as high, its own
/// Mech where the page puts it ([`BROW_TAC`], [`BROW_ALL_ROUND`]), the
/// page's name and the heading in its top corners, and the large MFD's two
/// alerts across its top, incoming missiles over the shutdown.
pub fn brow_scope(c: &mut Canvas<'_>, v: &BrowScopeView) {
    let [w, h] = BROW_SCOPE;
    let mut p = pen(c, w, v.dim);
    let all_round = v.page.page == Page::Map;
    let place = if all_round { BROW_ALL_ROUND } else { BROW_TAC };
    map(&mut p, &v.map, [0.0, 0.0, w, h], None, &place);
    p.corners([6.0, 6.0, w - 6.0, h - 6.0], 14.0, 1.8);
    let title = if all_round { "MAP" } else { "TAC" };
    p.text([16.0, 26.0], 14.0, title, INK, Align::Left);
    p.text(
        [w - 16.0, 26.0],
        14.0,
        &format!("HDG {:03}", v.heading),
        INK,
        Align::Right,
    );
    page_marks(&mut p, [w - 16.0, 38.0], v.page);
    // The large MFD's two alerts, incoming missiles and the shutdown: side
    // by side across the top here (one alone in the middle), since stacked
    // they took the map's top third, where what is ahead is drawn.
    let incoming = (!v.map.incoming.is_empty()).then(|| {
        (
            format!("INCOMING  {}   {} M", v.map.incoming.len(), v.incoming_m),
            v.blink,
        )
    });
    let shutdown = v.shutdown.map(|tenths| {
        let words = if tenths < 0 {
            "SHUT DOWN".to_owned()
        } else {
            format!("SHUTDOWN  {}.{}", tenths / 10, tenths % 10)
        };
        (words, true)
    });
    let alerts: Vec<(String, bool)> = incoming.into_iter().chain(shutdown).collect();
    let (wide, gap) = (200.0, 10.0);
    let span = alerts.len() as f32 * wide + (alerts.len() as f32 - 1.0).max(0.0) * gap;
    for (k, (words, on)) in alerts.iter().enumerate() {
        let x = w / 2.0 - span / 2.0 + k as f32 * (wide + gap);
        let r = [x, 6.0, x + wide, 36.0];
        p.fill(r, 3.0, shade(RED, if *on { 0.22 } else { 0.1 }));
        p.frame(r, 2.2, 3.0, if *on { RED } else { shade(RED, 0.6) });
        p.fitted(
            [x + wide / 2.0, 28.0],
            19.0,
            words,
            wide - 16.0,
            if *on { WHITE } else { shade(RED, 0.9) },
            Align::Centre,
        );
    }
}

/// **A pane's view** (`SCREEN_dash_left`, `SCREEN_dash_right` of a brow):
/// the band's card for it ([`Face`]: the own Mech's on the left, the
/// target's on the right, or the mission's lines without one), whether its
/// 3D model stands, its state words each in its colour, the target's
/// armour over its sections, and on the right the moment's call-out.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowPaneView {
    part: Part,
    dim: bool,
    face: Face,
    modelled: bool,
    chips: Vec<(String, Colour)>,
    armour: Option<i32>,
    call: Option<CallOut>,
}

/// A pane's view from the readings: the left's unless `part` is the right.
#[must_use]
pub fn brow_pane_view(part: Part, r: &Readings, mechs: &Mechs<'_>, look: Look) -> BrowPaneView {
    let hud = &r.hud;
    let models = crate::cockpit_instruments::clan_models(r, mechs);
    if part != Part::Right {
        let power = match hud.lifecycle {
            Lifecycle::Running => ("PWR  ON", BLUE),
            Lifecycle::Starting => ("START UP", AMBER),
            Lifecycle::Shutdown => ("SHUT DOWN", RED),
            Lifecycle::Dead => ("PWR  OFF", DIM),
        };
        let heat = match hud.heat_warning {
            HeatWarning::None => ("HEAT  OK", BLUE),
            HeatWarning::Imminent => ("HEAT  CRIT", RED),
            HeatWarning::Overridden => ("OVERRIDE", AMBER),
        };
        let mut chips = vec![(power.0.to_owned(), power.1), (heat.0.to_owned(), heat.1)];
        if let Some(fuel) = hud.jump_fuel {
            let colour = if fuel < jets_low_share() { AMBER } else { BLUE };
            chips.push((format!("JETS  {}%", q(fuel) / 2), colour));
        }
        return BrowPaneView {
            part: Part::Left,
            dim: r.dim,
            face: own_face(r, mechs, look),
            modelled: models[0],
            chips,
            armour: None,
            call: None,
        };
    }
    let mut chips = Vec::new();
    if let Some(target) = &hud.target {
        chips.push(match target.relation {
            Relation::Enemy => ("HOSTILE".to_owned(), RED),
            Relation::Friendly => ("FRIENDLY".to_owned(), GREEN),
            Relation::Neutral => ("NEUTRAL".to_owned(), INK),
        });
        match lock_show(r, true) {
            LockShow::None => {}
            LockShow::Earning(_) => chips.push(("LOCKING".to_owned(), AMBER)),
            LockShow::Made(_) => chips.push(("LOCKED".to_owned(), GREEN)),
        }
    }
    BrowPaneView {
        part,
        dim: r.dim,
        face: target_face(r),
        modelled: models[1],
        chips,
        armour: hud
            .target
            .as_ref()
            .and_then(|t| t.sections)
            .map(|s| q(s.iter().map(|s| s.armour).sum::<f32>() / SECTIONS as f32)),
        call: call_out(r),
    }
}

/// **A brow pane**: its model by the scope ([`BROW_DOLL`]; the flat
/// schematic there where it has no 3D model), its words and bars outward of
/// it, its state words along its foot. The left pane's own Mech: its name
/// toward the scope, its heat and armour. The right pane's target: its
/// name, its range and relation, the moment's call-out, its armour; with no
/// target the mission's first lines. Each pane's outer top corner is cut
/// away by the glass (`cockpit_kit.BROW_CUT`: 160 of these units in from
/// the end, 90 down it), and nothing is drawn there.
pub fn brow_pane(c: &mut Canvas<'_>, v: &BrowPaneView) {
    let [w, h] = BROW_PANE;
    let mut p = pen(c, w, v.dim);
    let mut x = 37.0;
    while x < w {
        p.line([x, 0.0], [x, h], 0.6, FAINT);
        x += 37.0;
    }
    let mut y = 37.0;
    while y < h {
        p.line([0.0, y], [w, y], 0.6, FAINT);
        y += 37.0;
    }
    p.corners([6.0, 6.0, w - 6.0, h - 6.0], 14.0, 1.8);
    let right = v.part == Part::Right;
    let [dx, dy, dw, dh] = brow_doll(v.part);
    // The flat schematic, where no 3D model stands: a figure 1.2 of its
    // height across, as tall as its rectangle is wide enough for.
    let tall = dh.min(dw / 1.2);
    let (figure_x, figure_y) = (dx + dw / 2.0, dy + (dh - tall) / 2.0);
    let (x0, x1) = if right {
        (BROW_WORDS[0], w - BROW_WORDS[1])
    } else {
        (BROW_WORDS[1], w - BROW_WORDS[0])
    };
    match &v.face {
        Face::Own {
            name,
            sections,
            heat,
            heat_colour,
            armour,
        } => {
            p.fitted([x1, 32.0], 16.0, name, 190.0, WHITE, Align::Right);
            if !v.modelled {
                schematic(&mut p, figure_x, figure_y, tall, sections, None);
            }
            card_rows(&mut p, (*heat, *heat_colour), *armour, x0, x1, 94.0);
        }
        Face::Target { target, mission } => {
            let mut lines_from = 60.0;
            if let Some(call) = &v.call {
                call_box(&mut p, [x0, 60.0, x0 + 252.0, 110.0], call);
                lines_from = 130.0;
            }
            if let Some((name, range, sections)) = target {
                p.fitted([x0, 32.0], 16.0, name, 196.0, WHITE, Align::Left);
                p.fitted([x0, 50.0], 12.0, range, 226.0, INK, Align::Left);
                if let Some(sections) = sections.as_ref().filter(|_| !v.modelled) {
                    schematic(
                        &mut p,
                        figure_x,
                        figure_y,
                        tall,
                        sections,
                        v.call.as_ref().and_then(|c| c.points_at),
                    );
                }
                if let Some(armour) = v.armour {
                    let share = armour as f32 / 200.0;
                    p.text([x0, 134.0], 12.0, "ARMOUR", INK, Align::Left);
                    p.bar(
                        [x0 + 58.0, 124.0, x1 - 40.0, 136.0],
                        share,
                        armour_colour(share),
                    );
                    p.text(
                        [x1, 135.0],
                        13.0,
                        &format!("{}%", armour / 2),
                        WHITE,
                        Align::Right,
                    );
                }
            } else {
                p.text([x0, 32.0], 16.0, "NO TARGET", shade(INK, 0.6), Align::Left);
                let room = ((166.0 - lines_from) / 20.0) as usize;
                for (i, (line, colour)) in mission.iter().take(room).enumerate() {
                    let y = lines_from + i as f32 * 20.0;
                    p.fitted([x0, y], 12.0, line, x1 - x0, *colour, Align::Left);
                }
            }
        }
    }
    let mut x = x0;
    for (word, colour) in &v.chips {
        let wide = p.width(12.0, word) + 20.0;
        let r = [x, 158.0, x + wide, 182.0];
        p.fill(r, 2.5, shade(*colour, 0.14));
        p.frame(r, 1.4, 2.5, *colour);
        p.text([x + wide / 2.0, 175.0], 12.0, word, WHITE, Align::Centre);
        x += wide + 8.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instrument::GlyphAtlas;

    /// A wing's canvas in the Timber Wolf's atlas: the page's 386 rows and
    /// its shoulder's 96 over them.
    const WING: (u32, u32) = (512, 482);
    use mercs_render::hud::{
        Contact, Incoming, LANCE_NAME, Lancemate, NavMark, SectionState, TARGET_NAME, TargetKind,
        TargetState,
    };

    fn readings() -> Readings {
        crate::cockpit_instruments::test_readings(HudState::default())
    }

    fn whole() -> [SectionState; SECTIONS] {
        [SectionState {
            armour: 1.0,
            internal: 1.0,
            ..SectionState::default()
        }; SECTIONS]
    }

    fn mate(point: u8, destroyed: bool) -> Lancemate {
        Lancemate {
            point,
            chassis: [b'A'; LANCE_NAME],
            pilot: [b'B'; LANCE_NAME],
            health: 0.8,
            order: LanceOrder::Formation,
            engage_at_will: false,
            destroyed,
        }
    }

    fn target(sections: [SectionState; SECTIONS]) -> TargetState {
        TargetState {
            relation: Relation::Enemy,
            kind: TargetKind::Actor,
            name: [b'T'; TARGET_NAME],
            distance_units: 41_200.0,
            screen: None,
            sections: Some(sections),
            destroyed: false,
            identified: false,
        }
    }

    fn drawn(size: (u32, u32), draw: impl FnOnce(&mut Canvas<'_>)) -> usize {
        let mut atlas = GlyphAtlas::new();
        let mut canvas = Canvas::new(size, &mut atlas);
        draw(&mut canvas);
        canvas.instances.len()
    }

    /// **What a target carries is not said before it is scanned**: the wing's
    /// inspection page and the keypad's scratchpad wrote a held target's
    /// contents in green from the moment it was held (`tra3scn1`'s trucks said
    /// AMMUNITION, FOOD and SPARE PARTS from any distance, in the Timber Wolf's
    /// own cockpit). Unscanned, both say NOT SCANNED, whatever it carries.
    #[test]
    fn a_targets_contents_wait_for_its_scan() {
        use mercs_render::hud::Inspection;
        let mut r = readings();
        r.hud.target = Some(target(whole()));
        let mut contents = [0; TARGET_NAME];
        contents[..10].copy_from_slice(b"Ammunition");
        let scan = |identified, out_of_range| {
            let mut r = r.clone();
            r.hud.target.as_mut().unwrap().identified = identified;
            r.hud.inspection = Some(Inspection {
                name: [b'T'; TARGET_NAME],
                contents,
                out_of_range,
            });
            let (_, _, pad, ink) = pad_view(&r).target.unwrap();
            let (page, page_ink) = inspected(&r.hud, "CONTENTS").unwrap();
            assert_eq!(ink, page_ink);
            (pad, page, ink)
        };
        let plain = || "NOT SCANNED".to_owned();
        assert_eq!(scan(false, false), (plain(), plain(), AMBER));
        let missed = || "OUT OF RANGE".to_owned();
        assert_eq!(scan(false, true), (missed(), missed(), RED));
        let (pad, page, ink) = scan(true, false);
        assert!(pad.starts_with("SCANNED   AMMUNITION"), "{pad}");
        assert!(page.starts_with("CONTENTS  AMMUNITION"), "{page}");
        assert_eq!(ink, GREEN);
    }

    /// The own Mech's boxes and the DMG page's per cents are the figure's: a
    /// leg at 40 % of its structure behind whole armour reads 40 %.
    #[test]
    fn the_own_card_shows_a_leg_hurt_behind_its_armour() {
        let mut hud = HudState::default();
        for section in &mut hud.sections {
            (section.armour, section.internal) = (1.0, 1.0);
        }
        assert_eq!(own_condition(&hud), [200; SECTIONS]);
        hud.sections[6].internal = 0.4;
        hud.sections[2].armour = 0.3;
        let shown = own_condition(&hud);
        assert_eq!((shown[6], shown[2], shown[7]), (80, 60, 200));
    }

    #[test]
    fn the_solo_band_starts_with_weapons_and_the_target_on_tac() {
        let mut r = readings();
        r.hud.target = Some(target(whole()));
        let pages = band_pages(&r, LOOK);
        assert_eq!(pages[2].page, Page::Wpn);
        assert!(!pages[2].pinned);
        assert_eq!(with_wings(&pages), [false, false]);
        let dolls = band_dolls_in(Part::Centre, &r, (1024, 438), MfdLayout::CardsTop);
        assert!(dolls.iter().any(|(card, _)| *card == 1));
        r.band_steps[2] = 3;
        let right = band_pages(&r, LOOK)[2];
        assert_eq!(right.page, Page::Tgt);
        assert!(right.pinned);
        assert!(with_wings(&band_pages(&r, LOOK))[1]);
    }

    /// **The band chooses the lance's page while the pilot has a lancemate
    /// standing**, weapons (or systems) alone; a step pins the
    /// next page round its ring, and the key of a pinned page is full, a
    /// chosen one's dimmer, a command's as authored.
    #[test]
    fn the_band_chooses_the_lance_with_a_lancemate_and_a_step_pins() {
        let mut r = readings();
        assert_eq!(chosen(Part::Right, &r.hud, LOOK), Page::Wpn);
        assert_eq!(chosen(Part::Left, &r.hud, LOOK), Page::Sys);
        r.hud.lance[0] = Some(mate(2, true));
        assert_eq!(
            chosen(Part::Right, &r.hud, LOOK),
            Page::Wpn,
            "a lost lancemate is no lance"
        );
        r.hud.lance[1] = Some(mate(3, false));
        assert_eq!(chosen(Part::Right, &r.hud, LOOK), Page::Lance);
        let left = Look {
            lance_on_right: false,
            ..LOOK
        };
        assert_eq!(chosen(Part::Left, &r.hud, left), Page::Lance);
        assert_eq!(chosen(Part::Right, &r.hud, left), Page::Wpn);
        let pages = band_pages(&r, LOOK);
        assert_eq!(pages.map(|s| s.page), [Page::Sys, Page::Tac, Page::Lance]);
        assert!(pages.iter().all(|s| !s.pinned));
        r.band_steps = [0, 1, 1];
        let pages = band_pages(&r, LOOK);
        assert_eq!(pages.map(|s| s.page), [Page::Sys, Page::Map, Page::Tgt]);
        assert!(pages[2].pinned);
        assert_eq!(key_light("TGT", &pages), KeyLight::Pinned);
        assert_eq!(key_light("SYS", &pages), KeyLight::Chosen);
        assert_eq!(key_light("HEAT", &pages), KeyLight::Off);
        assert_eq!(key_light("NEXT", &pages), KeyLight::Command);
        r.band_steps = [0, 0, 4];
        assert_eq!(band_pages(&r, LOOK)[2].page, Page::Lance, "round the ring");
    }

    /// **The TAC page stands its two 3D models in its side columns**, the
    /// own Mech's clear of its rows and the target's clear of the call-out;
    /// the MAP page has no columns and no models.
    #[test]
    fn the_tac_page_stands_its_models_in_its_columns() {
        let mut r = readings();
        let mfd = (1024, 438);
        let dolls = band_dolls_in(Part::Centre, &r, mfd, MfdLayout::Columns);
        let [(0, own), (1, target)] = dolls[..] else {
            panic!("the TAC page's two: {dolls:?}");
        };
        assert!(own[0] >= 0.0 && own[0] + own[2] <= COLUMN, "{own:?}");
        assert!(own[1] + own[3] <= 288.0, "above the rows: {own:?}");
        assert!(
            target[0] >= MFD_W - COLUMN && target[0] + target[2] <= MFD_W,
            "{target:?}"
        );
        assert!(
            target[1] + target[3] <= 312.0,
            "above the call-out: {target:?}"
        );
        r.band_steps = [0, 1, 0];
        assert_eq!(band_pages(&r, LOOK)[1].page, Page::Map);
        for layout in [MfdLayout::Columns, MfdLayout::CardsTop] {
            assert!(band_dolls_in(Part::Centre, &r, mfd, layout).is_empty());
        }
    }

    /// A hostile Mech on the map, `east` and `north` of the own one in the
    /// legs' frame.
    fn hostile(east: f32, north: f32) -> Contact {
        Contact {
            east,
            north,
            relation: Relation::Enemy,
            is_target: false,
            kind: TargetKind::Actor,
            facing_degrees: None,
            id: 1,
        }
    }

    /// The MFD's page drawn on the CPU over nothing, 1024 by 438.
    fn picture(r: &Readings) -> Vec<[u8; 4]> {
        let mut atlas = GlyphAtlas::new();
        let (instances, panels) = {
            let mut c = Canvas::new((1024, 438), &mut atlas);
            mfd(&mut c, &mfd_view(r, &Mechs::default(), LOOK));
            (std::mem::take(&mut c.instances), c.panels.clone())
        };
        let mut frame = vec![[0u8; 4]; 1024 * 438];
        crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, 1024);
        frame
    }

    /// **The band's map stands up on the torso** (the owner, 2026-11-01),
    /// as the Inner Sphere's radar does: with the torso twisted to the left
    /// or the right, a contact, a nav point and an incoming missile dead
    /// ahead of the legs stand the twist clockwise of the map's up, the
    /// legs' bearing; untwisted, straight up. HDG is the torso's heading.
    #[test]
    fn the_map_stands_up_on_the_torso() {
        let mechs = Mechs::default();
        let mut r = readings();
        r.hud.radar_range = 69_000.0;
        r.hud.heading_degrees = -10.0;
        r.hud.contacts[0] = Some(hostile(0.0, 20_000.0));
        r.hud.nav_points[0] = Some(NavMark {
            east: 0.0,
            north: 25_000.0,
            name: [0; TARGET_NAME],
            reached: false,
            is_target: false,
        });
        r.hud.incoming[0] = Some(Incoming {
            east: 0.0,
            north: 3_000.0,
            distance: 30_000.0,
        });
        // Clockwise from the map's up, its pixels running down.
        let bearing = |at: [i32; 2]| (at[0] as f32).atan2(-at[1] as f32).to_degrees();
        for twist in [0.0f32, 30.0, -45.0] {
            r.hud.torso_twist_degrees = twist;
            let v = mfd_view(&r, &mechs, LOOK);
            for at in [v.map.marks[0].at, v.map.navs[0].at] {
                assert!((bearing(at) - twist).abs() < 0.5, "twist {twist}: {at:?}");
            }
            let [east, north] = v.map.incoming[0];
            let missile = (east as f32).atan2(north as f32).to_degrees();
            assert!((missile - twist).abs() < 0.5, "twist {twist}: {missile}");
            assert_eq!(v.map.twist, twist as i32, "the legs' bearing");
            let torso = (10.0 - twist).rem_euclid(360.0).round() as i32;
            assert_eq!(v.heading, torso, "twist {twist}");
        }
    }

    /// **The map shows through B's cards at half its strength** (the
    /// owner, 2026-11-01: "the map details dulled 50% specifically behind
    /// the cards"): a hostile contact under the own Mech's card, drawn on
    /// the CPU, stands off the page's ground by half what it does on the
    /// MAP page, where nothing covers it; the cards keep their frames.
    #[test]
    fn the_map_shows_through_the_cards_at_half() {
        let mut r = readings();
        r.hud.radar_range = 69_000.0;
        let g = cards(MfdLayout::CardsTop).expect("B1");
        assert_eq!(cards(LOOK.mfd_layout), Some(g), "B1 is the TAC page's");
        // The own Mech's place on the map is (512, 352), a pixel 100 units:
        // the contact at (40, 200), inside the own card, clear of its words,
        // its model's rectangle and its bars.
        let (x, y) = (40.0, 200.0);
        assert!(x > g.own[0] && x < g.own[2] && y > g.own[1] && y < g.own[3]);
        let mut with = r.clone();
        with.hud.contacts[0] = Some(hostile((x - 512.0) * 100.0, (352.0 - y) * 100.0));
        let most = |a: &[[u8; 4]], b: &[[u8; 4]]| {
            let mut most = 0;
            for py in g.own[1] as usize..g.own[3] as usize {
                for px in g.own[0] as usize..g.own[2] as usize {
                    let k = py * 1024 + px;
                    most = most.max((i32::from(a[k][0]) - i32::from(b[k][0])).abs());
                }
            }
            most
        };
        let tac = most(&picture(&with), &picture(&r));
        r.band_steps = [0, 1, 0];
        with.band_steps = [0, 1, 0];
        let map = most(&picture(&with), &picture(&r));
        assert!(map > 200, "the contact on the MAP page: {map}");
        let share = tac as f32 / map as f32;
        assert!((0.4..0.6).contains(&share), "{tac} of {map} under the card");
    }

    /// **The map carries the ground's contours** (the owner, 2026-11-01),
    /// on the TAC page and the MAP page alike, in the band's blue: drawn as
    /// lines where the canvas draws no maps (the CPU's, here).
    #[test]
    fn the_map_carries_the_grounds_contours() {
        let heights = crate::topography::Heights::from_support(
            &crate::topography::tests::hill_and_building(),
        )
        .expect("a grid");
        let mut r = readings();
        r.hud.radar_range = 40_000.0;
        let mut on_ground = r.clone();
        on_ground.ground = Some(crate::topography::Ground {
            heights: std::sync::Arc::new(heights),
            at: [0.0, -8_000.0],
            forward: [0.0, 1.0],
        });
        for steps in [[0, 0, 0], [0, 1, 0]] {
            r.band_steps = steps;
            on_ground.band_steps = steps;
            let lines = |r: &Readings| {
                let mut atlas = GlyphAtlas::new();
                let mut c = Canvas::new((1024, 438), &mut atlas);
                mfd(&mut c, &mfd_view(r, &Mechs::default(), LOOK));
                c.instances
                    .iter()
                    .filter(|i| {
                        i.colour[..3] == CONTOUR[..3]
                            && [CONTOUR[3], CONTOUR_STRONG[3]].contains(&i.colour[3])
                    })
                    .count()
            };
            assert_eq!(lines(&r), 0, "{steps:?}: no ground, no contours");
            assert!(lines(&on_ground) > 20, "{steps:?}: {}", lines(&on_ground));
        }
    }

    /// **B's cards keep their pieces in place**, each placing: a model
    /// inside its card, the call-out clear of the target's card, the
    /// weapons along the foot between the cards, everything on the display.
    #[test]
    fn b_keeps_its_models_in_their_cards() {
        let inside = |doll: [f32; 4], card: [f32; 4]| {
            doll[0] >= card[0]
                && doll[1] >= card[1]
                && doll[0] + doll[2] <= card[2]
                && doll[1] + doll[3] <= card[3]
        };
        let apart =
            |a: [f32; 4], b: [f32; 4]| a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1];
        for layout in [MfdLayout::CardsTop, MfdLayout::CardsLow, MfdLayout::Strips] {
            let g = cards(layout).expect("a B placing");
            assert!(inside(g.own_doll, g.own), "{layout:?} own");
            assert!(inside(g.target_doll, g.target), "{layout:?} target");
            assert!(apart(g.call, g.target), "{layout:?} call-out");
            assert!(apart(g.own, g.target), "{layout:?} cards");
            assert!(
                g.foot[0] >= g.own[2] && g.foot[1] <= g.target[0],
                "{layout:?} foot"
            );
            for r in [g.own, g.target, g.call] {
                assert!(r[0] >= 0.0 && r[2] <= MFD_W && r[1] >= 0.0 && r[3] <= MFD_H);
            }
        }
        assert_eq!(cards(MfdLayout::Columns), None);
    }

    /// **The heat bars**: blue under 50%, yellow (or the board's amber) to
    /// 75%, red from there, and flashing over the critical level.
    #[test]
    fn the_heat_bars_turn_yellow_then_red_and_flash_when_critical() {
        let mut r = readings();
        let amber = Look {
            heat_yellow: false,
            ..LOOK
        };
        for (heat, colour) in [(30.0, BLUE), (60.0, YELLOW), (78.0, RED)] {
            r.hud.heat = heat;
            assert_eq!(heat_bars_view(&r, LOOK).colour, colour, "{heat}");
            assert!(heat_bars_view(&r, LOOK).shown);
        }
        r.hud.heat = 60.0;
        assert_eq!(heat_bars_view(&r, amber).colour, AMBER);
        r.hud.heat = 85.0;
        let shown: std::collections::BTreeSet<bool> = (0..200)
            .map(|t| {
                r.tick = t;
                heat_bars_view(&r, LOOK).shown
            })
            .collect();
        if !crate::graphics_settings::reduce_flashing() {
            assert_eq!(shown.len(), 2, "critical flashes");
        }
    }

    /// **The jets' indicator**: green firing, amber firing under the
    /// warning level, red for [`JETS_SPENT_SECONDS`] after the fuel runs
    /// out under the jets, then gone; and nothing for a chassis without.
    #[test]
    fn the_jets_show_firing_low_and_spent_for_a_few_seconds() {
        let mut r = readings();
        assert_eq!(jets(&r), Jets::Off, "no jets");
        r.hud.jump_fuel = Some(0.8);
        assert_eq!(jets(&r), Jets::Off);
        r.jets_firing = true;
        assert_eq!(jets(&r), Jets::Firing);
        r.hud.jump_fuel = Some(jets_low_share() - 0.01);
        assert_eq!(jets(&r), Jets::Low);
        let mut watch = JetsWatch::default();
        assert_eq!(watch.step(true, Some(0.01), 100), None);
        assert_eq!(watch.step(false, Some(0.0), 101), Some(101));
        r.jets_firing = false;
        r.hud.jump_fuel = Some(0.0);
        r.jets_spent_at = Some(101);
        r.tick = 101 + 100;
        assert_eq!(jets(&r), Jets::Spent);
        r.tick = 101 + (JETS_SPENT_SECONDS * TICKS_PER_SECOND) as i32 + 1;
        assert_eq!(jets(&r), Jets::Off, "the hold ends");
        assert_eq!(
            watch.step(true, Some(0.1), 900),
            None,
            "firing again clears it"
        );
        let mut watch = JetsWatch::default();
        watch.step(false, Some(0.5), 10);
        assert_eq!(
            watch.step(false, Some(0.0), 11),
            None,
            "not spent unless it was firing"
        );
    }

    /// **The alerts by relevance**: incoming missiles and the shutdown at
    /// the MFD's top, the jets' indicator and LOCKED ON on the wings' inner
    /// ends, the lock on the guided weapons.
    #[test]
    fn the_alerts_take_their_places() {
        let mechs = Mechs::default();
        let mut r = readings();
        r.hud.incoming[0] = Some(Incoming {
            east: 100.0,
            north: 3000.0,
            distance: 38_000.0,
        });
        r.hud.heat_warning = HeatWarning::Imminent;
        r.hud.shutdown_in_s = Some(3.6);
        r.hud.heat = 90.0;
        let tick = (0..400).find(|&t| {
            r.tick = t;
            blink_of(&r)
        });
        r.tick = tick.unwrap();
        let v = mfd_view(&r, &mechs, LOOK);
        assert_eq!(v.map.incoming.len(), 1);
        assert_eq!(v.incoming_m, 380);
        assert_eq!(v.shutdown, Some(36));
        assert!(v.jets.is_none(), "the jets stand on the wing tonight");
        r.hud.jump_fuel = Some(0.5);
        r.jets_firing = true;
        r.hud.locked_on = Some([0.0, 1.0]);
        let left = wing_view(Part::Left, &r, &mechs, LOOK);
        assert_eq!(left.jets, Some((Jets::Firing, 100)));
        assert!(!left.locked_on);
        let right = wing_view(Part::Right, &r, &mechs, LOOK);
        assert!(right.locked_on && right.jets.is_none());
        let in_mfd = Look {
            jets_on_wing: false,
            ..LOOK
        };
        assert!(mfd_view(&r, &mechs, in_mfd).jets.is_some());
        assert!(wing_view(Part::Left, &r, &mechs, in_mfd).jets.is_none());
        assert!(guided(b"LRM20\0\0\0") || mercs_sim::weapon_catalog::index_of("LRM20").is_none());
        r.hud.lock_progress = 0.5;
        assert_eq!(lock_show(&r, true), LockShow::Earning(100));
        r.hud.lock_progress = 1.0;
        assert_eq!(lock_show(&r, false), LockShow::Made(false));
    }

    /// **The call-out takes the moment's item**: the own Mech's breach
    /// first, then the target's weakest section once nearly through.
    #[test]
    fn the_call_out_takes_the_moments_item() {
        let mut r = readings();
        r.hud.sections = whole();
        assert_eq!(call_out(&r), None);
        let mut sections = whole();
        sections[4].armour = 0.08;
        r.hud.target = Some(target(sections));
        let call = call_out(&r).expect("a call-out");
        assert_eq!(call.head, "LEFT ARM  8%");
        assert_eq!(call.points_at, Some(4));
        r.hud.sections[3].armour = 0.0;
        r.hud.sections[3].internal = 0.4;
        assert_eq!(call_out(&r).unwrap().head, "OWN RIGHT TORSO BREACHED");
        r.hud.sections[3].internal = 0.0;
        assert_eq!(
            call_out(&r).unwrap().head,
            "LEFT ARM  8%",
            "a lost section is not the moment's"
        );
    }

    /// **Every page draws, calm and in a fight**, at the band's sizes, and
    /// its view moves with what it draws.
    #[test]
    fn every_page_draws_calm_and_in_a_fight() {
        let mechs = Mechs::default();
        let calm = readings();
        let mut fight = readings();
        fight.hud.sections = whole();
        fight.hud.heat = 62.0;
        fight.hud.lance[0] = Some(mate(2, false));
        fight.hud.target = Some(target(whole()));
        fight.hud.incoming[0] = Some(Incoming {
            east: -10.0,
            north: 500.0,
            distance: 52_000.0,
        });
        fight.radio.receiving = true;
        for r in [&calm, &fight] {
            assert!(drawn((1024, 438), |c| mfd(c, &mfd_view(r, &mechs, LOOK))) > 20);
            for step in 0..6u8 {
                let mut r = r.clone();
                r.band_steps = [step, step, step];
                assert!(drawn((1024, 438), |c| mfd(c, &mfd_view(&r, &mechs, LOOK))) > 20);
                for part in [Part::Left, Part::Right] {
                    let v = wing_view(part, &r, &mechs, LOOK);
                    assert!(drawn(WING, |c| wing(c, &v)) > 10, "{part:?} {:?}", v.page);
                }
            }
            assert!(drawn((576, 200), |c| standby(c, &standby_view(r))) > 5);
            assert!(drawn((512, 256), |c| stack(c, &stack_view(r, &mechs))) > 5);
            assert!(drawn((360, 86), |c| pad(c, &pad_view(r))) > 2);
            for i in 0..4 {
                assert!(drawn((128, 115), |c| stack_legend(c, i, i == 1, false)) > 2);
            }
        }
        let mut hotter = fight.clone();
        hotter.hud.heat = 70.0;
        assert_ne!(
            wing_view(Part::Left, &fight, &mechs, LOOK),
            wing_view(Part::Left, &hotter, &mechs, LOOK)
        );
        assert_ne!(
            mfd_view(&fight, &mechs, LOOK),
            mfd_view(&hotter, &mechs, LOOK)
        );
    }

    /// **The band's frame meets at its seams** (the owner, 2026-11-01: the
    /// map across the band, its seams lined up): measured from the Timber
    /// Wolf's package, each screen's corners (its faces' azimuths and
    /// elevations about the eye, at the MFD's pixels a degree) are where
    /// [`BAND`] has them, to a tenth of a pixel; the wings' inner edges are
    /// the MFD's sides and their feet its foot, so a line crossing a seam
    /// carries on. The package's screens are even in azimuth and elevation
    /// (each face's corner where its UV puts it).
    ///
    /// **The shoulders** (the owner, 2026-11-01): each wing's screen climbs
    /// from its top to the MFD's top corner along the glass's step (eased
    /// over 2.4 degrees out from the seam, `cockpit_kit.clan_band`), its
    /// column at the seam the MFD's whole side; nothing of it stands above
    /// that cut, and its canvas is the page's 386 rows under the shoulder's
    /// 96.
    #[test]
    fn the_band_frame_meets_at_its_seams() {
        let interior = crate::remake_cockpit::load(&crate::remake::root().join("timbrwlf"))
            .expect("it validates")
            .expect("it has one");
        // A screen's faces' azimuths and elevations, degrees, and how far
        // each strays from the line its UV puts it on.
        let measured = |name: &str| {
            let r = interior.screens[name];
            let mut lo = [f32::MAX; 2];
            let mut hi = [f32::MIN; 2];
            let mut corners = Vec::new();
            for v in &interior.vertices {
                // The screens' faces; their decals' rows run down, the
                // package's rectangles up.
                let [u, w] = [v.decal[0], 1.0 - v.decal[1]];
                if v.word & 0xFF != 16
                    || u < r[0] - 1e-4
                    || u > r[2] + 1e-4
                    || w < r[1] - 1e-4
                    || w > r[3] + 1e-4
                {
                    continue;
                }
                let [x, y, z] = v.position;
                // The archive's axes: x the Mech's own left, z ahead.
                let angles = [(-x).atan2(z).to_degrees(), y.atan2(x.hypot(z)).to_degrees()];
                for k in 0..2 {
                    lo[k] = lo[k].min(angles[k]);
                    hi[k] = hi[k].max(angles[k]);
                }
                corners.push((
                    [(u - r[0]) / (r[2] - r[0]), (w - r[1]) / (r[3] - r[1])],
                    angles,
                ));
            }
            assert!(corners.len() > 100, "{name}: {}", corners.len());
            for ([s, t], [az, el]) in &corners {
                let straying = (az - (lo[0] + s * (hi[0] - lo[0])))
                    .abs()
                    .max((el - (lo[1] + t * (hi[1] - lo[1]))).abs());
                assert!(straying < 0.01, "{name}: even in angle, {straying}");
            }
            (lo, hi, corners.into_iter().map(|c| c.1).collect::<Vec<_>>())
        };
        let ([a0, e0], [a1, e1], _) = measured("SCREEN_dash_centre");
        let (per_az, per_el) = (MFD_W / (a1 - a0), MFD_H / (e1 - e0));
        let in_band = |lo: [f32; 2], hi: [f32; 2]| {
            [
                (lo[0] - a0) * per_az,
                (e1 - hi[1]) * per_el,
                (hi[0] - a0) * per_az,
                (e1 - lo[1]) * per_el,
            ]
        };
        for (k, name) in [
            "SCREEN_dash_left",
            "SCREEN_dash_centre",
            "SCREEN_dash_right",
        ]
        .into_iter()
        .enumerate()
        {
            let (lo, hi, _) = measured(name);
            let at = in_band(lo, hi);
            for i in 0..4 {
                assert!(
                    (at[i] - BAND[k][i]).abs() < 0.1,
                    "{name}: {at:?} against {:?}",
                    BAND[k]
                );
            }
        }
        assert_eq!(BAND[0][2], BAND[1][0], "the left seam");
        assert_eq!(BAND[1][2], BAND[2][0], "the right seam");
        assert!(BAND.iter().all(|r| r[3] == MFD_H), "the feet level");
        // A point of the band on either side of a seam lands on the canvas
        // edge it shares: the left wing's right edge, the MFD's left.
        let wing = WING;
        let on = |part, size, x: f32, y: f32| band_rect_on(part, size, [x, y, 0.0, 0.0]);
        assert!((on(Part::Left, wing, 0.0, 300.0)[0] - 512.0).abs() < 1e-3);
        assert!(on(Part::Centre, (1024, 438), 0.0, 300.0)[0].abs() < 1e-3);
        assert!((on(Part::Right, wing, MFD_W, MFD_H)[1] - 482.0).abs() < 1e-3);
        assert!(on(Part::Right, wing, MFD_W, MFD_H)[0].abs() < 1e-3);
        // **The shoulders**: each wing's top along the step, in the band's
        // frame, column by column.
        let shoulder = 2.4 * per_az;
        let cut = |out: f32| {
            let t = (out / shoulder).clamp(0.0, 1.0);
            WING_STEP * t * t * (3.0 - 2.0 * t)
        };
        let mut outlines = Vec::new();
        for (part, name, seam) in [
            (Part::Left, "SCREEN_dash_left", 0.0),
            (Part::Right, "SCREEN_dash_right", MFD_W),
        ] {
            let r = interior.screens[name];
            let (w, h) = interior.decals.dimensions();
            let size = (
                ((r[2] - r[0]) * w as f32).round() as u32,
                ((r[3] - r[1]) * h as f32).round() as u32,
            );
            assert_eq!(size, WING, "{name}'s canvas");
            assert_eq!(page_top(part, size), 96.0, "{name}'s page");
            let (_, _, corners) = measured(name);
            let mut columns = std::collections::BTreeMap::<i32, (f32, f32, f32)>::new();
            for [az, el] in corners {
                let (x, y) = ((az - a0) * per_az, (e1 - el) * per_el);
                let out = (x - seam).abs();
                assert!(y > cut(out) - 0.1, "{name}: above the cut at {x}, {y}");
                let c =
                    columns
                        .entry((x * 100.0).round() as i32)
                        .or_insert((out, f32::MAX, f32::MIN));
                c.1 = c.1.min(y);
                c.2 = c.2.max(y);
            }
            let mut stepped = 0;
            let mut outline: Vec<[f32; 3]> =
                columns.into_values().map(|c| [c.0, c.1, c.2]).collect();
            outline.sort_by(|a, b| a[0].total_cmp(&b[0]));
            outlines.push(outline.clone());
            for [out, top, foot] in outline {
                assert!(
                    (top - cut(out)).abs() < 0.1,
                    "{name}: its top {top} at {out} out, the cut's {}",
                    cut(out)
                );
                assert!((foot - MFD_H).abs() < 0.1, "{name}: its foot {foot}");
                stepped += usize::from(out > 0.1 && out < shoulder - 0.1);
            }
            assert!(stepped >= 8, "{name}: {stepped} columns through the step");
        }
        // **The shoulders mirror each other** (the owner, 2026-11-01): the
        // same columns out from each seam, the same tops and feet, to a
        // tenth of a pixel; and the band's frame takes a point of one
        // wing and its reflection about the band's middle to mirrored
        // pixels of their canvases.
        let [left, right] = [&outlines[0], &outlines[1]];
        assert_eq!(left.len(), right.len(), "the shoulders' columns");
        for (l, r) in left.iter().zip(right) {
            assert!(
                (0..3).all(|i| (l[i] - r[i]).abs() < 0.1),
                "the left's {l:?} against the right's {r:?}"
            );
        }
        for (x, y) in [(-3.0, 1.0), (-20.0, 30.0), (-47.0, 87.0), (-300.0, 200.0)] {
            let [lx, ly, _, _] = band_rect_on(Part::Left, WING, [x, y, 0.0, 0.0]);
            let [rx, ry, _, _] = band_rect_on(Part::Right, WING, [MFD_W - x, y, 0.0, 0.0]);
            assert!(
                (lx - (512.0 - rx)).abs() < 1e-3 && (ly - ry).abs() < 1e-3,
                "{x}, {y}"
            );
        }
    }

    /// **The wings take the cards they show** (the owner, 2026-11-01): the
    /// left wing's DMG takes the own Mech's card off the MFD, the right
    /// wing's TGT and INSP the target's; any other page gives it back. A
    /// card a wing has is gone from the MFD and its model stands on the
    /// wing, where it lands; settled, nothing is on its way.
    #[test]
    fn the_wings_take_the_cards_they_show() {
        use Page::{Dmg, Heat, Insp, Lance, Log, Msn, Sys, Tgt, Wpn};
        for page in [Sys, Heat, Log, Msn] {
            assert_eq!(carries(Part::Left, page), None, "{page:?}");
        }
        assert_eq!(carries(Part::Left, Dmg), Some(0));
        for page in [Lance, Wpn] {
            assert_eq!(carries(Part::Right, page), None, "{page:?}");
        }
        assert_eq!(carries(Part::Right, Tgt), Some(1));
        assert_eq!(carries(Part::Right, Insp), Some(1));
        for page in ring(Part::Centre, LOOK) {
            assert_eq!(carries(Part::Centre, *page), None);
        }
        let mechs = Mechs::default();
        let mfd = (1024, 438);
        let wing = WING;
        let mut r = readings();
        r.hud.lance[0] = Some(mate(2, false));
        r.hud.target = Some(target(whole()));
        // The band's choice: SYS, TAC and the lance: both cards home.
        let pages = band_pages(&r, LOOK);
        assert_eq!([pages[0].page, pages[2].page], [Sys, Lance]);
        assert_eq!(with_wings(&pages), [false, false]);
        let both = band_dolls_in(Part::Centre, &r, mfd, MfdLayout::CardsTop);
        assert_eq!(both.iter().map(|d| d.0).collect::<Vec<_>>(), [0, 1]);
        // DMG on the left (two steps from SYS), TGT on the right (one from
        // the lance): both with their wings.
        r.band_steps = [2, 0, 1];
        let pages = band_pages(&r, LOOK);
        assert_eq!([pages[0].page, pages[2].page], [Dmg, Tgt]);
        assert_eq!(with_wings(&pages), [true, true]);
        let v = mfd_view(&r, &mechs, LOOK);
        assert!(v.ways.iter().all(|w| w.gone()), "{:?}", v.ways);
        assert!(band_dolls_in(Part::Centre, &r, mfd, MfdLayout::CardsTop).is_empty());
        for (part, k) in [(Part::Left, 0), (Part::Right, 1)] {
            let on = band_dolls_in(part, &r, wing, MfdLayout::CardsTop);
            assert_eq!(on, vec![(k, band_rect_on(part, wing, LANDING[k]))]);
            let [x, y, w, h] = on[0].1;
            assert!(
                x >= 0.0 && y >= page_top(part, wing) && x + w <= 512.0 && y + h <= 482.0,
                "{on:?}"
            );
            assert_eq!(wing_view(part, &r, &mechs, LOOK).on_its_way, None);
        }
        // INSP takes the target's too; a step on gives it back.
        r.band_steps = [3, 0, 3];
        let pages = band_pages(&r, LOOK);
        assert_eq!([pages[0].page, pages[2].page], [Log, Insp]);
        assert_eq!(with_wings(&pages), [false, true]);
        r.band_steps = [3, 0, 4];
        assert_eq!(with_wings(&band_pages(&r, LOOK)), [false, false]);
        // The MAP page has no cards: a wing's page has its model all the
        // same.
        r.band_steps = [2, 1, 0];
        assert!(band_dolls_in(Part::Centre, &r, mfd, MfdLayout::CardsTop).is_empty());
        assert_eq!(
            band_dolls_in(Part::Left, &r, wing, MfdLayout::CardsTop).len(),
            1
        );
    }

    /// **A card slides across in [`SWEEP_SECONDS`]** (the owner's choice),
    /// eased, from its MFD corner over the seam to where its wing's page
    /// carries its model, and back; a card on its way is drawn on both
    /// screens it spans and its model with it; the first frame is settled
    /// at once.
    #[test]
    fn a_card_slides_across_in_its_time() {
        // DMG on the left, the default WPN on the right.
        let mut r = readings();
        r.band_steps = [2, 0, 0];
        let pages = band_pages(&r, LOOK);
        let mut sweep = Sweep::default();
        assert_eq!(sweep.step(&pages, 1_000), [1.0, 0.0], "settled at once");
        r.band_steps = [3, 0, 0];
        let pages = band_pages(&r, LOOK);
        let ticks = (SWEEP_SECONDS * TICKS_PER_SECOND).round() as i32;
        let half = sweep.step(&pages, 1_000 + ticks / 2);
        assert!((half[0] - 0.5).abs() < 0.01, "{half:?}");
        assert_eq!(sweep.step(&pages, 1_000 + ticks + 2), [0.0, 0.0]);
        // Over half the way back from the wing, in the slide: the card spans
        // the seam; each screen draws its share of it and of its model.
        r.band_sweep = Some([0.55, 0.0]);
        let ways = passages(&r, &band_pages(&r, LOOK));
        assert!(!ways[0].settled() && !ways[0].out && ways[1].settled());
        let g = cards(MfdLayout::CardsTop).expect("B1");
        let (card, doll) = on_its_way(&g, 0, ways[0].share());
        assert!(card[0] < 0.0 && card[2] > 0.0, "across the seam: {card:?}");
        assert!(doll[0] < 0.0 && doll[0] + doll[2] > 0.0, "{doll:?}");
        let on_mfd = band_dolls_in(Part::Centre, &r, (1024, 438), MfdLayout::CardsTop);
        let on_wing = band_dolls_in(Part::Left, &r, WING, MfdLayout::CardsTop);
        assert_eq!((on_mfd[0].0, on_wing[0].0), (0, 0));
        assert!(on_mfd[0].1[0] < 0.0, "past the MFD's left: {on_mfd:?}");
        assert!(
            on_wing[0].1[0] + on_wing[0].1[2] > 512.0,
            "past the wing's right: {on_wing:?}"
        );
        // Its ends: home, and its model where the page's stands.
        assert_eq!(on_its_way(&g, 0, 0.0), (g.own, g.own_doll));
        assert_eq!(on_its_way(&g, 1, 1.0).1, LANDING[1]);
        // **Drop, then slide** (the owner, 2026-11-01): by the end of the
        // drop each card is at its landing's height and not yet moved
        // across; after it only across.
        for (k, home) in [(0, g.own_doll), (1, g.target_doll)] {
            let (_, dropped) = on_its_way(&g, k, DROP);
            assert_eq!(dropped[0], home[0], "{k}: not across yet");
            assert!((dropped[1] - LANDING[k][1]).abs() < 1e-3, "{k}: down");
            let (_, sliding) = on_its_way(&g, k, 0.8);
            assert!((sliding[1] - LANDING[k][1]).abs() < 1e-3, "{k}: stays down");
            assert!(sliding[0] != home[0], "{k}: across");
        }
        assert_eq!(chrome(0.5), 1.0);
        assert_eq!(chrome(1.0), 0.0);
        // Drawn on the wing it crosses: more than the page alone.
        let mechs = Mechs::default();
        let on_way = wing_view(Part::Left, &r, &mechs, LOOK);
        assert!(on_way.on_its_way.is_some());
        let mut settled = r.clone();
        settled.band_sweep = None;
        let still = wing_view(Part::Left, &settled, &mechs, LOOK);
        assert!(still.on_its_way.is_none());
        assert!(drawn(WING, |c| wing(c, &on_way)) > drawn(WING, |c| wing(c, &still)));
    }

    /// **A card's way is in its screens' keys**: the MFD's view and the
    /// wing's it crosses change with each step of it, and not between.
    #[test]
    fn the_sweep_is_in_the_views_key() {
        let mechs = Mechs::default();
        let mut r = readings();
        r.hud.target = Some(target(whole()));
        r.band_steps = [0, 0, 0];
        let at = |share: f32| {
            let mut r = r.clone();
            r.band_sweep = Some([0.0, share]);
            (
                mfd_view(&r, &mechs, LOOK),
                wing_view(Part::Right, &r, &mechs, LOOK),
                wing_view(Part::Left, &r, &mechs, LOOK),
            )
        };
        let step = 1.0 / f32::from(SWEEP_STEPS);
        let (a, b) = (at(0.5), at(0.5 + step));
        assert_ne!(a.0, b.0, "the MFD's");
        assert_ne!(a.1, b.1, "the right wing's");
        assert_eq!(a.2, b.2, "the left wing has no card on its way");
        assert_eq!(at(0.5), at(0.5 + step * 0.3), "within a step");
    }

    /// **The map carries on across the wings** (the owner, 2026-11-01): a
    /// contact beyond the MFD's left edge shows on the left wing, the
    /// wing's map being the MFD's (its marks the same); under A the wings
    /// have none.
    #[test]
    fn the_map_carries_on_across_the_wings() {
        let mechs = Mechs::default();
        let mut r = readings();
        r.hud.radar_range = 69_000.0;
        let quiet = wing_view(Part::Left, &r, &mechs, LOOK);
        // 620 of the MFD's pixels left of its own Mech: the band's -108.
        r.hud.contacts[0] = Some(hostile(-620.0 * 100.0, 100.0 * 100.0));
        let v = wing_view(Part::Left, &r, &mechs, LOOK);
        let map = v.map.as_ref().expect("B1's band carries the map on");
        assert_eq!(*map, mfd_view(&r, &mechs, LOOK).map);
        let reds = |v: &WingView| {
            let mut atlas = GlyphAtlas::new();
            let mut c = Canvas::new(WING, &mut atlas);
            wing(&mut c, v);
            c.instances
                .iter()
                .filter(|i| i.colour[..3] == RED[..3])
                .count()
        };
        assert!(reds(&v) > reds(&quiet), "the contact on the wing");
        assert!(band_shown() > 1000.0, "the map asked for the whole band");
        assert!(map_wide(Page::Map, MfdLayout::Columns));
        assert!(!map_wide(Page::Tac, MfdLayout::Columns));
    }

    /// Every signal the bar reads, on at once: shut down by the heat, a
    /// cook-off due, missiles coming, overheated, the jets spent under them,
    /// an enemy's lock.
    fn everything() -> Readings {
        let mut r = readings();
        r.heat_shut_down = true;
        r.hud.lifecycle = Lifecycle::Shutdown;
        r.cook_off = true;
        r.hud.incoming[0] = Some(Incoming {
            east: 0.0,
            north: 3000.0,
            distance: 3000.0,
        });
        r.hud.heat = 85.0;
        r.hud.jump_fuel = Some(0.0);
        r.jets_spent_at = Some(r.tick - 10);
        r.hud.locked_on = Some([0.0, 1.0]);
        r
    }

    /// **The bar shows the highest that holds** ([`Bar`]'s order), state by
    /// state: each signal taken away in turn from the top, the next shows.
    #[test]
    fn the_bar_shows_the_highest_first() {
        let mut r = everything();
        let mut seen = vec![bar_state(&r, true)];
        r.heat_shut_down = false;
        r.hud.lifecycle = Lifecycle::Running;
        seen.push(bar_state(&r, true));
        seen.push(bar_state(&r, false));
        r.cook_off = false;
        seen.push(bar_state(&r, false));
        r.hud.incoming[0] = None;
        seen.push(bar_state(&r, false));
        // Over the caution band (65) and under the third threshold (80).
        r.hud.heat = 70.0;
        seen.push(bar_state(&r, false));
        r.jets_spent_at = None;
        r.jets_firing = true;
        r.hud.jump_fuel = Some(jets_low_share() / 2.0);
        seen.push(bar_state(&r, false));
        r.jets_firing = false;
        seen.push(bar_state(&r, false));
        r.hud.locked_on = None;
        seen.push(bar_state(&r, false));
        r.hud.heat = 0.0;
        seen.push(bar_state(&r, false));
        assert_eq!(seen, Bar::ALL[..10].to_vec());
        // MASTER WARNING and CAUTION are the Commando's: a section lost, a
        // weapon dry, the latch; a section struck, the override.
        let mut lost = readings();
        lost.hud.sections[2].destroyed = true;
        assert_eq!(bar_state(&lost, false), Bar::Warning);
        let mut latch = readings();
        latch.hud.heat_warning = HeatWarning::Imminent;
        assert_eq!(bar_state(&latch, false), Bar::Warning);
        let mut struck = readings();
        struck.hud.sections[4].internal = 0.6;
        assert_eq!(bar_state(&struck, false), Bar::Caution);
        let mut overridden = readings();
        overridden.hud.heat_warning = HeatWarning::Overridden;
        assert_eq!(bar_state(&overridden, false), Bar::Caution);
        // Each state's colour: the band's palette, the kit's blue all clear.
        let colour = |bar| {
            let [r, g, b, _] = bar_light(bar, 0.0, false, 1.0);
            [r, g, b]
        };
        assert_eq!(
            bar_light(Bar::Clear, 0.0, false, 1.0),
            [-1.0, -1.0, -1.0, 1.0]
        );
        for bar in [
            Bar::HeatShutdown,
            Bar::Critical,
            Bar::CookOff,
            Bar::Warning,
            Bar::JetsDry,
        ] {
            assert_eq!(colour(bar), linear(RED), "{bar:?}");
        }
        assert_eq!(colour(Bar::Caution), linear(YELLOW));
        assert_eq!(colour(Bar::JetsLow), linear(YELLOW));
        assert_eq!(colour(Bar::LockedOn), linear(AMBER));
        // Incoming swings amber to red: red at its peak, amber between.
        let peak = colour(Bar::Incoming);
        assert!(
            (0..3).all(|k| (peak[k] - linear(RED)[k]).abs() < 1e-6),
            "{peak:?}"
        );
        let [_, g, _, low] = bar_light(Bar::Incoming, INCOMING_PERIOD / 2.0, false, 1.0);
        assert!((g - linear(AMBER)[1]).abs() < 1e-5 && (low - PULSE_LOW).abs() < 1e-5);
        // Less flashing: no flash, the pulses held.
        for bar in Bar::ALL {
            let levels: Vec<f32> = (0..40)
                .map(|i| bar_light(bar, i as f32 * 0.05, true, 1.0)[3])
                .collect();
            assert!(
                levels.iter().all(|&l| l == levels[0]),
                "{bar:?}: {levels:?}"
            );
        }
    }

    /// **A critical hit flashes the bar for about three seconds**, from each
    /// new one: structure struck or a section lost since the last frame.
    /// Damage the first frame finds was already seen, and the same damage
    /// held does not flash again.
    #[test]
    fn a_critical_hit_flashes_the_bar_for_three_seconds() {
        let mut r = readings();
        r.hud.sections[2].internal = 0.5;
        let mut watch = BarWatch::default();
        assert_eq!(watch.look(&r).0, Bar::Caution, "already seen");
        r.tick += 1;
        assert_eq!(watch.look(&r).0, Bar::Caution, "held, no flash");
        r.hud.sections[2].internal = 0.45;
        r.tick += 1;
        let hit = r.tick;
        let (bar, seconds, power) = watch.look(&r);
        assert_eq!(
            (bar, seconds, power),
            (Bar::Critical, 0.0, 1.0),
            "lit at once"
        );
        assert_eq!(bar_light(bar, seconds, false, power)[3], 1.0);
        // It flashes: dark half a flash on.
        assert_eq!(bar_light(bar, 0.5 / CRITICAL_HZ, false, 1.0)[3], FLASH_LOW);
        r.tick = hit + (2.9 * TICKS_PER_SECOND) as i32;
        assert_eq!(watch.look(&r).0, Bar::Critical, "still at 2.9 s");
        r.tick = hit + (3.05 * TICKS_PER_SECOND) as i32;
        assert_eq!(watch.look(&r).0, Bar::Caution, "settled under it at 3 s");
        // A second hit starts it again; a section lost is one.
        r.hud.sections[6].destroyed = true;
        r.tick += 1;
        let (bar, seconds, _) = watch.look(&r);
        assert_eq!((bar, seconds), (Bar::Critical, 0.0));
        r.tick += (2.0 * TICKS_PER_SECOND) as i32;
        r.hud.sections[3].internal = 0.9;
        let again = r.tick;
        assert_eq!(watch.look(&r).1, 0.0, "the new hit's own flash");
        r.tick = again + (3.05 * TICKS_PER_SECOND) as i32;
        assert_eq!(watch.look(&r).0, Bar::Warning, "a section lost underneath");
        // Repaired, then struck again from there.
        r.hud.sections = [SectionState::default(); SECTIONS];
        r.tick += 1;
        assert_eq!(watch.look(&r).0, Bar::Clear);
    }

    /// **The pilot's power-down fades the bar out** over half a second and
    /// holds it dark; **the start-up glows it on** with the band's large
    /// MFD's tube. Shutting down calls no warning of its own: the bar fades
    /// in the blue it showed.
    #[test]
    fn the_bar_fades_at_the_pilots_power_down_and_glows_on_with_the_band() {
        let mut r = readings();
        r.hud.lifecycle = Lifecycle::Shutdown;
        let mut watch = BarWatch::default();
        let mut at = |r: &mut Readings, boot: Option<crate::boot::Boot>| {
            r.boot = boot;
            r.tick += 1;
            watch.look(r)
        };
        let shut = |t| Some(crate::boot::shut_down(t, None, false));
        assert_eq!(
            at(&mut r, shut(0.0)),
            (Bar::Clear, r.tick as f32 / TICKS_PER_SECOND, 1.0)
        );
        assert!((at(&mut r, shut(0.25)).2 - 0.5).abs() < 1e-6, "half way");
        assert_eq!(
            at(&mut r, shut(BAR_FADE_SECONDS)).2,
            0.0,
            "out at half a second"
        );
        assert_eq!(at(&mut r, shut(30.0)).2, 0.0, "dark while it holds");
        assert_eq!(at(&mut r, None).2, 0.0, "dark shut down with no moment");
        // The keys' glow sinks to 15% over 0.8 s: the bar goes by its own.
        let mid = crate::boot::shut_down(0.25, None, false);
        assert!(mid.lamps.keys > 0.7);
        // The start-up (warm, after the pilot's shutdown): dark until the
        // MFD's tube opens at 1.7 s, then with it.
        r.hud.lifecycle = Lifecycle::Starting;
        let up = |t| Some(crate::boot::start_up(t, 6.0, false, false, true));
        assert_eq!(at(&mut r, up(1.0)).2, 0.0);
        let mfd = |t| {
            crate::boot::start_up(t, 6.0, false, false, true)
                .screen(crate::boot::Screen::DashCentre)
        };
        for t in [1.75, 1.8, 1.9] {
            let power = at(&mut r, up(t)).2;
            assert!(
                power > 0.0 && power < 1.0 && power == mfd(t).open,
                "{t}: {power}"
            );
        }
        assert_eq!(at(&mut r, up(3.0)).2, 1.0);
        r.hud.lifecycle = Lifecycle::Running;
        assert_eq!(
            at(&mut r, None),
            (Bar::Clear, r.tick as f32 / TICKS_PER_SECOND, 1.0)
        );
        // A cold start, the mission's first: the same.
        let mut cold = readings();
        cold.hud.lifecycle = Lifecycle::Starting;
        cold.boot = Some(crate::boot::start_up(1.0, 6.0, false, false, false));
        assert_eq!(BarWatch::default().look(&cold).2, 0.0);
        // Off before the first step: dark.
        let mut off = readings();
        off.hud.lifecycle = Lifecycle::Shutdown;
        off.boot = Some(crate::boot::start_up(0.0, 6.0, false, false, false));
        assert_eq!(BarWatch::default().look(&off).2, 0.0);
        // The Mech destroyed: with the keys' glow as the lamps die.
        let mut dead = readings();
        dead.hud.lifecycle = Lifecycle::Dead;
        let dying = crate::boot::destroyed(1.0, false, crate::boot::Death::Destroyed);
        dead.boot = Some(dying);
        assert_eq!(BarWatch::default().look(&dead).2, dying.lamps.keys);
    }

    /// **A heat shutdown holds the bar steady red**, through its hold and
    /// over every other signal, until the heat falls and the Mech
    /// restarts: no fade, and lit through the restart; only the pilot's own
    /// power-down after it fades it.
    #[test]
    fn a_heat_shutdown_holds_the_bar_red() {
        let mut r = everything();
        r.hud.heat = 60.0;
        let mut watch = BarWatch::default();
        for t in [0.0, 0.3, 0.6, 2.0, 3.9] {
            r.boot = Some(crate::boot::shut_down(t, Some(4.0 - t), false));
            r.tick += 1;
            let (bar, seconds, power) = watch.look(&r);
            assert_eq!((bar, power), (Bar::HeatShutdown, 1.0), "{t}");
            assert_eq!(
                bar_light(bar, seconds, false, power),
                [linear(RED)[0], linear(RED)[1], linear(RED)[2], 1.0],
                "steady at {t}"
            );
        }
        // A struck section in the shutdown: still steady red.
        r.hud.sections[1].internal = 0.3;
        r.tick += 1;
        assert_eq!(watch.look(&r).0, Bar::HeatShutdown);
        // The restart: the heat's flag cleared, the warm start-up lit
        // throughout (the MFD's tube still closed at 1.0 s).
        r = readings();
        r.hud.lifecycle = Lifecycle::Starting;
        r.boot = Some(crate::boot::start_up(1.0, 6.0, false, false, true));
        let (bar, _, power) = watch.look(&r);
        assert_eq!((bar, power), (Bar::Clear, 1.0), "lit through the restart");
        // Running, then the pilot's own power-down: it fades.
        r.boot = None;
        r.hud.lifecycle = Lifecycle::Running;
        watch.look(&r);
        r.hud.lifecycle = Lifecycle::Shutdown;
        r.boot = Some(crate::boot::shut_down(0.25, None, false));
        assert!((watch.look(&r).2 - 0.5).abs() < 1e-6);
        // The heat's shutdown with no moment of the sequence (a self-test,
        // which skips it): red, lit.
        let mut held = readings();
        held.heat_shut_down = true;
        held.hud.lifecycle = Lifecycle::Shutdown;
        assert_eq!(
            BarWatch::default().look(&held),
            (Bar::HeatShutdown, held.tick as f32 / TICKS_PER_SECOND, 1.0)
        );
        // A review's held shutdown with a hold to run reads as the heat's.
        let mut lever = readings();
        lever.boot = Some(crate::boot::shut_down(0.5, Some(3.0), false));
        assert_eq!(BarWatch::default().look(&lever).0, Bar::HeatShutdown);
    }

    /// **Each event has its signal, and where it cannot come the bar shows
    /// none**: the jets' states only for a chassis with jets (the Timber
    /// Wolf has none, so they never show in its cockpit); the cook-off only
    /// over 100 with the shutdown overridden, a live bin and the shipped
    /// rule (under the classic rule the draw cannot win, so never); an
    /// enemy's lock only while the simulation says one holds it.
    #[test]
    fn the_bars_events_come_only_where_their_signals_do() {
        let mut r = readings();
        r.jets_firing = true;
        r.jets_spent_at = Some(r.tick - 1);
        assert_eq!(
            bar_state(&r, false),
            Bar::Clear,
            "no jets, no jets' warning"
        );
        let over = mercs_sim::heat::SEVERE_THRESHOLD + 1.0;
        assert!(cook_off_due(over, true, true, true));
        assert!(
            !cook_off_due(mercs_sim::heat::SEVERE_THRESHOLD, true, true, true),
            "at 100"
        );
        assert!(!cook_off_due(over, false, true, true), "not overriding");
        assert!(!cook_off_due(over, true, false, true), "the classic rule");
        assert!(!cook_off_due(over, true, true, false), "no live bin");
        let mut locked = readings();
        locked.hud.locked_on = Some([100.0, 2000.0]);
        assert_eq!(bar_state(&locked, false), Bar::LockedOn);
        locked.hud.locked_on = None;
        assert_eq!(bar_state(&locked, false), Bar::Clear);
    }

    /// **`MERCS_CLAN_BAR_HOLD`** reads every state by its name, a moment of
    /// its flash or pulse after a comma, and nothing else.
    #[test]
    fn the_bar_hold_reads_its_states() {
        for bar in Bar::ALL {
            assert_eq!(held_bar_of(bar.name()), Some((bar, 0.0)));
            assert_eq!(
                held_bar_of(&format!(" {} , 0.125", bar.name().to_ascii_uppercase())),
                Some((bar, 0.125))
            );
        }
        assert_eq!(held_bar_of("red"), None);
        assert_eq!(held_bar_of("warning,x"), Some((Bar::Warning, 0.0)));
    }

    /// The Kit Fox package's brow screens, their canvases' sizes: the scope
    /// and a pane (`cockpit.json`'s `screens`, 40 pixels to the kit's unit).
    const BROW_SCOPE_PX: (u32, u32) = (1360, 400);
    const BROW_PANE_PX: (u32, u32) = (1040, 400);

    /// **The brow's pages draw, calm and in a fight**, at the Kit Fox
    /// package's sizes, the scope on both of its pages, and each view moves
    /// with what it draws.
    #[test]
    fn the_brow_draws_calm_and_in_a_fight() {
        let mechs = Mechs::default();
        let calm = readings();
        let mut fight = readings();
        fight.hud.sections = whole();
        fight.hud.heat = 62.0;
        fight.hud.target = Some(target(whole()));
        fight.hud.incoming[0] = Some(Incoming {
            east: -10.0,
            north: 500.0,
            distance: 52_000.0,
        });
        for r in [&calm, &fight] {
            for step in 0..2u8 {
                let mut r = r.clone();
                r.band_steps = [0, step, 0];
                let v = brow_scope_view(&r, LOOK);
                let n = drawn(BROW_SCOPE_PX, |c| brow_scope(c, &v));
                assert!(n > 20, "{:?}: {n}", v.page);
            }
            for part in [Part::Left, Part::Right] {
                let v = brow_pane_view(part, r, &mechs, LOOK);
                assert!(drawn(BROW_PANE_PX, |c| brow_pane(c, &v)) > 10, "{part:?}");
            }
        }
        let mut hotter = fight.clone();
        hotter.hud.heat = 70.0;
        assert_ne!(
            brow_pane_view(Part::Left, &fight, &mechs, LOOK),
            brow_pane_view(Part::Left, &hotter, &mechs, LOOK)
        );
        assert_ne!(
            brow_pane_view(Part::Right, &calm, &mechs, LOOK),
            brow_pane_view(Part::Right, &fight, &mechs, LOOK)
        );
        assert_ne!(brow_scope_view(&calm, LOOK), brow_scope_view(&fight, LOOK));
    }

    /// **The brow's models stand by the scope**: the own Mech's on the left
    /// pane and the target's on the right, mirrors of each other about the
    /// scope, each whole on its canvas; the target's only while there is a
    /// target, and the scope carries none.
    #[test]
    fn the_brow_stands_its_models_by_the_scope() {
        let mut r = readings();
        assert!(brow_dolls(Part::Centre, &r, BROW_SCOPE_PX).is_empty());
        assert!(brow_dolls(Part::Right, &r, BROW_PANE_PX).is_empty());
        r.hud.target = Some(target(whole()));
        let own = brow_dolls(Part::Left, &r, BROW_PANE_PX);
        let other = brow_dolls(Part::Right, &r, BROW_PANE_PX);
        assert_eq!((own.len(), other.len()), (1, 1));
        assert_eq!((own[0].0, other[0].0), (0, 1));
        let ([ox, oy, ow, oh], [tx, ty, tw, th]) = (own[0].1, other[0].1);
        let wide = BROW_PANE_PX.0 as f32;
        assert!((ox + ow / 2.0 + tx + tw / 2.0 - wide).abs() < 1e-3);
        assert_eq!((oy, ow, oh), (ty, tw, th));
        assert!(
            tx >= 0.0 && tx + tw < wide / 2.0,
            "the target's, by the scope on its left"
        );
        assert!(
            ox > wide / 2.0 && ox + ow <= wide,
            "the own Mech's, by the scope on its right"
        );
        assert!(ty >= 0.0 && ty + th <= BROW_PANE_PX.1 as f32);
    }

    /// The brow's scope drawn on the CPU over nothing, at the package's size.
    fn scope_picture(r: &Readings) -> Vec<[u8; 4]> {
        let (w, h) = (BROW_SCOPE_PX.0 as usize, BROW_SCOPE_PX.1 as usize);
        let mut atlas = GlyphAtlas::new();
        let (instances, panels) = {
            let mut c = Canvas::new(BROW_SCOPE_PX, &mut atlas);
            brow_scope(&mut c, &brow_scope_view(r, LOOK));
            (std::mem::take(&mut c.instances), c.panels.clone())
        };
        let mut frame = vec![[0u8; 4]; w * h];
        crate::instrument::rasterise(
            &instances,
            &atlas.texels,
            &panels,
            &mut frame,
            BROW_SCOPE_PX.0,
        );
        frame
    }

    /// **What is ahead stands over the scope's own Mech**: a hostile dead
    /// ahead at 20,000 of a reach of 34,500 is drawn straight up the page
    /// from the own Mech's place, on TAC 87 of the page's units (its reach
    /// 150) over the foot's middle, on MAP 50 (its reach 86) over the page's
    /// middle; drawn on the CPU and found by its red.
    #[test]
    fn the_scope_puts_what_is_ahead_over_its_own_mech() {
        let mut r = readings();
        r.hud.radar_range = 69_000.0;
        r.hud.contacts[0] = Some(hostile(0.0, 20_000.0));
        let w = BROW_SCOPE_PX.0 as usize;
        for (step, own_y, reach) in [(0u8, 172.0f32, 150.0f32), (1, 104.0, 86.0)] {
            r.band_steps = [0, step, 0];
            let frame = scope_picture(&r);
            let red: Vec<(f32, f32)> = frame
                .iter()
                .enumerate()
                .filter(|(_, p)| p[0] > 180 && p[1] < 120 && p[2] < 120)
                .map(|(i, _)| ((i % w) as f32, (i / w) as f32))
                .collect();
            assert!(red.len() > 40, "page {step}: {} red pixels", red.len());
            let n = red.len() as f32;
            let (x, y) = red
                .iter()
                .fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
            // Two of the canvas's pixels to the page's unit.
            let wanted = (680.0, 2.0 * (own_y - 20_000.0 / 34_500.0 * reach));
            assert!(
                (x - wanted.0).abs() < 4.0 && (y - wanted.1).abs() < 6.0,
                "page {step}: the contact at ({x:.1}, {y:.1}), wanted {wanted:?}"
            );
        }
    }

    #[cfg(feature = "instruments")]
    /// A review page: its file name, its size in pixels and its drawing.
    type BrowPage = (String, (u32, u32), Box<dyn Fn(&mut Canvas<'_>)>);

    /// **The brow's pages as pictures** (a review): calm and in a fight,
    /// each page drawn on the CPU and written to `MERCS_BROW_REVIEW` as
    /// PNGs, for a sheet beside the kit's mock faces. Without the variable it
    /// does nothing: the archive suites run every ignored test.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "a review: set MERCS_BROW_REVIEW to a folder"]
    fn the_brow_pages_as_pictures() {
        let Some(out) = std::env::var_os("MERCS_BROW_REVIEW") else {
            return;
        };
        let out = std::path::PathBuf::from(out);
        std::fs::create_dir_all(&out).unwrap();
        let mechs = Mechs::default();
        let calm = readings();
        let mut fight = everything();
        fight.hud.radar_range = 69_000.0;
        let mut hurt = whole();
        hurt[4].armour = 0.08;
        hurt[2].armour = 0.6;
        fight.hud.target = Some(target(hurt));
        fight.hud.contacts[0] = Some(hostile(6_000.0, 20_000.0));
        fight.hud.contacts[1] = Some(hostile(-14_000.0, 9_000.0));
        for (name, r) in [("calm", &calm), ("fight", &fight)] {
            let mut pages: Vec<BrowPage> = Vec::new();
            for step in 0..2u8 {
                let mut r = r.clone();
                r.band_steps = [0, step, 0];
                let v = brow_scope_view(&r, LOOK);
                pages.push((
                    format!("{name}-scope-{step}"),
                    BROW_SCOPE_PX,
                    Box::new(move |c| brow_scope(c, &v)),
                ));
            }
            for (part, word) in [(Part::Left, "own"), (Part::Right, "target")] {
                let v = brow_pane_view(part, r, &mechs, LOOK);
                pages.push((
                    format!("{name}-{word}"),
                    BROW_PANE_PX,
                    Box::new(move |c| brow_pane(c, &v)),
                ));
            }
            for (file, size, draw) in pages {
                let mut atlas = GlyphAtlas::new();
                let (instances, panels) = {
                    let mut c = Canvas::new(size, &mut atlas);
                    draw(&mut c);
                    (std::mem::take(&mut c.instances), c.panels.clone())
                };
                let (w, h) = (size.0 as usize, size.1 as usize);
                let mut frame = vec![[0u8; 4]; w * h];
                crate::instrument::rasterise(
                    &instances,
                    &atlas.texels,
                    &panels,
                    &mut frame,
                    size.0,
                );
                let bytes: Vec<u8> = frame
                    .into_iter()
                    .flat_map(|p| [p[0], p[1], p[2], 255])
                    .collect();
                image::RgbaImage::from_raw(size.0, size.1, bytes)
                    .unwrap()
                    .save(out.join(format!("{file}.png")))
                    .unwrap();
            }
        }
    }
}
