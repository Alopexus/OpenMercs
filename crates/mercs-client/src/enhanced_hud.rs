//! **The Enhanced HUD** (`docs/PLAN_ENHANCED_HUD.md`), drawn through the
//! instrument canvas (`crate::instrument`) after the owner's MechWarrior 5
//! reference (`imports/hud-reference/mw5-hud-overhaul.png`, kept locally)
//! and the Claude Design board agreed from it (step E3,
//! `imports/hud-design/`, kept locally). Step E4 builds its elements a few
//! at a time: the console's bars and radar, the centre, the compass, the
//! side panels, and the own Mech and target panels with their silhouettes
//! (`crate::mech_silhouette`).
//!
//! **Presentation only**: it reads `HudState` and nothing reads it back.
//! `MERCS_ENHANCED_HUD=1` draws it over the recovered HUD until it has
//! elements enough to stand for it and a presentation setting (E8).
//!
//! **Sizes are for a 1080-line frame**, scaled by the frame's height, so
//! the HUD keeps its proportions at any resolution; the bottom row stands
//! on the frame's foot and centres on its middle.
//!
//! **Every mark has a dark rim** (the board's): each line drawn first in
//! 55% black two pixels wider, each lit pip and mark on a pixel of it, each
//! word on a thin outline, so the HUD reads over snow as over night.
use crate::cockpit_instruments::PageKey;
use crate::cockpit_modes::{Element, Mode, Place, Placement};
use crate::factions::Rank;
use crate::instrument::{Align, Canvas, Colour, Panel, apply};
use crate::mech_silhouette::{FRONT, Mask, REAR, SECTIONS, Silhouette, Views};
use crate::topography::Ground;
use mercs_render::hud::{
    Contact, HEAT_THRESHOLDS, HeatWarning, HudState, IdentifyMark, Relation, SectionState,
    TargetKind,
};

/// The board's green (`#3DE25C`, between the reference's measured fill and
/// the first cut's), and its shares: labels, the dim of frames and minor
/// marks, the unlit pips, the sweep's glow.
pub const GREEN: Colour = [61, 226, 92, 255];
pub const LABEL: Colour = [61, 226, 92, 184];
pub const DIM: Colour = [61, 226, 92, 97];
pub const UNLIT: Colour = [61, 226, 92, 36];
const GLOW: Colour = [61, 226, 92, 31];
/// Amber, red and yellow, the board's; the white of the throttle's caret.
pub const AMBER: Colour = [255, 176, 32, 255];
pub const RED: Colour = [255, 59, 48, 255];
pub const YELLOW: Colour = [245, 213, 32, 255];
/// **A nav point reached**: its yellow at the share [`DIM`] takes of the
/// green, so a done nav point steps back as a done objective does.
const NAV_REACHED: Colour = [245, 213, 32, 97];
/// The water's blue: the heat bar's cooling cue (item 11).
pub const WATER: Colour = [72, 176, 255, 255];
pub(crate) const FLASH: Colour = [230, 255, 233, 255];
/// **Who a contact is**: friends cyan so they do not read as the HUD's own
/// green (the owner's pick from the board), enemies red, neutrals grey.
const FRIEND: Colour = [92, 207, 255, 255];
const NEUTRAL: Colour = [200, 208, 201, 255];
/// The radar's ground, laid over what is behind it.
const DISC: Colour = [4, 18, 10, 158];
/// The rim under every stroke, and the one a word's outline is built of:
/// its sixteen offset copies overlap to about the stroke's 55%.
const RIM: Colour = [0, 0, 0, 140];
const RIM_TEXT: Colour = [0, 0, 0, 26];
/// **The panels' ground** (the owner, 2026-09-29: "a slight dark green
/// rectangular fill"), under the weapons table, the lance list with the
/// objectives, the compass and the Mech panels, each on its own plane.
const PANEL_GROUND: Colour = [6, 40, 16, 110];

/// The mission clock's rate, how fast a warning blinks, and how long the
/// radar's sweep takes to go round (the board's, cosmetic).
const TICKS_PER_SECOND: f32 = 181.0;
const BLINK_HZ: f32 = 2.0;

/// **A blinking warning's phase** at `seconds` of the mission: lit for the
/// first half of each of [`BLINK_HZ`]'s cycles, and lit throughout with
/// less flashing chosen (E8, `graphics_settings::reduce_flashing`).
#[must_use]
pub fn blinking(seconds: f32) -> bool {
    crate::graphics_settings::reduce_flashing() || (seconds * BLINK_HZ).fract() < 0.5
}
const SWEEP_SECONDS: f32 = 4.0;

/// **Whether this flight draws the Enhanced HUD** over the recovered one
/// (E8): the career's presentation setting, `HudStyle`, resolved with the
/// rest of the flight's (`MERCS_ENHANCED_HUD=1` or `0` overrides it), and
/// set by the flight's setup ([`set_enabled`]). Off until a flight says.
pub fn enabled() -> bool {
    ENABLED.get()
}

pub(crate) mod net_lines;

crate::flight_switch::flight_switch! {
    /// A flight's switch (`flight_switch`): each test thread's own under test.
    static ENABLED: bool = false;
}

/// The flight's HUD, from its resolved presentation.
pub fn set_enabled(on: bool) {
    ENABLED.set(on);
}

/// **The Enhanced HUD on a frame** of the canvas's size, at mission tick
/// `tick` (which the warnings blink and the sweep turns by), with the Mech
/// panels' cards (`mechs`): every element, as the Quiet cockpit has it.
#[cfg(test)]
pub fn draw(canvas: &mut Canvas<'_>, hud: &HudState, tick: i32, mechs: &Mechs<'_>) {
    draw_placed(canvas, hud, tick, mechs, Cockpit::default());
}

/// **What the cockpit's mode asks of the HUD** (`cockpit_modes`): where
/// each element is placed, the mode to name under the compass while the
/// pilot has just switched to it, and the reactor's start-up while one runs
/// (E9, `crate::boot`).
#[derive(Debug, Clone, Copy)]
pub struct Cockpit {
    pub placement: Placement,
    pub indicator: Option<Mode>,
    pub boot: Option<crate::boot::Boot>,
}

impl Default for Cockpit {
    fn default() -> Self {
        Self {
            placement: Placement::QUIET,
            indicator: None,
            boot: None,
        }
    }
}

/// **The HUD with only the weapons table's first `rows` rows** (E9: the
/// rows come in one at a time with "and Weapons").
fn rows_only(hud: &HudState, rows: usize) -> HudState {
    let shown: Vec<u8> = table_rows(hud).iter().take(rows).map(|w| w.slot).collect();
    let mut limited = *hud;
    for weapon in &mut limited.weapons {
        if weapon.present && !shown.contains(&weapon.slot) {
            weapon.present = false;
        }
    }
    limited
}

/// **What was drawn since `mark` growing from its middle** (E9: the radar
/// grows from a point): clipped to its own rectangle scaled by `grow` about
/// its centre; nothing at 0, as drawn at 1.
pub(crate) fn iris(c: &mut Canvas<'_>, mark: usize, grow: f32) {
    if grow >= 1.0 {
        return;
    }
    if grow <= 0.0 {
        c.drop_since(mark);
        return;
    }
    if let Some(b) = c.bounds_since(mark) {
        let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        let (hw, hh) = ((b[2] - b[0]) / 2.0 * grow, (b[3] - b[1]) / 2.0 * grow);
        c.clip_since(mark, [cx - hw, cy - hh, cx + hw, cy + hh]);
    }
}

/// **A display's self-test page** (E9, the board's, a cold start only): the
/// owner's scanlines, a slow roll band, the display's number and name, SELF
/// TEST and a bar filling to OK; `progress` 0 to 1 through its 0.45 s. At
/// the canvas's own size; `dim` for the Quiet cockpit's dimming.
pub fn self_test_page(canvas: &mut Canvas<'_>, name: &str, progress: f32, dim: bool) {
    let (w, h) = (canvas.size.0 as f32, canvas.size.1 as f32);
    let ink = |c: Colour, level: f32| {
        let k = if dim { 0.4 } else { 1.0 } * level;
        [c[0], c[1], c[2], (f32::from(c[3]) * k).round() as u8]
    };
    canvas.fill_rect([0.0, 0.0, w, h], 0.0, PAGE_OFF);
    let mut y = 1.0;
    while y < h {
        canvas.fill_rect([0.0, y, w, y + 1.5], 0.0, ink(GREEN, 0.08));
        y += 4.0;
    }
    let band = -50.0 + (h + 50.0) * ((progress * 1.5) % 1.0);
    canvas.fill_rect([0.0, band, w, band + 50.0], 0.0, ink(GREEN, 0.07));
    let small = h < 200.0;
    let rise = |c: &Canvas<'_>, size: f32| c.atlas.cap_height(size) / 2.0;
    let (label, top) = if small { (14.0, 14.0) } else { (18.0, 22.0) };
    let r = rise(canvas, label);
    canvas.text([12.0, top + r], label, name, ink(LABEL, 1.0), Align::Left);
    let cy = h / 2.0 + if small { 6.0 } else { 0.0 };
    let title = if small { 18.0 } else { 26.0 };
    canvas.text_centred(
        [w / 2.0, cy - if small { 12.0 } else { 18.0 }],
        title,
        "SELF TEST",
        ink(GREEN, 1.0),
    );
    let (bw, bh) = if small { (140.0, 8.0) } else { (200.0, 10.0) };
    let by = cy + if small { 4.0 } else { 8.0 };
    let x0 = w / 2.0 - bw / 2.0;
    canvas.stroke_rect([x0, by, x0 + bw, by + bh], 1.5, 0.0, ink(DIM, 1.0));
    let filled = bw * (progress / 0.8).min(1.0);
    canvas.fill_rect([x0, by, x0 + filled, by + bh], 0.0, ink(GREEN, 1.0));
    if progress >= 0.8 {
        let size = if small { 16.0 } else { 20.0 };
        let r = rise(canvas, size);
        canvas.text(
            [x0 + bw + 10.0, by + bh / 2.0 + r],
            size,
            "OK",
            ink(GREEN, 1.0),
            Align::Left,
        );
    }
}

/// **The Enhanced HUD with the cockpit's placement**: the elements the
/// placement puts on the HUD, the weapons table at its top right where
/// Active puts it there, and the mode's indicator.
pub fn draw_placed(
    canvas: &mut Canvas<'_>,
    hud: &HudState,
    tick: i32,
    mechs: &Mechs<'_>,
    cockpit: Cockpit,
) {
    draw_placed_inner(canvas, hud, tick, mechs, cockpit, None);
}

/// **Which element drew which instances** on the VR canvas (N20,
/// `vr_hud_place::layout`): `start..end` of the canvas's instances. An
/// element drawn in two passes (the console: its bars, then its radar) has
/// two; what no element owns (the mode's indicator, CRITICAL DAMAGE) has
/// none and goes with the centre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct VrGroup {
    pub element: Element,
    pub start: usize,
    pub end: usize,
}

thread_local! {
    /// **The side panels drawn flat** (N20): while set, the weapons table,
    /// the lance list and the objectives lie on flat planes, one canvas
    /// pixel a unit at the place their fitted plane puts their first row,
    /// instead of the desktop's planes leaned toward the eye. In a headset
    /// a layout turns each panel's own plane to face the eye, so the lean
    /// drawn into it would lean it twice. Only [`draw_vr_grouped`] sets it.
    static FLAT_SIDES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// **The Quiet cockpit's cards drawn flat** (B7): while set, the
    /// target's and the own Mech's cards lie flat, one canvas pixel a unit
    /// at their fitted planes' origins, and the console has no pose, so the
    /// owner's placement's lean is their only one. Only [`draw_vr_placed`]
    /// sets it.
    static FLAT_CARDS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// **The VR status HUD, each element's instances named** (N20): with
/// `flat` false as N06's single plane draws it, bit for bit (the side
/// tables shifted under the compass); with `flat` the side panels drawn
/// flat ([`FLAT_SIDES`]) and not shifted, since each element is then
/// placed on its own. The tests' seam: the client draws through
/// [`draw_vr_placed`].
#[cfg(test)]
pub(crate) fn draw_vr_grouped(
    canvas: &mut Canvas<'_>,
    hud: &HudState,
    tick: i32,
    mechs: &Mechs<'_>,
    cockpit: Cockpit,
    flat: bool,
) -> Vec<VrGroup> {
    draw_vr_placed(canvas, hud, tick, mechs, cockpit, flat, false)
}

/// **The same, with the Quiet cockpit's cards flat where `cards`** (B7,
/// [`FLAT_CARDS`]): under the owner's placement each stands on a plane of
/// its own.
pub(crate) fn draw_vr_placed(
    canvas: &mut Canvas<'_>,
    hud: &HudState,
    tick: i32,
    mechs: &Mechs<'_>,
    cockpit: Cockpit,
    flat: bool,
    cards: bool,
) -> Vec<VrGroup> {
    let mut groups = Vec::new();
    FLAT_SIDES.with(|f| f.set(flat));
    FLAT_CARDS.with(|f| f.set(cards));
    draw_placed_inner(canvas, hud, tick, mechs, cockpit, Some(&mut groups));
    FLAT_SIDES.with(|f| f.set(false));
    FLAT_CARDS.with(|f| f.set(false));
    groups
}

/// **Where each element is pinned on the VR canvas** (N20): the canvas
/// point a layout places at the element's direction, fixed whatever the
/// element shows so it never slides as rows come and go. The compass by
/// its strip's middle, the weapons table by its top left (Active's, which
/// grows down) or its foot's left (Quiet's, which grows up), the lance list
/// by its top left, everything else by the canvas's middle. With the side
/// panels flat ([`draw_vr_grouped`]), within a few pixels of each panel's
/// ground's corner.
pub(crate) fn vr_pivot(size: (u32, u32), element: Element, placement: Placement) -> [f32; 2] {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let s = h / 1080.0;
    let origin = |fitted: [f32; 9], right: bool, bottom: bool| {
        let dx = if right { w - 1920.0 * s } else { 0.0 };
        let dy = if bottom { h - 1080.0 * s } else { 0.0 };
        let place = [s, 0.0, dx, 0.0, s, dy, 0.0, 0.0, 1.0];
        apply(&times(place, fitted), [0.0, 0.0])
    };
    match element {
        Element::Compass => [w / 2.0, (COMPASS_GROUND[1] + COMPASS_GROUND[2]) / 2.0 * s],
        Element::Weapons if placement.place(Element::Weapons) == Place::HudTopRight => {
            let o = origin(times(TARGET_PLANE, TABLE_ON_TARGET), true, false);
            [o[0] + (ROW_LEFT - 4.0) * s, o[1] + (HEADER_ROW - 12.0) * s]
        }
        Element::Weapons if placement.place(Element::Weapons) == Place::HudBottomLeft => {
            let o = origin(times(OWN_PLANE, TABLE_ON_OWN), false, true);
            let foot = ((WEAPONS_ROWS as f32 - 1.0) * SIDE_PITCH + ROW_BAND + 3.0) * OWN_PITCH
                / SIDE_PITCH;
            [o[0] + (ROW_LEFT - 4.0) * s, o[1] + foot * s]
        }
        Element::Weapons => {
            let o = origin(WEAPONS_PLANE, true, true);
            let foot = (WEAPONS_ROWS as f32 - 1.0) * SIDE_PITCH + ROW_BAND + 3.0;
            [o[0] + (ROW_LEFT - 4.0) * s, o[1] + foot * s]
        }
        Element::Lance => {
            let o = origin(LANCE_PLANE, false, false);
            [o[0] - 5.0 * s, o[1] - 15.0 * s]
        }
        // B7, with the cards flat ([`FLAT_CARDS`]): the target's card by
        // its ground's top right, the own Mech's by its ground's bottom
        // left (its lowest, under the labels' row), the console by its
        // foot's middle.
        Element::Target => {
            let o = origin(TARGET_PLANE, true, false);
            [o[0] + TARGET_GROUND[2] * s, o[1] + TARGET_GROUND[1] * s]
        }
        Element::Own => {
            let o = origin(OWN_PLANE, false, true);
            [
                o[0] + OWN_GROUND[0] * s,
                o[1] + (OWN_LABELS + OWN_GROUND_UNDER) * s,
            ]
        }
        Element::Console => [w / 2.0, h - (BAR_FOOT - BAR_PAD) * s],
        Element::Centre => [w / 2.0, h / 2.0],
    }
}

/// **A side panel's fitted plane on the desktop's 1920 by 1080 frame** (B5,
/// `vr_hud_place::lean`): the homography its flat layout is drawn through
/// where the cockpit's mode places it, the weapons table's at the top right
/// or the bottom right and the lance list's; what a headset's layout takes
/// the panel's lean from. `None` for an element with no fitted plane.
pub(crate) fn fitted_plane(element: Element, placement: Placement) -> Option<[f32; 9]> {
    match element {
        Element::Weapons if placement.place(Element::Weapons) == Place::HudTopRight => {
            Some(times(TARGET_PLANE, TABLE_ON_TARGET))
        }
        Element::Weapons if placement.place(Element::Weapons) == Place::HudBottomLeft => {
            Some(times(OWN_PLANE, TABLE_ON_OWN))
        }
        Element::Weapons => Some(WEAPONS_PLANE),
        Element::Lance => Some(LANCE_PLANE),
        _ => None,
    }
}

/// **`MERCS_HUD_TRIM=on`**: the HUD's long lines, arcs and stroked
/// rectangles on its flat panel are cut to the tiles they reach
/// (`Canvas::trim`, the cockpit's radar map's since K8). A line's instance is
/// its segment's bounding box, each pixel of it run through the HUD's
/// fragment stage to find the few the line covers, so a long line that
/// crosses the frame aslant costs most of a frame of them: on the GTX 960
/// the HUD's draws were 1.15 ms on sig2scn1 and dou1scn1, where three such
/// lines cross the frame, against 0.19 on bet1scn1, which has none. Each
/// pixel is covered by its own place and the instance's numbers alone, so
/// the pixels are the same. The lines are the target lock's rotating
/// elements, which play as a target is locked (the owner, 2026-12-03).
/// **On by default** (his word, the same day: the 960's row 1.15 ms to
/// 0.22, the desktop's stills the same to the byte); `off` (or `0`) draws
/// each shape's whole quad, as before.
pub const TRIM_LEVER: &str = "MERCS_HUD_TRIM";

/// Whether a [`TRIM_LEVER`] word leaves the cut on: all but `off` or `0`.
#[must_use]
pub fn trim_from(word: Option<&str>) -> bool {
    !matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("off" | "0")
    )
}

/// [`trim_from`] the environment's word.
fn trim_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| trim_from(std::env::var(TRIM_LEVER).ok().as_deref()))
}

fn draw_placed_inner(
    canvas: &mut Canvas<'_>,
    hud: &HudState,
    tick: i32,
    mechs: &Mechs<'_>,
    cockpit: Cockpit,
    mut groups: Option<&mut Vec<VrGroup>>,
) {
    if trim_on() {
        canvas.trim = true;
    }
    let vr = groups.is_some();
    let flat = FLAT_SIDES.with(std::cell::Cell::get);
    let mut group = |element: Element, start: usize, end: usize| {
        if let Some(groups) = groups.as_deref_mut()
            && end > start
        {
            groups.push(VrGroup {
                element,
                start,
                end,
            });
        }
    };
    let scale = canvas.size.1 as f32 / 1080.0;
    let seconds = tick as f32 / TICKS_PER_SECOND;
    let blink = blinking(seconds);
    let sweep = (seconds / SWEEP_SECONDS).fract() * 360.0;
    let mut pen = Pen {
        c: canvas,
        s: scale,
    };
    let placed = cockpit.placement;
    // Flat under the owner's placement (B7), its plane's lean the only one.
    let pose = if FLAT_CARDS.with(std::cell::Cell::get) {
        flat_pose()
    } else {
        console_pose()
    };
    // **The start-up** (E9): each element opening like a tube at its beat,
    // the weapons table's rows one at a time, the radar growing; none of it
    // outside one.
    let boot = cockpit.boot.as_ref().map(|b| &b.hud);
    let less = cockpit.boot.is_some_and(|b| b.less_flashing);
    let open = |f: fn(&crate::boot::Hud) -> f32| boot.map_or(1.0, f);
    // **The Mech destroyed** (part 4): each element torn sideways by its own
    // offset, every ink turned red, CRITICAL DAMAGE over it all; nothing
    // once the camera has left.
    let failure = boot.and_then(|b| b.failure);
    // **A net game's own lines** (ADR 0134), in their band under the
    // compass, and before the failure's gate: like the recovered bar they
    // stand for, they are read with the Mech gone ("Your Mech is down.").
    // In a headset they ride the compass's plane where it has one.
    let mark = pen.c.mark();
    let lines = net_lines::place();
    net_lines::draw(&mut pen, hud, lines);
    if lines == net_lines::Place::UnderCompass && placed.on_hud(Element::Compass) {
        group(Element::Compass, mark, pen.c.mark());
        crate::lit_split::mark("hud: compass");
    }
    if failure.is_some_and(|f| f.gone) {
        return;
    }
    let tear = |i: usize| failure.map_or(0.0, |f| f.offset(i) * scale);
    let everything = pen.c.mark();
    // In a shutdown the rows drop from the table's foot.
    let limited = boot
        .filter(|b| b.rows != usize::MAX || b.rows_gone > 0)
        .map(|b| {
            let left = table_rows(hud).len().saturating_sub(b.rows_gone);
            rows_only(hud, b.rows.min(left))
        });
    let table = limited.as_ref().unwrap_or(hud);
    if placed.on_hud(Element::Console) {
        let mark = pen.c.mark();
        heat(&mut pen, hud, blink, pose);
        speed(&mut pen, hud, pose);
        tube(pen.c, mark, open(|b| b.console), None, FLASH, less, scale);
        pen.c.shift_since(mark, tear(TEAR_CONSOLE));
        group(Element::Console, mark, pen.c.mark());
        crate::lit_split::mark("hud: console");
    }
    let mark = pen.c.mark();
    let torn = match placed.place(Element::Weapons) {
        Place::Hud => {
            weapons(&mut pen, table, Table::BottomRight);
            TEAR_WEAPONS_LOW
        }
        Place::HudTopRight => {
            weapons(&mut pen, table, Table::TopRight);
            TEAR_WEAPONS
        }
        Place::HudBottomLeft => {
            weapons(&mut pen, table, Table::BottomLeft);
            TEAR_WEAPONS_LOW
        }
        _ => TEAR_WEAPONS,
    };
    tube(pen.c, mark, open(|b| b.weapons), None, FLASH, less, scale);
    pen.c.shift_since(mark, tear(torn));
    if vr && !flat {
        let down = if placed.place(Element::Weapons) == Place::HudTopRight {
            100.0
        } else {
            140.0
        };
        crate::vr_hud::shift_down(pen.c, mark, down);
    }
    group(Element::Weapons, mark, pen.c.mark());
    crate::lit_split::mark("hud: weapons");
    if let Some(card) = mechs.own.as_ref().filter(|_| placed.on_hud(Element::Own)) {
        let mark = pen.c.mark();
        own_mech(&mut pen, hud, card);
        tube(pen.c, mark, open(|b| b.own), None, FLASH, less, scale);
        pen.c.shift_since(mark, tear(TEAR_OWN));
        group(Element::Own, mark, pen.c.mark());
        crate::lit_split::mark("hud: own");
    }
    if let Some(card) = mechs
        .target
        .as_ref()
        .filter(|_| placed.on_hud(Element::Target))
    {
        let mark = pen.c.mark();
        target_mech(&mut pen, hud, card);
        tube(pen.c, mark, open(|b| b.target), None, FLASH, less, scale);
        pen.c.shift_since(mark, tear(TEAR_TARGET));
        group(Element::Target, mark, pen.c.mark());
        crate::lit_split::mark("hud: target");
    }
    if placed.on_hud(Element::Centre) {
        let mark = pen.c.mark();
        centre(&mut pen, hud, blink, boot);
        if boot.is_none_or(|b| b.running) {
            target_marker(&mut pen, hud);
        }
        warnings(&mut pen, hud, blink);
        pen.c.shift_since(mark, tear(TEAR_CENTRE));
        group(Element::Centre, mark, pen.c.mark());
        crate::lit_split::mark("hud: centre");
    }
    if placed.on_hud(Element::Compass) {
        let mark = pen.c.mark();
        compass(&mut pen, hud);
        tube(pen.c, mark, open(|b| b.compass), None, FLASH, less, scale);
        pen.c.shift_since(mark, tear(TEAR_COMPASS));
        group(Element::Compass, mark, pen.c.mark());
        crate::lit_split::mark("hud: compass");
    }
    if placed.on_hud(Element::Lance) {
        let mark = pen.c.mark();
        left_block(&mut pen, hud, mechs);
        tube(pen.c, mark, open(|b| b.lance), None, FLASH, less, scale);
        pen.c.shift_since(mark, tear(TEAR_LANCE));
        if vr && !flat {
            crate::vr_hud::shift_down(pen.c, mark, 140.0);
        }
        group(Element::Lance, mark, pen.c.mark());
        crate::lit_split::mark("hud: lance");
    }
    if placed.on_hud(Element::Console)
        && let Some(radar) = Radar::of(pen.c.size, hud.radar_mode, scale, pose)
    {
        let mark = pen.c.mark();
        static CONTOURS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let show = *CONTOURS
            .get_or_init(|| trim_from(std::env::var("MERCS_HUD_CONTOURS").ok().as_deref()));
        radar_disc(
            &mut pen,
            hud,
            &radar,
            sweep,
            mechs.ground.as_ref().filter(|_| show),
        );
        iris(pen.c, mark, open(|b| b.grow));
        tube(pen.c, mark, open(|b| b.console), None, FLASH, less, scale);
        pen.c.shift_since(mark, tear(TEAR_CONSOLE));
        group(Element::Console, mark, pen.c.mark());
        crate::lit_split::mark("hud: console");
    }
    if let Some(f) = failure {
        redden(pen.c, everything, f.red);
        if f.critical > 0.0 {
            critical_damage(&mut pen, f.critical, f.words);
        }
    }
    if let Some(mode) = cockpit.indicator {
        mode_indicator(&mut pen, mode);
    }
}

/// World-space annotations projected by each VR eye. Their drawing stays
/// identical to the desktop vocabulary; only the projection belongs to V5.
/// `scale` multiplies the desktop's 1,080-line sizes: since B8 the eye's
/// angle rule (`vr_hud_place::target_marks`), the eye's height over 1,080
/// before.
pub(crate) fn draw_spatial(canvas: &mut Canvas<'_>, hud: &HudState, scale: f32) {
    let mut pen = Pen {
        c: canvas,
        s: scale,
    };
    target_box(&mut pen, hud, lock_of(hud));
    lead_marker(&mut pen, hud);
}

/// **Each element's own tearing**, the board's numbering of them (its
/// `el` indices), so each jumps by its own pick.
const TEAR_COMPASS: usize = 0;
const TEAR_LANCE: usize = 1;
const TEAR_WEAPONS: usize = 2;
const TEAR_TARGET: usize = 3;
const TEAR_OWN: usize = 4;
const TEAR_CONSOLE: usize = 5;
const TEAR_WEAPONS_LOW: usize = 6;
const TEAR_CENTRE: usize = 7;

/// **Every ink drawn since `mark` turned `k` of the way to red** (E9, the
/// Mech destroyed), its alpha kept; the dark rims and grounds left dark, so
/// what was drawn stays legible.
pub(crate) fn redden(c: &mut Canvas<'_>, mark: usize, k: f32) {
    if k <= 0.0 {
        return;
    }
    let k = k.min(1.0);
    for i in c.instances.iter_mut().skip(mark) {
        let [r, g, b, _] = i.colour;
        if r.max(g).max(b) < 60 {
            continue;
        }
        for (channel, to) in i.colour.iter_mut().zip(RED).take(3) {
            let a = f32::from(*channel);
            *channel = (a + (f32::from(to) - a) * k).round() as u8;
        }
    }
}

/// **CRITICAL DAMAGE boxed at the centre** (E9, the board's), at `k` of its
/// light: a red wash, a red frame, the words (EJECTING for an ejection, the
/// owner's; see [`crate::boot::Death`]).
fn critical_damage(pen: &mut Pen<'_, '_>, k: f32, words: &str) {
    let s = pen.s;
    let (cx, cy) = (pen.c.size.0 as f32 / 2.0, pen.c.size.1 as f32 / 2.0);
    let [x0, y0, x1, y1] = CRITICAL_BOX;
    let r = [cx + x0 * s, cy + y0 * s, cx + x1 * s, cy + y1 * s];
    let mark = pen.c.mark();
    pen.c.fill_rect(r, 0.0, [RED[0], RED[1], RED[2], 41]);
    pen.frame(r, 3.0 * s, RED);
    pen.text_centred([cx, cy + (y0 + y1) / 2.0 * s], 38.0 * s, words, RED);
    if k < 1.0 {
        pen.c.fade_since(mark, k);
    }
}

/// CRITICAL DAMAGE's box about the frame's middle, the board's 416 by 68
/// at 1080 lines.
const CRITICAL_BOX: [f32; 4] = [-208.0, -62.0, 208.0, 6.0];

/// **The mode's indicator**, the board's: ACTIVE or QUIET boxed under the
/// compass's heading box, in its green, box and rim, so it reads as part of
/// the compass rather than an alert; steady for
/// [`crate::cockpit_modes::INDICATOR_SECONDS`] after the switch, then gone
/// in one frame.
fn mode_indicator(pen: &mut Pen<'_, '_>, mode: Mode) {
    let s = pen.s;
    let cx = pen.c.size.0 as f32 / 2.0;
    let [x0, y0, x1, y1] = INDICATOR_BOX.map(|v| v * s);
    let r = [cx + x0, y0, cx + x1, y1];
    pen.c.fill_rect(r, 0.0, PANEL_GROUND);
    pen.frame(r, 2.5 * s, GREEN);
    pen.text_centred([cx, (y0 + y1) / 2.0], 24.0 * s, mode.word(), GREEN);
}

/// The indicator's box, on the frame's centre line under the heading box
/// ([`HEADING_BOX`], its foot at 101), the board's 148 by 36.
const INDICATOR_BOX: [f32; 4] = [-74.0, 113.0, 74.0, 149.0];

// ------------------------------------------------------------ the rim

/// **The canvas with the rim**: every mark drawn over its own dark edge,
/// at the HUD's scale `s` (a 1080-line frame's units to the frame's).
struct Pen<'p, 'a> {
    c: &'p mut Canvas<'a>,
    s: f32,
}

impl Pen<'_, '_> {
    fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, colour: Colour) {
        self.c.line(a, b, width + 2.0 * self.s, RIM);
        self.c.line(a, b, width, colour);
    }

    fn arc(
        &mut self,
        centre: [f32; 2],
        radius: f32,
        width: f32,
        from: f32,
        sweep: f32,
        colour: Colour,
    ) {
        self.c
            .arc(centre, radius, width + 2.0 * self.s, from, sweep, RIM);
        self.c.arc(centre, radius, width, from, sweep, colour);
    }

    fn ring(&mut self, centre: [f32; 2], radius: f32, width: f32, colour: Colour) {
        self.arc(centre, radius, width, 0.0, std::f32::consts::TAU, colour);
    }

    /// A filled rectangle, on a pixel of rim when `rimmed`.
    fn fill(&mut self, r: [f32; 4], radius: f32, colour: Colour, rimmed: bool) {
        if rimmed {
            let e = self.s;
            self.c
                .fill_rect([r[0] - e, r[1] - e, r[2] + e, r[3] + e], radius + e, RIM);
        }
        self.c.fill_rect(r, radius, colour);
    }

    fn frame(&mut self, r: [f32; 4], width: f32, colour: Colour) {
        let e = self.s;
        self.c.stroke_rect(
            [r[0] - e, r[1] - e, r[2] + e, r[3] + e],
            width + 2.0 * e,
            0.0,
            RIM,
        );
        self.c.stroke_rect(r, width, 0.0, colour);
    }

    /// **A triangle about `at`**, `size` from its middle to its point,
    /// the point turned `turn` degrees clockwise from up.
    fn triangle(&mut self, at: [f32; 2], size: f32, turn: f32, colour: Colour) {
        let (sin, cos) = turn.to_radians().sin_cos();
        let corners = |k: f32| {
            [[0.0, -k], [0.72 * k, 0.62 * k], [-0.72 * k, 0.62 * k]]
                .map(|[x, y]| [at[0] + x * cos - y * sin, at[1] + x * sin + y * cos])
        };
        let [a, b, c] = corners(size + 1.5 * self.s);
        self.c.triangle(a, b, c, RIM);
        let [a, b, c] = corners(size);
        self.c.triangle(a, b, c, colour);
    }

    /// Words on their outline; returns their width.
    fn text(&mut self, at: [f32; 2], size: f32, words: &str, colour: Colour, align: Align) -> f32 {
        self.c
            .text_rimmed(at, size, words, colour, RIM_TEXT, 1.5 * self.s, align)
    }

    /// **A ground behind what was drawn since `mark`** (an index into the
    /// canvas's instances): the rectangle on the present plane round
    /// everything since then drawn on it (or on another entry of the same
    /// plane), `pad` wider across and up and down, filled in `colour` and put
    /// first, so it lies under them.
    fn ground_behind(&mut self, mark: usize, pad: [f32; 2], colour: Colour) {
        let Some(panel) = self.c.instances[mark..].last().map(|i| i.panel) else {
            return;
        };
        let inverse = self.c.panels[panel as usize].inverse;
        let on_plane =
            |i: &&crate::instrument::Instance| self.c.panels[i.panel as usize].inverse == inverse;
        let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for i in self.c.instances[mark..].iter().filter(on_plane) {
            let q = i.quad;
            for corner in [[q[0], q[1]], [q[2], q[1]], [q[2], q[3]], [q[0], q[3]]] {
                let p = apply(&inverse, corner);
                r = [
                    r[0].min(p[0]),
                    r[1].min(p[1]),
                    r[2].max(p[0]),
                    r[3].max(p[1]),
                ];
            }
        }
        let r = [r[0] - pad[0], r[1] - pad[1], r[2] + pad[0], r[3] + pad[1]];
        self.ground(mark, r, colour);
    }

    /// **A rectangle on the present plane put under what was drawn since
    /// `mark`**.
    fn ground(&mut self, mark: usize, r: [f32; 4], colour: Colour) {
        let before = self.c.instances.len();
        self.c.fill_rect(r, 0.0, colour);
        let ground: Vec<_> = self.c.instances.drain(before..).collect();
        self.c.instances.splice(mark..mark, ground);
    }

    /// Words centred on `centre` up and down as well as across.
    fn text_centred(&mut self, centre: [f32; 2], size: f32, words: &str, colour: Colour) -> f32 {
        let rise = self.c.atlas.cap_height(size);
        self.text(
            [centre[0], centre[1] + rise / 2.0],
            size,
            words,
            colour,
            Align::Centre,
        )
    }
}

// ------------------------------------------------------------ the console

/// The colour of heat at `share` of the scale's top: green below the second
/// threshold, amber below the third, red past it.
fn heat_colour(heat: f32) -> Colour {
    if heat >= HEAT_THRESHOLDS[2] {
        RED
    } else if heat >= HEAT_THRESHOLDS[1] {
        AMBER
    } else {
        GREEN
    }
}

/// **The heat's change a tick as the HUD shows it**: none while it stands
/// at nothing and would fall, which the rate alone (what comes in less what
/// the sinks take) reads as falling at every cold start.
fn heat_rate(hud: &HudState) -> f32 {
    if hud.heat <= 0.0 && hud.heat_rate < 0.0 {
        0.0
    } else {
        hud.heat_rate
    }
}

/// **The heat's trend**, the triangle beside its value: pointing up (0
/// degrees) rising, down (180) falling, none steady.
fn heat_trend(hud: &HudState) -> Option<f32> {
    let rate = heat_rate(hud);
    (rate.abs() > 1e-4).then_some(if rate > 0.0 { 0.0 } else { 180.0 })
}

/// **A pose for an element** (`instrument::Panel`): how far it is tilted
/// back about its foot, yawed and rolled, and the vertical field of the
/// camera it is seen through, radians; and `keep`, the share of its flat
/// height it stands on the frame, what is drawn on the plane stretched up it
/// to that (`Panel::keeping_height`), so a steep tilt does not flatten it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub tilt: f32,
    pub yaw: f32,
    pub roll: f32,
    pub field: f32,
    pub keep: f32,
}

/// **The console's pose**, measured off the reference: its elements either
/// side of the radar lie on a console nearly flat to the eye, so they
/// narrow and lean in toward a vanishing point just above the frame's
/// centre. On a plane tilted by `t` the lines up it meet at `F / tan t`
/// above the centre (`F` the camera's focal length), and a point's lean is
/// its distance across from the centre over its height below that point.
/// The reference's heat bar, a fifth of the half-width right of the centre
/// low in the frame, leans in by 0.35 of its height (its edges, measured
/// pixel by pixel, 2026-09-28), which puts the point 58 lines (of 1080)
/// above the centre: 86 degrees on the cockpit's 60-degree camera. **The
/// owner's pick, from renders at 86 and the grid: 82 on the 60-degree
/// camera** (2026-09-28, "that's it, lock that in"). Its scale stands about
/// 217 lines tall, near what the flat bar is (230): so it keeps 0.95 of
/// that. Degrees. `MERCS_HUD_POSE=tilt,yaw,roll,field,keep` sets them, to
/// try.
const CONSOLE_TILT: f32 = 82.0;
const CONSOLE_FIELD: f32 = 60.0;
const CONSOLE_KEEP: f32 = 0.95;

/// The console's pose, from `MERCS_HUD_POSE` where it is given.
fn console_pose() -> Pose {
    static POSE: std::sync::OnceLock<Pose> = std::sync::OnceLock::new();
    *POSE.get_or_init(|| {
        let given: Vec<f32> = std::env::var("MERCS_HUD_POSE")
            .ok()
            .map(|v| v.split(',').filter_map(|p| p.trim().parse().ok()).collect())
            .unwrap_or_default();
        let at = |k: usize, default: f32| given.get(k).copied().unwrap_or(default).to_radians();
        Pose {
            tilt: at(0, CONSOLE_TILT),
            yaw: at(1, 0.0),
            roll: at(2, 0.0),
            field: at(3, CONSOLE_FIELD),
            keep: given.get(4).copied().unwrap_or(CONSOLE_KEEP),
        }
    })
}

/// **The console with no pose** (B7): not tilted, yawed or rolled, so it is
/// drawn flat on the frame (`Panel::posed` gives the frame's own plane) and
/// keeps its height; a headset's plane leans it.
fn flat_pose() -> Pose {
    Pose {
        tilt: 0.0,
        yaw: 0.0,
        roll: 0.0,
        field: CONSOLE_FIELD.to_radians(),
        keep: CONSOLE_KEEP,
    }
}

/// **A bar of the console**, its outer edge `x_out` from the frame's
/// centre (negative left), what the heat and speed bars share: its extent
/// on the frame `[x0, y0, x1, y1]`, which side its scale stands on, and the
/// plane it lies on, entered.
struct Bar {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    /// +1 when the scale runs out to the right, -1 to the left.
    side: f32,
    plane: Panel,
}

/// How far a bar stands from the frame's centre, its width, its foot above
/// the frame's, its height and the pad round it, at 1080 lines. **Where it
/// stands, its width and its pips are the reference's** (the owner,
/// 2026-09-29: "wider and shorter vertically", then "push the speed and
/// heat bars a little further out" and check the overlay), measured by
/// threshold off it at 1080 lines (`row_fit.py`, `pips.py`, scratch): the
/// row centred 22 left of the frame's middle, the pips' inner edges 218
/// from it at their foot, 27 wide, their foot 24 above the frame's, a pip
/// 5.3 tall every 8.2. Its height, kept 0.95 on the plane, lands its top on
/// the reference's, 836.
const BAR_INSET: f32 = 219.0;
const BAR_WIDTH: f32 = 27.0;
const BAR_FOOT: f32 = 24.0;
const BAR_HEIGHT: f32 = 230.0;
const BAR_PAD: f32 = 4.0;
/// How much wider a scale's marks are drawn than their plane has them,
/// out from the rule.
const MARK_WIDEN: f32 = 1.5;
/// The words over a bar's top, the baselines' heights above it: its name,
/// and a warning. Its value is in the centre's box over its bracket, as the
/// reference has it (the owner, 2026-09-29).
const NAME_RISE: f32 = 10.0;
const WARNING_RISE: f32 = 32.0;
/// Its pips: 28 on the reference's pitch, 8.2 up a bar of 230, each a gap
/// of 2.7 from the next. The heat's bands no longer end on a pip's edge
/// (65 and 80 fall inside the 19th and 23rd); each pip takes the colour of
/// the heat at its middle.
const PIPS: usize = 28;
const PIP_GAP: f32 = 2.7;

/// **The console's plane** at the bottom row, what the bars and the radar
/// lie on: the plane of the console's pose through the bars' foot, and the
/// foot's height on the frame. Every point of a plane tilted about the
/// frame's horizontal lands at a height by how far up the plane it is, not
/// how far across, so the one plane serves every element in the row.
fn console_plane(size: (u32, u32), x: f32, s: f32, pose: Pose) -> (Panel, f32) {
    let foot = size.1 as f32 - BAR_FOOT * s + BAR_PAD * s;
    let plane = Panel::posed(size, [x, foot], pose.tilt, pose.yaw, pose.roll, pose.field);
    (plane, foot)
}

/// **The bars' stretch** up the console's plane: what keeps their height
/// (`Panel::keeping_height`), and the flat height it keeps, pad and all.
fn bar_stretch(plane: &Panel, x: f32, foot: f32, s: f32, pose: Pose) -> (f32, f32) {
    let height = (BAR_HEIGHT + 2.0 * BAR_PAD) * s;
    (
        plane.keeping_height([x, foot], foot - height, pose.keep),
        height,
    )
}

/// **A bar laid flat in `r`** on a display's page, its scale on `side`,
/// the frame's own plane entered.
fn flat_bar(pen: &mut Pen<'_, '_>, r: [f32; 4], side: f32) -> Bar {
    pen.c.enter(Panel::FLAT);
    Bar {
        x0: r[0],
        y0: r[1],
        x1: r[2],
        y1: r[3],
        side,
        plane: Panel::FLAT,
    }
}

/// Where a bar's words and symbol go: over and beside it on the HUD's
/// console, or on a display's page, the symbol under it and no name (the
/// page's warning is its own).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Words {
    Console,
    Page,
}

/// Lay a bar out on the console's pose and enter its plane.
fn bar(pen: &mut Pen<'_, '_>, side: f32, pose: Pose) -> Bar {
    let s = pen.s;
    let w = pen.c.size.0 as f32;
    let inner = w / 2.0 + side * BAR_INSET * s;
    let (x0, x1) = if side > 0.0 {
        (inner, inner + BAR_WIDTH * s)
    } else {
        (inner - BAR_WIDTH * s, inner)
    };
    let x = (x0 + x1) / 2.0;
    let (plane, foot) = console_plane(pen.c.size, x, s, pose);
    let y1 = foot - BAR_PAD * s;
    let y0 = y1 - BAR_HEIGHT * s;
    let (k, _) = bar_stretch(&plane, x, foot, s, pose);
    let plane = plane.stretched(foot, k);
    pen.c.enter(plane);
    Bar {
        x0,
        y0,
        x1,
        y1,
        side,
        plane,
    }
}

impl Bar {
    /// Its frame, and a pip `k` of [`PIPS`] from the foot lit in `lit` or
    /// unlit, each a rectangle on the plane.
    fn frame(&self, pen: &mut Pen<'_, '_>) {
        let p = BAR_PAD * pen.s;
        pen.frame(
            [self.x0 - p, self.y0 - p, self.x1 + p, self.y1 + p],
            1.5 * pen.s,
            DIM,
        );
    }

    fn pip(&self, pen: &mut Pen<'_, '_>, k: usize, lit: Option<Colour>) {
        let step = (self.y1 - self.y0) / PIPS as f32;
        let gap = PIP_GAP * pen.s;
        let bottom = self.y1 - k as f32 * step;
        let r = [
            self.x0,
            bottom - step + gap / 2.0,
            self.x1,
            bottom - gap / 2.0,
        ];
        match lit {
            Some(colour) => pen.fill(r, pen.s, colour, true),
            None => pen.fill(r, pen.s, UNLIT, false),
        }
    }

    /// Where `share` of the way up the bar stands on its plane.
    fn at(&self, share: f32) -> f32 {
        self.y1 - share * (self.y1 - self.y0)
    }

    /// The scale's rule up the bar's outer side.
    fn rule_x(&self, s: f32) -> f32 {
        if self.side > 0.0 {
            self.x1 + BAR_PAD * s + 2.0 * s
        } else {
            self.x0 - BAR_PAD * s - 2.0 * s
        }
    }

    fn rule(&self, pen: &mut Pen<'_, '_>) {
        let (s, x) = (pen.s, self.rule_x(pen.s));
        let p = BAR_PAD * s;
        pen.line([x, self.y1 + p], [x, self.y0 - p], 2.5 * s, GREEN);
    }

    /// **A mark of the scale**: a tick running out from the rule at `share`
    /// as wide as its number, the number just under it, as the reference
    /// numbers the heat bar; the two widened out from the rule by
    /// `MARK_WIDEN` (the owner, 2026-09-29: the heat bar's "a bit wider to
    /// the right", the speed bar's "out to the left"), on the bar's plane
    /// widened so, which is entered again after.
    fn mark(&self, pen: &mut Pen<'_, '_>, share: f32, words: &str, tick: Colour, colour: Colour) {
        let s = pen.s;
        let (x, y) = (self.rule_x(s), self.at(share));
        pen.c.enter(self.plane.widened(x, MARK_WIDEN));
        self.mark_on(pen, x, y, words, tick, colour);
        pen.c.enter(self.plane);
    }

    fn mark_on(
        &self,
        pen: &mut Pen<'_, '_>,
        x: f32,
        y: f32,
        words: &str,
        tick: Colour,
        colour: Colour,
    ) {
        let s = pen.s;
        let size = 18.0 * s;
        let across = pen.c.atlas.width(size, words) + 3.0 * s;
        pen.line([x, y], [x + self.side * across, y], 1.5 * s, tick);
        let rise = pen.c.atlas.cap_height(size);
        let align = if self.side > 0.0 {
            Align::Left
        } else {
            Align::Right
        };
        pen.text(
            [x + self.side * 2.0 * s, y + 3.0 * s + rise],
            size,
            words,
            colour,
            align,
        );
    }

    /// A point of the plane on the frame, for the words drawn flat.
    fn on_frame(&self, p: [f32; 2]) -> [f32; 2] {
        apply(&self.plane.forward, p)
    }

    /// Where a page draws the bar's symbol: under its foot.
    fn symbol_under(&self, s: f32) -> [f32; 2] {
        self.on_frame([(self.x0 + self.x1) / 2.0, self.y1 + 22.0 * s])
    }

    /// **A page's value over the bar**, whole, centred on it just over its
    /// top (the owner, 2026-09-29, in place of the scale's marks).
    /// With `trend`, a small triangle after it pointing that many degrees
    /// clockwise from up (the heat rising or falling, as the HUD's box has
    /// it), the pair centred on the bar.
    fn value_over(&self, pen: &mut Pen<'_, '_>, words: &str, colour: Colour, trend: Option<f32>) {
        let s = pen.s;
        let size = PAGE_VALUE * s;
        let at = self.on_frame([(self.x0 + self.x1) / 2.0, self.y0 - (BAR_PAD + 6.0) * s]);
        let Some(turn) = trend else {
            pen.text(at, size, words, colour, Align::Centre);
            return;
        };
        let (across, mark, gap) = (pen.c.atlas.width(size, words), 5.0 * s, 4.0 * s);
        let left = at[0] - (across + gap + 2.0 * mark) / 2.0;
        pen.text([left, at[1]], size, words, colour, Align::Left);
        let rise = pen.c.atlas.cap_height(size) / 2.0;
        pen.triangle(
            [left + across + gap + mark, at[1] - rise],
            mark,
            turn,
            colour,
        );
    }
}

/// **The heat symbol**: three rising waves, as the reference draws by its
/// heat bar.
fn heat_symbol(pen: &mut Pen<'_, '_>, centre: [f32; 2], size: f32, colour: Colour) {
    for k in [-1.0f32, 0.0, 1.0] {
        let x = centre[0] + k * size * 0.32;
        let points: Vec<[f32; 2]> = (0..=12)
            .map(|i| {
                let t = i as f32 / 12.0;
                let y = centre[1] + size * (0.5 - t);
                [x + (t * std::f32::consts::TAU).sin() * size * 0.1, y]
            })
            .collect();
        for pair in points.windows(2) {
            pen.c.line(pair[0], pair[1], size * 0.09 + 2.0 * pen.s, RIM);
        }
        pen.c.polyline(&points, size * 0.09, colour, false);
    }
}

/// **The speed symbol**, the board's: a dial's arc with its needle.
fn speed_symbol(pen: &mut Pen<'_, '_>, centre: [f32; 2], size: f32, colour: Colour) {
    let k = size / 22.0;
    let hub = [centre[0], centre[1] + 2.0 * k];
    let reach = 120f32.to_radians();
    pen.arc(hub, 10.0 * k, 2.0 * k, -reach, 2.0 * reach, colour);
    pen.line(hub, [hub[0] + 6.0 * k, hub[1] - 6.0 * k], 2.0 * k, colour);
    pen.c.disc(hub, 2.0 * k, colour);
}

/// **The heat bar**, right of the radar at the foot of the frame, on the
/// console's pose: lit pips rising against the scale to the last threshold
/// (the shutdown certain), in the colour of the band each stands in; on its
/// right the scale's marks at 25, 50 and 75, as the reference numbers it;
/// the heat symbol at its foot; its name over it, and the warning over that
/// while a shutdown is due, blinking (its number and which way it goes are
/// the centre's box's). All of it on one plane, turned in 3D about the bar's foot.
fn heat(pen: &mut Pen<'_, '_>, hud: &HudState, blink: bool, pose: Pose) {
    let b = bar(pen, 1.0, pose);
    heat_bar(pen, hud, blink, &b, Words::Console);
}

/// **The heat bar on `b`**, the HUD's or a page's.
fn heat_bar(pen: &mut Pen<'_, '_>, hud: &HudState, blink: bool, b: &Bar, words: Words) {
    let s = pen.s;
    let top = HEAT_THRESHOLDS[3];
    b.frame(pen);
    let lit = ((hud.heat / top).clamp(0.0, 1.0) * PIPS as f32).round() as usize;
    for k in 0..PIPS {
        let level = (k as f32 + 0.5) / PIPS as f32 * top;
        b.pip(pen, k, (k < lit).then(|| heat_colour(level)));
    }
    // **The scale on the right, as the reference draws it**: a green line
    // up the bar's side, and at each quarter a green tick running out from
    // it with its number just under the tick, 75 red, 50 yellow, 25 green.
    // A page has none (the owner, 2026-09-29): its value stands over the bar.
    if words == Words::Console {
        b.rule(pen);
        for (mark, colour) in [(25.0f32, GREEN), (50.0, YELLOW), (75.0, RED)] {
            b.mark(pen, mark / top, &format!("{mark}"), GREEN, colour);
        }
    }
    // Over the bar's top, the words upright and flat, and the heat symbol by
    // its foot: far up a plane so nearly flat to the eye, they would be
    // foreshortened past reading. Its number is the centre's, boxed over
    // the right bracket.
    pen.c.flat();
    if words == Words::Page {
        heat_symbol(pen, b.symbol_under(s), 22.0 * s, RED);
        let value = format!("{}", hud.heat.max(0.0).floor() as i32);
        let trend = heat_trend(hud);
        b.value_over(pen, &value, heat_colour(hud.heat), trend);
        return;
    }
    let symbol = b.on_frame([b.x0 - 22.0 * s, b.y1 - 12.0 * s]);
    heat_symbol(pen, symbol, 22.0 * s, RED);
    let head = b.on_frame([(b.x0 + b.x1) / 2.0, b.y0 - 4.0 * s]);
    pen.text(
        [head[0], head[1] - NAME_RISE * s],
        15.0 * s,
        "HEAT",
        LABEL,
        Align::Centre,
    );
    // **The water's cooling** (item 11): a blue rule up the bar's left side
    // while the Mech stands in water, and its word over the bar where no
    // warning stands there.
    let cooling = hud.water_cooling > 0.0;
    if cooling {
        let foot = b.on_frame([b.x0 - 5.0 * s, b.y1]);
        let top = b.on_frame([b.x0 - 5.0 * s, b.y0]);
        pen.line(foot, top, 3.0 * s, WATER);
    }
    let warning = match hud.heat_warning {
        HeatWarning::Imminent if blink => Some(("SHUTDOWN", RED)),
        HeatWarning::Overridden => Some(("OVERRIDE", AMBER)),
        _ if cooling => Some(("COOLING", WATER)),
        _ => None,
    };
    if let Some((words, colour)) = warning {
        pen.text(
            [head[0], head[1] - WARNING_RISE * s],
            18.0 * s,
            words,
            colour,
            Align::Centre,
        );
    }
}

/// How many of the speed bar's pips are reverse's, at the foot: four, at
/// half the forward scale (the owner, 2026-09-29: "reverse is rarely used
/// and is less important"), so they span half the top speed as the rest
/// span all of it.
const REVERSE_PIPS: usize = 4;

/// **The speed bar**, the heat bar's mirror left of the radar: its pips
/// lit green to the speed against the chassis's top speed, the reverse's
/// four at its foot lit amber backing up; on its left the scale, 0 where
/// reverse gives way to forward and the top speed at the top; the
/// throttle's caret on the rule, white, amber in reverse; its name over it
/// (the speed itself is the centre's box's).
fn speed(pen: &mut Pen<'_, '_>, hud: &HudState, pose: Pose) {
    let b = bar(pen, -1.0, pose);
    speed_bar(pen, hud, &b, Words::Console);
}

/// **The speed bar on `b`**, the HUD's or a page's.
fn speed_bar(pen: &mut Pen<'_, '_>, hud: &HudState, b: &Bar, words: Words) {
    let s = pen.s;
    let forward = PIPS - REVERSE_PIPS;
    let top = hud.top_speed_kph.max(1) as f32;
    let kph = hud.speed_kph.unsigned_abs() as f32;
    let (ahead, back) = if hud.reverse {
        (
            0,
            ((kph / (top / 2.0)).clamp(0.0, 1.0) * REVERSE_PIPS as f32).round() as usize,
        )
    } else {
        (
            ((kph / top).clamp(0.0, 1.0) * forward as f32).round() as usize,
            0,
        )
    };
    b.frame(pen);
    for k in 0..PIPS {
        let lit = if k < REVERSE_PIPS {
            (REVERSE_PIPS - 1 - k < back).then_some(AMBER)
        } else {
            (k - REVERSE_PIPS < ahead).then_some(GREEN)
        };
        b.pip(pen, k, lit);
    }
    let zero = REVERSE_PIPS as f32 / PIPS as f32;
    if words == Words::Console {
        b.rule(pen);
        b.mark(pen, zero, "0", LABEL, LABEL);
        b.mark(pen, 1.0, &format!("{}", hud.top_speed_kph), LABEL, LABEL);
    }
    // **The throttle's caret** on the rule's outer side, pointing in: the
    // throttle's share of the forward pips, or of reverse's backing up.
    let throttle = hud.throttle.clamp(0.0, 1.0);
    let share = if hud.reverse {
        zero * (1.0 - throttle)
    } else {
        zero + (1.0 - zero) * throttle
    };
    let x = match words {
        Words::Console => b.rule_x(s),
        // On a page, against the dimming ground's inner edge.
        Words::Page => {
            let unit = s / PAGE_S;
            if b.side > 0.0 {
                b.x1 + PAGE_GROUND_SIDE * unit - 2.5 * s
            } else {
                b.x0 - PAGE_GROUND_SIDE * unit + 2.5 * s
            }
        }
    };
    let y = b.at(share);
    let out = b.side;
    let tip = [x + out * 2.5 * s, y];
    let colour = if hud.reverse { AMBER } else { FLASH };
    pen.c.triangle(
        [tip[0] - out * 1.5 * s, y],
        [x + out * 15.5 * s, y - 7.5 * s],
        [x + out * 15.5 * s, y + 7.5 * s],
        RIM,
    );
    pen.c.triangle(
        tip,
        [x + out * 14.0 * s, y - 6.0 * s],
        [x + out * 14.0 * s, y + 6.0 * s],
        colour,
    );
    masc_gauge(pen, hud, b, words);
    pen.c.flat();
    if words == Words::Page {
        let colour = if hud.reverse { AMBER } else { GREEN };
        speed_symbol(pen, b.symbol_under(s), 22.0 * s, colour);
        // The speed whole, `R` before it backing up, as the HUD's box has it.
        let kph = hud.speed_kph.unsigned_abs();
        let value = if hud.reverse {
            format!("R {kph}")
        } else {
            format!("{kph}")
        };
        b.value_over(pen, &value, colour, None);
        return;
    }
    let symbol = b.on_frame([b.x1 + 22.0 * s, b.y1 - 12.0 * s]);
    let colour = if hud.reverse { AMBER } else { GREEN };
    speed_symbol(pen, symbol, 22.0 * s, colour);
    let head = b.on_frame([(b.x0 + b.x1) / 2.0, b.y0 - 4.0 * s]);
    pen.text(
        [head[0], head[1] - NAME_RISE * s],
        15.0 * s,
        "SPEED",
        LABEL,
        Align::Centre,
    );
    // **The MASC's word** (`RULE` 147) over the bar while it is engaged,
    // where the heat bar's own warnings stand over it; red while its gauge
    // costs the legs (148).
    if hud.masc {
        pen.text(
            [head[0], head[1] - WARNING_RISE * s],
            18.0 * s,
            "MASC",
            if hud.masc_over { RED } else { AMBER },
            Align::Centre,
        );
    }
}

/// **The MASC's gauge** (`RULE` 148, ADR 0320), a narrow column up the speed
/// bar's inner side, where the heat bar has the water's rule: filled from its
/// foot to the charge, amber, red from the threshold on, with the threshold
/// ticked across it. Drawn while there is any charge.
fn masc_gauge(pen: &mut Pen<'_, '_>, hud: &HudState, b: &Bar, words: Words) {
    if hud.masc_charge <= 0.0 {
        return;
    }
    let s = pen.s;
    let (off, width) = match words {
        Words::Console => ((BAR_PAD + 6.5) * s, 6.0 * s),
        // Inside the page's dimming ground.
        Words::Page => {
            let unit = s / PAGE_S;
            (PAGE_GROUND_SIDE * unit * 0.6, PAGE_GROUND_SIDE * unit * 0.6)
        }
    };
    let x = if b.side > 0.0 { b.x0 - off } else { b.x1 + off };
    let (left, right) = (x - width / 2.0, x + width / 2.0);
    pen.fill([left, b.y0, right, b.y1], 0.0, UNLIT, false);
    let colour = if hud.masc_over { RED } else { AMBER };
    let top = b.at(hud.masc_charge.clamp(0.0, 1.0));
    pen.fill([left, top, right, b.y1], 0.0, colour, false);
    let mark = b.at(mercs_sim::masc::THRESHOLD as f32 / mercs_sim::masc::FULL_CHARGE as f32);
    pen.line(
        [left - 2.0 * s, mark],
        [right + 2.0 * s, mark],
        2.0 * s,
        FLASH,
    );
}

// ------------------------------------------------------------ the weapons

/// A lost weapon's hatching and its ground, a numeral on a lit square, and
/// a lost weapon's unlit numerals.
const HATCH: Colour = [255, 59, 48, 128];
const HATCH_GROUND: Colour = [255, 59, 48, 31];
const ON_FILL: Colour = [4, 18, 10, 255];
const LOST_DIM: Colour = [255, 59, 48, 102];
/// The groups a weapon may be in: one of five, the original's.
const GROUPS: u8 = 5;

/// **What a weapon's status column says**, by what the game tracks: lost to
/// a critical hit, dry, or where it is in its cycle, recycling with the
/// seconds left and the share spent.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Status {
    Ready,
    Firing,
    Recycling { left: f32, spent: f32 },
    Empty,
    Lost,
}

fn status_of(weapon: &mercs_render::hud::WeaponState) -> Status {
    use mercs_render::hud::WeaponPhase;
    if weapon.destroyed {
        Status::Lost
    } else if weapon.rounds == Some(0) {
        Status::Empty
    } else {
        match weapon.phase {
            WeaponPhase::Firing => Status::Firing,
            WeaponPhase::Recycling => Status::Recycling {
                left: weapon.recycle_left_s,
                spent: weapon.recycle_spent,
            },
            _ => Status::Ready,
        }
    }
}

/// The weapons the table lists, in the chassis's own order (the HUD's slots
/// are the recovered columns', laid out by location).
/// **Whether weapon `w` is in `group`** (from zero): its set under `RULE`
/// 142 (tester feedback item 29, [`HudState::weapon_groups`]), else its one
/// group, the last group holding any past the fifth.
pub(crate) fn in_group(hud: &HudState, w: &mercs_render::hud::WeaponState, group: u8) -> bool {
    match hud
        .weapon_groups
        .and_then(|sets| sets.get(usize::from(w.slot)).copied())
    {
        Some(set) => group < 8 && set & (1 << group) != 0,
        None => w.group.min(GROUPS - 1) == group,
    }
}

fn table_rows(hud: &HudState) -> Vec<&mercs_render::hud::WeaponState> {
    let mut rows: Vec<_> = hud.weapons.iter().filter(|w| w.present).collect();
    rows.sort_by_key(|w| w.slot);
    rows
}

/// `∞`, the board's: two rings touching, so no glyph is asked of the font.
fn endless(pen: &mut Pen<'_, '_>, at: [f32; 2], colour: Colour) {
    let s = pen.s;
    for side in [-1.0f32, 1.0] {
        pen.ring([at[0] + side * 4.2 * s, at[1]], 3.8 * s, 1.8 * s, colour);
    }
}

/// **Hatching** across `r` at 45 degrees, a line every `pitch`, no rim.
fn hatch(pen: &mut Pen<'_, '_>, r: [f32; 4], pitch: f32, colour: Colour) {
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    let mut k = -h;
    while k < w {
        let (t0, t1) = ((-k).max(0.0), (w - k).min(h));
        if t1 > t0 {
            pen.c.line(
                [r[0] + k + t0, r[3] - t0],
                [r[0] + k + t1, r[3] - t1],
                1.5 * pen.s,
                colour,
            );
        }
        k += pitch;
    }
}

// ------------------------------------------------------------ the centre

/// **The centre's brackets**, the board's, at 1080 lines about the frame's
/// middle: how far out each stands, its top and foot, the length of its
/// hooks, and a tick every so far down it.
const BRACKET_OUT: f32 = 250.0;
const BRACKET_TOP: f32 = -152.0;
const BRACKET_FOOT: f32 = 160.0;
const BRACKET_HOOK: f32 = 14.0;
const BRACKET_TICK: f32 = 52.0;
/// The boxes over the brackets, speed and heat: their width, height and
/// top.
const HEAD_BOX: [f32; 2] = [76.0, 34.0];
const HEAD_TOP: f32 = -196.0;
/// The lines beside the brackets, the groups' and the target's: the first's
/// height and the step between them.
const LINES_TOP: f32 = -126.0;
const LINE_STEP: f32 = 28.0;

/// **A fire group's line**, beside the left bracket: the group, its first
/// weapon's name with how many share it, and what the group can do.
#[derive(Debug, Clone, PartialEq)]
struct GroupLine {
    group: u8,
    name: String,
    status: String,
    status_colour: Colour,
    name_colour: Colour,
}

/// **The groups' lines**, the board's rule: of a group's weapons, those not
/// lost or dry are live; every live one ready reads RDY, some ready `RDY
/// n/m`, none the soonest recycle's seconds, and none live EMPTY. Its name
/// yellow while the target stands outside every live one's band.
fn groups_of(hud: &HudState) -> Vec<GroupLine> {
    let rows = table_rows(hud);
    let distance = target_metres(hud);
    (0..GROUPS)
        .filter_map(|group| {
            let members: Vec<_> = rows.iter().filter(|w| in_group(hud, w, group)).collect();
            if members.is_empty() {
                return None;
            }
            let statuses: Vec<Status> = members.iter().map(|w| status_of(w)).collect();
            let live: Vec<(usize, Status)> = statuses
                .iter()
                .copied()
                .enumerate()
                .filter(|(_, s)| !matches!(s, Status::Lost | Status::Empty))
                .collect();
            let ready = live
                .iter()
                .filter(|(_, s)| matches!(s, Status::Ready | Status::Firing))
                .count();
            let (status, status_colour) = if live.is_empty() {
                ("EMPTY".to_owned(), RED)
            } else if ready == live.len() {
                ("RDY".to_owned(), GREEN)
            } else if ready > 0 {
                (format!("RDY {ready}/{}", live.len()), GREEN)
            } else {
                let soonest = live
                    .iter()
                    .filter_map(|(_, s)| match s {
                        Status::Recycling { left, .. } => Some(*left),
                        _ => None,
                    })
                    .fold(f32::MAX, f32::min);
                (format!("{:.1}", soonest.min(99.9)), AMBER)
            };
            let outside = distance.is_some_and(|d| {
                !live.is_empty()
                    && live.iter().all(|(k, _)| {
                        let band = members[*k].band_m;
                        d < band[0] || d > band[1]
                    })
            });
            let name_colour = if live.is_empty() {
                RED
            } else if outside {
                YELLOW
            } else {
                GREEN
            };
            // Each kind of weapon in the group, in the chassis's order, with
            // how many: the board named a group by its first weapon, which
            // misreads a mixed one, and every archive Mech ships with its
            // whole loadout in one group.
            let mut kinds: Vec<(String, usize)> = Vec::new();
            for member in &members {
                let label = crate::cockpit_instruments::weapon_label(&member.name);
                match kinds.iter_mut().find(|(kind, _)| *kind == label) {
                    Some((_, count)) => *count += 1,
                    None => kinds.push((label, 1)),
                }
            }
            let name = kinds
                .iter()
                .map(|(kind, count)| {
                    if *count > 1 {
                        format!("{kind} \u{d7}{count}")
                    } else {
                        kind.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(" + ");
            Some(GroupLine {
                group: group + 1,
                name,
                status,
                status_colour,
                name_colour,
            })
        })
        .collect()
}

/// The target's distance in metres, while it stands.
pub(crate) fn target_metres(hud: &HudState) -> Option<f32> {
    hud.target
        .as_ref()
        .filter(|t| !t.destroyed)
        .map(|t| t.distance_units / mercs_sim::audio::UNITS_PER_METRE)
}

/// **What the lock is**, from the reticle the game picks
/// (`mercs_app::hud::reticle_kind`): a direct-fire weapon with the target in
/// its band, a guided weapon's dwell running, its lock made; none else.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Lock {
    InRange,
    Locking(f32),
    Locked,
}

fn lock_of(hud: &HudState) -> Option<Lock> {
    use mercs_render::hud::ReticleKind;
    match hud.reticle_kind {
        ReticleKind::Target | ReticleKind::MissileLock => Some(Lock::InRange),
        ReticleKind::PartialLock => Some(Lock::Locking(hud.lock_progress)),
        ReticleKind::GroupLock => Some(Lock::Locked),
        _ => None,
    }
}

/// **The centre**, the board's: the crosshair where the aim projects; two
/// tall brackets either side, the speed and the heat boxed over them; the
/// fire groups' lines outside the left, the target's range and the lock
/// outside the right; the target's box where it stands on the frame, its
/// name over it, its armour and range under it, the lock drawn round it;
/// the lock-on flourish closing on a new target; the shutdown's countdown
/// under the crosshair, blinking.
fn centre(pen: &mut Pen<'_, '_>, hud: &HudState, blink: bool, boot: Option<&crate::boot::Hud>) {
    let s = pen.s;
    let everything = pen.c.mark();
    let running = boot.is_none_or(|b| b.running);
    let (w, h) = (pen.c.size.0 as f32, pen.c.size.1 as f32);
    let middle = [w / 2.0, h / 2.0];
    let at = |dx: f32, dy: f32| [middle[0] + dx * s, middle[1] + dy * s];
    // The crosshair, on the aim.
    let aim = hud.reticle.map_or(middle, |(x, y)| [x as f32, y as f32]);
    if running {
        for (a, b) in [(0.0f32, -1.0f32), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)] {
            pen.line(
                [aim[0] + a * 9.0 * s, aim[1] + b * 9.0 * s],
                [aim[0] + a * 22.0 * s, aim[1] + b * 22.0 * s],
                3.0 * s,
                GREEN,
            );
        }
        pen.c.disc(aim, 2.0 * s, GREEN);
    } else if boot.is_some_and(|b| b.start_label) {
        pen.text_centred(aim, 18.0 * s, "START-UP", LABEL);
    }
    // The brackets, hooked in at their ends, ticked down their length.
    // **In a start-up they are its progress** (E9, the board's): unlit
    // outlines, lit from the foot at the ticks elapsed over its length,
    // their top hooks lit on the running tick, opening from their middle as
    // they are drawn in.
    let brackets = pen.c.mark();
    let fill = boot.map_or(1.0, |b| b.fill);
    let lit_to = BRACKET_FOOT - (BRACKET_FOOT - BRACKET_TOP) * fill;
    let ink = |lit: bool, on: Colour| if lit { on } else { UNLIT };
    for side in [-1.0f32, 1.0] {
        let x = side * BRACKET_OUT;
        let inward = -side;
        let corners = [
            at(x + inward * BRACKET_HOOK, BRACKET_TOP),
            at(x, BRACKET_TOP),
            at(x, BRACKET_FOOT),
            at(x + inward * BRACKET_HOOK, BRACKET_FOOT),
        ];
        // The top hook, the upright, the foot hook, in the order they
        // always were: a rim overlaps the next stroke.
        pen.line(corners[0], corners[1], 2.5 * s, ink(fill >= 1.0, GREEN));
        if fill >= 1.0 {
            pen.line(corners[1], corners[2], 2.5 * s, GREEN);
        } else {
            pen.line(corners[1], corners[2], 2.5 * s, UNLIT);
            if fill > 0.0 {
                pen.line(at(x, lit_to), corners[2], 2.5 * s, GREEN);
            }
        }
        pen.line(corners[2], corners[3], 2.5 * s, ink(fill > 0.0, GREEN));
        let mut y = BRACKET_TOP + BRACKET_TICK;
        while y < BRACKET_FOOT {
            pen.line(
                at(x + inward * 5.0, y),
                at(x + inward * 11.0, y),
                1.5 * s,
                ink(y >= lit_to, DIM),
            );
            y += BRACKET_TICK;
        }
    }
    // Closed, nothing: the clip's margin would leave a sliver at the middle.
    if boot.is_some_and(|b| b.brackets <= 0.0) {
        pen.c.drop_since(brackets);
    } else if let Some(open) = boot.map(|b| b.brackets).filter(|o| *o < 1.0) {
        let half = (BRACKET_FOOT - BRACKET_TOP) * open / 2.0 + 4.0;
        let mid = (BRACKET_FOOT + BRACKET_TOP) / 2.0;
        pen.c.clip_since(
            brackets,
            [0.0, at(0.0, mid - half)[1], w, at(0.0, mid + half)[1]],
        );
    }
    let less_flashing = crate::graphics_settings::reduce_flashing();
    let kph = pen.c.mark();
    head_boxes(pen, hud, &at, [true, false]);
    tube(
        pen.c,
        kph,
        boot.map_or(1.0, |b| b.kph),
        None,
        FLASH,
        less_flashing,
        s,
    );
    let heat = pen.c.mark();
    head_boxes(pen, hud, &at, [false, true]);
    // Shut down, its words go with it; it closes about the box's own rows,
    // onto KPH's line, whatever words stand over and under it.
    let shut = boot.filter(|b| b.shutdown);
    let boxed = shut.and_then(|_| pen.c.bounds_since(heat));
    if let Some(b) = shut {
        shutdown_words(pen, b.hold, &at);
    }
    tube(
        pen.c,
        heat,
        boot.map_or(1.0, |b| b.heat),
        boxed,
        FLASH,
        less_flashing,
        s,
    );
    // The rest waits for the reactor to run.
    if !running {
        if shut.is_none() {
            centre_warning(pen, hud, blink, &at);
        }
        return;
    }
    // The groups' lines, beside the left bracket.
    let left = -BRACKET_OUT;
    // Under `RULE` 142 the grid cursor's group, the one `\` flips (item 29).
    let selected_group = hud
        .group_cell
        .map(|(_, group)| group)
        .or_else(|| hud.weapons.iter().find(|w| w.selected).map(|w| w.group));
    for (k, line) in groups_of(hud).iter().enumerate() {
        let y = LINES_TOP + LINE_STEP * k as f32;
        let square = [at(left - 34.0, y - 10.0), at(left - 14.0, y + 10.0)];
        let fill = if line.name_colour == RED { RED } else { GREEN };
        let rect = [square[0][0], square[0][1], square[1][0], square[1][1]];
        // **`RULE` 135** (ADR 0267): a group in chain fire is its square's
        // outline and a green numeral, one in group fire the filled square
        // as before; with one toggle for the whole Mech every one is filled.
        let chain = hud
            .group_fire_by_group
            .is_some_and(|modes| !modes[usize::from(line.group.max(1) - 1).min(modes.len() - 1)]);
        let numeral = at(left - 24.0, y);
        let rise = pen.c.atlas.cap_height(18.0 * s) / 2.0;
        let words = format!("{}", line.group);
        if chain {
            // On the sky with no fill behind it, so the HUD's own rimmed
            // words, as the line's name is drawn.
            pen.frame(rect, 2.0 * s, fill);
            pen.text(
                [numeral[0], numeral[1] + rise],
                18.0 * s,
                &words,
                fill,
                Align::Centre,
            );
        } else {
            pen.fill(rect, 2.0 * s, fill, true);
            pen.c.text(
                [numeral[0], numeral[1] + rise],
                18.0 * s,
                &words,
                ON_FILL,
                Align::Centre,
            );
        }
        if selected_group == line.group.checked_sub(1) {
            let [l, t, r, b] = rect;
            let d = 3.0 * s;
            pen.frame([l - d, t - d, r + d, b + d], 1.5 * s, YELLOW);
        }
        let rise = pen.c.atlas.cap_height(20.0 * s) / 2.0;
        let name = at(left - 44.0, y);
        let width = pen.text(
            [name[0], name[1] + rise],
            20.0 * s,
            &line.name,
            line.name_colour,
            Align::Right,
        );
        // The status left of the name, at the board's place or clear of a
        // longer name.
        let status = [
            at(left - 150.0, y)[0].min(name[0] - width - 14.0 * s),
            name[1],
        ];
        pen.text(
            [status[0], status[1] + rise],
            20.0 * s,
            &line.status,
            line.status_colour,
            Align::Right,
        );
    }
    // The target's range and the lock, beside the right bracket.
    let lock = lock_of(hud);
    if let Some(metres) = target_metres(hud) {
        let rise = pen.c.atlas.cap_height(20.0 * s) / 2.0;
        let range = at(BRACKET_OUT + 44.0, LINES_TOP);
        pen.text(
            [range[0], range[1] + rise],
            20.0 * s,
            &format!("{} M", metres.round() as i32),
            GREEN,
            Align::Left,
        );
        let word = match lock {
            Some(Lock::InRange) => Some(("IN RANGE", LABEL)),
            Some(Lock::Locking(_)) => Some(("LOCKING", AMBER)),
            Some(Lock::Locked) => Some(("MISSILE LOCK", GREEN)),
            None => None,
        };
        if let Some((words, colour)) = word {
            let line = at(BRACKET_OUT + 44.0, LINES_TOP + LINE_STEP);
            pen.text(
                [line[0], line[1] + rise],
                20.0 * s,
                words,
                colour,
                Align::Left,
            );
        }
    }
    // **The running tick's pulse** (E9): the centre group (the brackets,
    // their boxes, the crosshair, the fire groups, the range) white, turning
    // green over its 0.35 s, with the beeps; not the target's box and its
    // lines drawn after.
    if let Some(pulse) = boot.map(|b| b.pulse).filter(|p| *p > 0.0) {
        pen.c.tint_since(everything, [255, 255, 255, 255], pulse);
    }
    target_box(pen, hud, lock);
    lead_marker(pen, hud);
    flourish(pen, hud);
    centre_warning(pen, hud, blink, &at);
}

/// **Shut down** (E9, the board's): SHUTDOWN steady over the HEAT box, and
/// a heat shutdown's hold counting down under it, to 0.0 and held there
/// while the heat is still above caution (the game's exit wants both). In
/// place of the countdown under the crosshair, which has done its work;
/// closing with the HEAT box, the last of the HUD.
fn shutdown_words(pen: &mut Pen<'_, '_>, hold: Option<f32>, at: &dyn Fn(f32, f32) -> [f32; 2]) {
    let s = pen.s;
    pen.text_centred(at(BRACKET_OUT, SHUTDOWN_WORD_Y), 20.0 * s, "SHUTDOWN", RED);
    if let Some(left) = hold {
        pen.text_centred(
            at(BRACKET_OUT, HOLD_WORD_Y),
            18.0 * s,
            &format!("HOLD {:.1}", left.max(0.0)),
            LABEL,
        );
    }
}

/// SHUTDOWN over the HEAT box and HOLD under it, the board's middles.
const SHUTDOWN_WORD_Y: f32 = -218.0;
const HOLD_WORD_Y: f32 = -140.0;

/// **The lead marker** (E7; `mercs_sim::lead`): a small ring in the
/// target's colour, a dot at its heart, where the selected weapon's shot
/// meets the moving target. The original drew a leftover sprite there under
/// a cheat code only.
fn lead_marker(pen: &mut Pen<'_, '_>, hud: &HudState) {
    let (Some((x, y)), Some(target)) = (hud.lead, hud.target.as_ref()) else {
        return;
    };
    if target.destroyed {
        return;
    }
    let s = pen.s;
    let at = [x as f32, y as f32];
    let colour = relation_colour(target.relation);
    pen.ring(at, LEAD_RADIUS * s, 2.0 * s, colour);
    pen.c.disc(at, 1.75 * s, colour);
}

/// The lead marker's ring, pixels at 1080 lines.
const LEAD_RADIUS: f32 = 9.0;

/// **The shutdown's countdown, under the crosshair**, or OVERRIDE.
fn centre_warning(
    pen: &mut Pen<'_, '_>,
    hud: &HudState,
    blink: bool,
    at: &dyn Fn(f32, f32) -> [f32; 2],
) {
    let warning = match (hud.heat_warning, hud.shutdown_in_s) {
        (HeatWarning::Imminent, Some(left)) if blink => Some((format!("SHUTDOWN  {left:.1}"), RED)),
        (HeatWarning::Overridden, _) => Some(("OVERRIDE".to_owned(), AMBER)),
        _ => None,
    };
    if let Some((words, colour)) = warning {
        pen.text_centred(at(0.0, 200.0), 24.0 * pen.s, &words, colour);
    }
}

/// **An element opening like a tube** (E9, the board's, after the original's
/// target pane warming up), applied to what was drawn since `mark`: at
/// `open` of the way, a point widening to a line (to 0.4), then the line
/// opening into the rectangle, what was drawn clipped between two `edge`
/// lines that dim as they part; `bounds` the rectangle it opens in, the
/// drawn instances' own where none is given. Nothing at 0 or less; as drawn
/// at 1. **With less flashing it fades up instead.** Lines in the frame's
/// own space; `s` the scale their widths are drawn at.
pub(crate) fn tube(
    c: &mut Canvas<'_>,
    mark: usize,
    open: f32,
    bounds: Option<[f32; 4]>,
    edge: Colour,
    less_flashing: bool,
    s: f32,
) {
    if open >= 1.0 {
        return;
    }
    if open <= 0.0 {
        c.drop_since(mark);
        return;
    }
    let Some(b) = bounds.or_else(|| c.bounds_since(mark)) else {
        return;
    };
    if less_flashing {
        c.fade_since(mark, open);
        return;
    }
    c.flat();
    let (cx, cy, w, h) = (
        (b[0] + b[2]) / 2.0,
        (b[1] + b[3]) / 2.0,
        b[2] - b[0],
        b[3] - b[1],
    );
    if open < 0.4 {
        c.drop_since(mark);
        let k = open / 0.4;
        c.line(
            [cx - w * k / 2.0, cy],
            [cx + w * k / 2.0, cy],
            2.5 * s,
            edge,
        );
        return;
    }
    let k = (open - 0.4) / 0.6;
    let half = (h * k).max(2.0) / 2.0;
    c.clip_since(mark, [b[0] - 6.0 * s, cy - half, b[2] + 6.0 * s, cy + half]);
    let fade = [
        edge[0],
        edge[1],
        edge[2],
        (f32::from(edge[3]) * (1.0 - k * 0.8)) as u8,
    ];
    c.line([b[0], cy - half], [b[2], cy - half], 2.0 * s, fade);
    c.line([b[0], cy + half], [b[2], cy + half], 2.0 * s, fade);
}

/// **The boxes over the brackets**: the speed over the left, `R` before it
/// backing up, and the heat over the right with which way it is going.
fn head_boxes(
    pen: &mut Pen<'_, '_>,
    hud: &HudState,
    at: &dyn Fn(f32, f32) -> [f32; 2],
    [speed, heat]: [bool; 2],
) {
    let s = pen.s;
    let [bw, bh] = HEAD_BOX;
    let middle_y = HEAD_TOP + bh / 2.0;
    let label = |pen: &mut Pen<'_, '_>, p: [f32; 2], words: &str, align| {
        let rise = pen.c.atlas.cap_height(16.0 * s) / 2.0;
        pen.text([p[0], p[1] + rise], 16.0 * s, words, LABEL, align);
    };
    // Speed.
    let colour = if hud.reverse { AMBER } else { GREEN };
    if speed {
        let (a, b) = (
            at(-BRACKET_OUT - bw / 2.0, HEAD_TOP),
            at(-BRACKET_OUT + bw / 2.0, HEAD_TOP + bh),
        );
        pen.frame([a[0], a[1], b[0], b[1]], 2.5 * s, colour);
        let kph = hud.speed_kph.unsigned_abs();
        let value = if hud.reverse {
            format!("R{kph}")
        } else {
            format!("{kph}")
        };
        pen.text_centred(at(-BRACKET_OUT, middle_y), 26.0 * s, &value, colour);
        label(
            pen,
            at(-BRACKET_OUT - bw / 2.0 - 8.0, middle_y),
            "KPH",
            Align::Right,
        );
    }
    if !heat {
        return;
    }
    // Heat.
    let colour = heat_colour(hud.heat);
    let (a, b) = (
        at(BRACKET_OUT - bw / 2.0, HEAD_TOP),
        at(BRACKET_OUT + bw / 2.0, HEAD_TOP + bh),
    );
    pen.frame([a[0], a[1], b[0], b[1]], 2.5 * s, colour);
    let value = format!("{}", hud.heat.round().max(0.0) as i32);
    pen.text_centred(at(BRACKET_OUT - 6.0, middle_y), 26.0 * s, &value, colour);
    if let Some(turn) = heat_trend(hud) {
        pen.triangle(at(BRACKET_OUT + 20.0, middle_y), 5.5 * s, turn, colour);
    }
    label(
        pen,
        at(BRACKET_OUT + bw / 2.0 + 8.0, middle_y),
        "HEAT",
        Align::Left,
    );
}

/// **The target's box**, the board's, where the target stands on the frame:
/// four corners in its relation's colour, as large as the recovered box
/// (held between the board's 22 and 60), its name over it, a Mech's armour
/// in ten segments and its range under it, and the lock round it: a ring in
/// range, a diamond drawing itself amber as the dwell runs, the diamond
/// closed with the lock made.
fn target_box(pen: &mut Pen<'_, '_>, hud: &HudState, lock: Option<Lock>) {
    use mercs_render::hud::TargetScreen;
    let s = pen.s;
    let Some(target) = hud.target.as_ref().filter(|t| !t.destroyed) else {
        return;
    };
    let Some(TargetScreen::OnScreen { x, y, half }) = target.screen else {
        return;
    };
    if !hud.target_box {
        return;
    }
    let (tx, ty) = (x as f32, y as f32);
    // **A nav point is no target to fight**: the game gives it no side, so
    // as a box it read as an enemy's, in red.
    if target.kind == TargetKind::NavPoint {
        nav_box(pen, target, [tx, ty]);
        return;
    }
    let hh = (half as f32).clamp(22.0 * s, 60.0 * s);
    let hw = hh * 0.75;
    let colour = relation_colour(target.relation);
    let l = 10.0 * s;
    for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let corner = [tx + a * hw, ty + b * hh];
        pen.line([corner[0], corner[1] - b * l], corner, 2.5 * s, colour);
        pen.line(corner, [corner[0] - a * l, corner[1]], 2.5 * s, colour);
    }
    let name = target_name(target);
    pen.text_centred([tx, ty - hh - 30.0 * s], 18.0 * s, &name, colour);
    if let Some(sections) = target.sections.as_ref() {
        let armour = sections
            .iter()
            .map(|section| {
                if section.destroyed {
                    0.0
                } else {
                    section.armour
                }
            })
            .sum::<f32>()
            / sections.len() as f32;
        let lit = (armour * 10.0 - 1e-6).ceil().max(0.0) as usize;
        let band = armour_colour(armour);
        for i in 0..10 {
            let x0 = tx - 30.0 * s + i as f32 * 6.0 * s;
            let r = [x0, ty + hh + 20.0 * s, x0 + 5.0 * s, ty + hh + 25.0 * s];
            if i < lit {
                pen.fill(r, 0.0, band, true);
            } else {
                pen.fill(r, 0.0, UNLIT, false);
            }
        }
    }
    let metres = target.distance_units / mercs_sim::audio::UNITS_PER_METRE;
    pen.text_centred(
        [tx, ty + hh + 38.0 * s],
        18.0 * s,
        &format!("{} M", metres.round() as i32),
        GREEN,
    );
    // **A thing an identification objective names** says so under its range:
    // NOT SCANNED in amber (the scratchpad's own words for it) until it is
    // identified, IDENTIFIED in green after, each with the count.
    if let Some(mark) = hud.identify_held {
        let count = mark.count;
        let (word, ink) = if mark.identified {
            ("IDENTIFIED", GREEN)
        } else {
            ("NOT SCANNED", AMBER)
        };
        pen.text_centred(
            [tx, ty + hh + 58.0 * s],
            18.0 * s,
            &format!("{word}  {} OF {}", count.done, count.total),
            ink,
        );
    }
    let r = hh + 12.0 * s;
    let diamond = [[tx, ty - r], [tx + r, ty], [tx, ty + r], [tx - r, ty]];
    match lock {
        Some(Lock::Locked) => {
            for k in 0..4 {
                pen.line(diamond[k], diamond[(k + 1) % 4], 2.5 * s, colour);
            }
        }
        Some(Lock::Locking(progress)) => {
            let drawn = progress.clamp(0.0, 1.0) * 4.0;
            for k in 0..4 {
                let share = (drawn - k as f32).clamp(0.0, 1.0);
                if share <= 0.0 {
                    break;
                }
                let (a, b) = (diamond[k], diamond[(k + 1) % 4]);
                let end = [a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share];
                pen.line(a, end, 2.5 * s, AMBER);
            }
        }
        Some(Lock::InRange) => pen.ring([tx, ty], r, 1.5 * s, LABEL),
        None => {}
    }
}

/// The target's readout line, as the game resolved it, in capitals.
fn target_name(target: &mercs_render::hud::TargetState) -> String {
    let end = target
        .name
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(target.name.len());
    String::from_utf8_lossy(&target.name[..end])
        .trim()
        .to_ascii_uppercase()
}

/// An armour share's colour, the board's bands: 60% and up green, down to
/// 25% yellow, under that red.
fn armour_colour(share: f32) -> Colour {
    if share >= 0.6 {
        GREEN
    } else if share >= 0.25 {
        YELLOW
    } else {
        RED
    }
}

/// **The lock-on flourish**: the recovered module's three rectangles
/// (`HudState::lock_on`), each at its age's size and spin, closing on the
/// new target, drawn in the board's style.
fn flourish(pen: &mut Pen<'_, '_>, hud: &HudState) {
    let s = pen.s;
    let colour = hud
        .target
        .as_ref()
        .map_or(GREEN, |t| relation_colour(t.relation));
    for ring in hud.lock_on.rings.iter().flatten() {
        let (cx, cy) = (ring.centre.0 as f32, ring.centre.1 as f32);
        let (hw, hh) = (ring.half.0 as f32, ring.half.1 as f32);
        if hw <= 0.0 || hh <= 0.0 {
            continue;
        }
        let (sin, cos) = ring.angle.to_radians().sin_cos();
        let corners = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
            .map(|(x, y)| [cx + x * cos - y * sin, cy + x * sin + y * cos]);
        for k in 0..4 {
            pen.line(corners[k], corners[(k + 1) % 4], 1.5 * s, colour);
        }
    }
}

// ------------------------------------------------------------ the lance

/// The text of a fixed buffer, NUL-ended, trimmed.
fn text_of(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_owned()
}

/// **Words fitted to `room`**: at `size` if they fit, else smaller down to
/// `least`, else cut with an ellipsis at `least`. Returns the words and
/// the size to draw them at.
fn fitted(pen: &Pen<'_, '_>, words: &str, size: f32, least: f32, room: f32) -> (String, f32) {
    let width = pen.c.atlas.width(size, words);
    if width <= room {
        return (words.to_owned(), size);
    }
    let shrunk = (size * room / width).max(least);
    if pen.c.atlas.width(shrunk, words) <= room {
        return (words.to_owned(), shrunk);
    }
    let mut cut: String = words.to_owned();
    while !cut.is_empty() && pen.c.atlas.width(least, &format!("{cut}...")) > room {
        cut.pop();
    }
    (format!("{}...", cut.trim_end()), least)
}

// ------------------------------------------------------------ the side panels

/// **The side panels lie on planes turned toward the eye**, as the owner's
/// reference draws its lance list on the left pillar and its weapons table
/// on the right console (the owner, 2026-09-29: "note the 3D effect in
/// their placement"). Each plane is **fitted to the reference by its
/// pixels** (`fit_panels.py`, scratch): a flat layout, its columns at
/// places the fit finds and its rows every [`SIDE_PITCH`], carried to the
/// 1920 by 1080 frame by a homography solved by least squares against every
/// word the reference's panel shows (1.3 pixels rms the table, 1.1 the
/// list). The reference's face is wider than Barlow Condensed's by about
/// 1.42 in the table and [`LANCE_WIDEN`] in the list (its words' width to
/// their cap height against ours), so the list's plane is widened by that
/// much and what is not text placed in its unwidened units; the table's
/// words keep Barlow's own width since ([`WEAPONS_WIDEN`]).
const SIDE_PITCH: f32 = 26.0;
/// The weapons table's plane, its first weapon's row at `v` 0 of the
/// reference's six; the last weapon keeps the reference's last row, so a
/// longer list grows up the plane.
const WEAPONS_PLANE: [f32; 9] = [
    0.540_050_5,
    -0.399_949_4,
    1385.208,
    -0.276_696_7,
    0.598_632,
    888.170_5,
    -0.000_355_9,
    -0.000_242_4,
    1.0,
];
const WEAPONS_ROWS: usize = 6;
/// **The table at the top right**: its units onto the target panel's plane
/// ([`TARGET_PLANE`]), its rows' pitch shrunk to that panel's
/// ([`TARGET_PITCH`] against [`SIDE_PITCH`]), which about matches how much
/// the bottom right's plane shortens them, and its rows' right end
/// ([`ROW_RIGHT`]) 4 inside that panel's ground's; its first row a row of
/// that panel's under that panel's first, so its header and ground clear
/// the frame's top at the near corner, as the board's do.
const TABLE_ON_TARGET: [f32; 9] = [
    1.0,
    0.0,
    TARGET_GROUND[2] - 4.0 - ROW_RIGHT,
    0.0,
    TARGET_PITCH / SIDE_PITCH,
    TARGET_PITCH,
    0.0,
    0.0,
    1.0,
];
/// **The table at the bottom left** (a cockpit whose displays stand in the
/// view's top right, the Atlas's; the owner, 2026-11-24): its units onto the
/// own Mech panel's plane ([`OWN_PLANE`]), which the panel has left for its
/// display in Active; its rows' pitch shrunk to that panel's ([`OWN_PITCH`]),
/// its rows' left end ([`ROW_LEFT`]) 4 inside that panel's ground's, and its
/// last row just over that panel's lowest (the labels' row), so a longer
/// list grows up the plane as the bottom right's does.
const TABLE_ON_OWN: [f32; 9] = [
    1.0,
    0.0,
    OWN_GROUND[0] + 4.0 - ROW_LEFT,
    0.0,
    OWN_PITCH / SIDE_PITCH,
    OWN_LABELS - 2.0 - (WEAPONS_ROWS as f32 - 1.0) * OWN_PITCH,
    0.0,
    0.0,
    1.0,
];
/// Where the weapons table is drawn ([`weapons`]): the reference's bottom
/// right, Active's top right, or the bottom left of a cockpit whose
/// displays stand in the top right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Table {
    BottomRight,
    TopRight,
    BottomLeft,
}
/// **Its words at Barlow Condensed's own width**, as the HUD's others are
/// (the owner, 2026-09-29: a step from the reference's wider face, and the
/// table the more compact for it), so its plane is not widened.
const WEAPONS_WIDEN: f32 = 1.0;
/// **Its columns**, laid out from the right, where the last group's
/// numeral keeps the fitted table's place, each as wide as what it holds at
/// that width (`640`, `1000`, `ER M LASER`, `EMPTY`): a quarter narrower
/// than the reference's, 333 units against 441. The ammunition and range
/// right-aligned on theirs, the name and status from theirs, the first
/// group's numeral's middle and the step to the next (the game's five).
const AMMO_RIGHT: f32 = 87.5;
const RANGE_RIGHT: f32 = 133.5;
const NAME_LEFT: f32 = 145.5;
const STATUS_LEFT: f32 = 244.5;
const GROUP_FIRST: f32 = 312.5;
const GROUP_STEP: f32 = 16.0;
/// The header's row over the first weapon's, and its words' places: the
/// ammunition's and range's middles over their numbers, the weapon's
/// middle, the status's left.
const HEADER_ROW: f32 = -23.0;
const AMMO_HEAD: f32 = 73.0;
const RANGE_HEAD: f32 = 115.5;
const WEAPON_HEAD: f32 = 190.0;
const STATUS_HEAD: f32 = 236.0;
/// A row's band either side of its words' middle, and its ends.
const ROW_BAND: f32 = 12.0;
const ROW_LEFT: f32 = 55.7;
const ROW_RIGHT: f32 = 388.5;
/// The words' sizes on the plane: the reference's caps 15.5 and 13.7 of
/// its units tall, Barlow's cap 0.7 of its size.
const TABLE_TEXT: f32 = 22.0;
const TABLE_HEAD_TEXT: f32 = 19.5;
/// A group's lit square behind its numeral, the reference's dark green.
const GROUP_LIT: Colour = [61, 226, 92, 80];
/// **A group in chain fire** (`RULE` 135, ADR 0267): its square outlined,
/// not lit, in the lit square's green at a line's strength, as MechWarrior
/// 5's weapon group panel marks a chain fire group apart from the rest.
const GROUP_CHAIN: Colour = [61, 226, 92, 230];
const GROUP_CHAIN_LINE: f32 = 1.5;

/// The lance list's plane, its first row (the player's) at `v` 0.
const LANCE_PLANE: [f32; 9] = [
    1.126_508,
    0.046_934_1,
    61.975_86,
    0.043_356_7,
    1.035_374,
    46.765_68,
    -0.000_000_4,
    0.000_247_7,
    1.0,
];
const LANCE_WIDEN: f32 = 1.32;
/// Its columns: the key's left, the rule, the designation's left, the
/// health bar's ends, the pilot's left.
const KEY_LEFT: f32 = 0.0;
const LANCE_RULE: f32 = 31.8;
const DESIGNATION_LEFT: f32 = 39.9;
const BAR_LEFT: f32 = 119.1;
const BAR_RIGHT: f32 = 197.6;
const PILOT_LEFT: f32 = 209.4;
const LANCE_TEXT: f32 = 21.0;
const PILOT_TEXT: f32 = 19.0;
/// The objectives under it: the rule over them, PRIMARY, a line's step, and
/// their words' size.
const OBJECTIVES_RULE: f32 = 28.0;
const OBJECTIVES_HEAD: f32 = 42.0;
const OBJECTIVE_STEP: f32 = 24.0;
const OBJECTIVE_TEXT: f32 = 18.0;

/// `a` times `b`, row-major 3 by 3.
fn times(a: [f32; 9], b: [f32; 9]) -> [f32; 9] {
    std::array::from_fn(|i| {
        let (r, c) = (i / 3, i % 3);
        (0..3).map(|j| a[r * 3 + j] * b[j * 3 + c]).sum()
    })
}

/// **A side panel's plane on this frame**: the fitted homography, placed by
/// the corner it keeps (`right` and `bottom` to the frame's), scaled by
/// the frame's height, and widened.
fn side_plane(size: (u32, u32), fitted: [f32; 9], right: bool, bottom: bool, widen: f32) -> Panel {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let s = h / 1080.0;
    let dx = if right { w - 1920.0 * s } else { 0.0 };
    let dy = if bottom { h - 1080.0 * s } else { 0.0 };
    let place = [s, 0.0, dx, 0.0, s, dy, 0.0, 0.0, 1.0];
    let wide = [widen, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    Panel::from_forward(times(times(place, fitted), wide))
}

/// **A side panel's plane, flat in a VR layout** (N20, [`FLAT_SIDES`]):
/// [`side_plane`] on the desktop and in the single-plane VR HUD; flat, one
/// canvas pixel a unit (by the frame's height) with its first row's origin
/// where the fitted plane puts it, while a VR layout draws.
fn side_panel(size: (u32, u32), fitted: [f32; 9], right: bool, bottom: bool, widen: f32) -> Panel {
    if !FLAT_SIDES.with(std::cell::Cell::get) {
        return side_plane(size, fitted, right, bottom, widen);
    }
    flat_panel(size, fitted, right, bottom, widen)
}

/// **A fitted plane laid flat**: one canvas pixel a unit (by the frame's
/// height), its origin where the fitted plane puts it, widened.
fn flat_panel(size: (u32, u32), fitted: [f32; 9], right: bool, bottom: bool, widen: f32) -> Panel {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let s = h / 1080.0;
    let dx = if right { w - 1920.0 * s } else { 0.0 };
    let dy = if bottom { h - 1080.0 * s } else { 0.0 };
    let place = [s, 0.0, dx, 0.0, s, dy, 0.0, 0.0, 1.0];
    let o = apply(&times(place, fitted), [0.0, 0.0]);
    let flat = [s, 0.0, o[0], 0.0, s, o[1], 0.0, 0.0, 1.0];
    let wide = [widen, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    Panel::from_forward(times(flat, wide))
}

/// The colour of a weapon's range in the table: its row's `ink`, and red
/// where the target stands so far that nothing would be left of the shot.
fn range_ink(
    weapon: &mercs_render::hud::WeaponState,
    distance: Option<f32>,
    ink: Colour,
) -> Colour {
    if weapon.nothing_m > 0.0 && distance.is_some_and(|d| d >= weapon.nothing_m) {
        RED
    } else {
        ink
    }
}

/// **The weapons table**, the reference's, on its plane at the frame's
/// bottom right: a row a weapon in the chassis's order under AMMO, RANGE,
/// WEAPON, STATUS and GROUP; its rounds or `∞`, its range (the far edge of
/// the band the reticle tests), its name as BattleTech writes it, its
/// status (RDY, FIRE, the recycle's seconds, EMPTY, DST), and the five
/// groups' numerals, its own on a lit square. The selected row outlined; a
/// row yellow while the target stands outside its band, its range red where
/// nothing would be left of the shot ([`range_ink`]); a lost weapon's red and
/// hatched.
///
/// **At the top right** (`top_right`, the Active cockpit's place, the
/// board's) the table lies on the target panel's fitted plane, which leans
/// as the lance list's does, its rows shrunk to that panel's pitch and its
/// right edge on the panel's; its header stays at the top and a longer list
/// grows down the plane.
///
/// **At the bottom left** ([`Table::BottomLeft`], [`TABLE_ON_OWN`]) it lies
/// on the own Mech panel's plane, its last row at that panel's foot, and a
/// longer list grows up the plane.
fn weapons(pen: &mut Pen<'_, '_>, hud: &HudState, place: Table) {
    let rows = table_rows(hud);
    if rows.is_empty() {
        return;
    }
    let k = WEAPONS_WIDEN;
    let top_right = place == Table::TopRight;
    let plane = match place {
        Table::TopRight => side_panel(
            pen.c.size,
            times(TARGET_PLANE, TABLE_ON_TARGET),
            true,
            false,
            k,
        ),
        Table::BottomRight => side_panel(pen.c.size, WEAPONS_PLANE, true, true, k),
        Table::BottomLeft => side_panel(pen.c.size, times(OWN_PLANE, TABLE_ON_OWN), false, true, k),
    };
    pen.c.enter(plane);
    // The plane carries the frame's scale: widths are in its own units.
    let scale = std::mem::replace(&mut pen.s, 1.0);
    let mark = pen.c.instances.len();
    // On the widened plane: a column's place, and the words' baselines.
    let at = |u: f32, v: f32| [u / k, v];
    let first = if top_right {
        0.0
    } else {
        WEAPONS_ROWS as f32 - rows.len() as f32
    };
    let head = (first * SIDE_PITCH) + HEADER_ROW;
    let rise_head = pen.c.atlas.cap_height(TABLE_HEAD_TEXT) / 2.0;
    let group_head = GROUP_FIRST + GROUP_STEP * f32::from(GROUPS - 1) / 2.0;
    for (words, u, align) in [
        ("AMMO", AMMO_HEAD, Align::Centre),
        ("RANGE", RANGE_HEAD, Align::Centre),
        ("WEAPON", WEAPON_HEAD, Align::Centre),
        ("STATUS", STATUS_HEAD, Align::Left),
        ("GROUP", group_head, Align::Centre),
    ] {
        let p = at(u, head + rise_head);
        pen.text(p, TABLE_HEAD_TEXT, words, GREEN, align);
    }
    let distance = target_metres(hud);
    let rise = pen.c.atlas.cap_height(TABLE_TEXT) / 2.0;
    let rows_drawn = rows.len();
    for (i, weapon) in rows.into_iter().enumerate() {
        let v = (first + i as f32) * SIDE_PITCH;
        let band = [ROW_LEFT / k, v - ROW_BAND, ROW_RIGHT / k, v + ROW_BAND];
        let status = status_of(weapon);
        let lost = status == Status::Lost;
        if lost {
            pen.c.fill_rect(band, 0.0, HATCH_GROUND);
            hatch(pen, band, 7.0, HATCH);
        }
        if weapon.selected {
            pen.frame(band, 1.5, GREEN);
        }
        let outside = distance.is_some_and(|d| d < weapon.band_m[0] || d > weapon.band_m[1]);
        let ink = if lost {
            RED
        } else if outside {
            YELLOW
        } else {
            GREEN
        };
        let base = v + rise;
        match weapon.rounds {
            None => endless(
                pen,
                at(AMMO_RIGHT - 12.0, v),
                if lost { RED } else { GREEN },
            ),
            Some(n) => {
                let colour = if lost || n == 0 { RED } else { GREEN };
                pen.text(
                    at(AMMO_RIGHT, base),
                    TABLE_TEXT,
                    &format!("{n}"),
                    colour,
                    Align::Right,
                );
            }
        }
        let range = format!("{}", weapon.band_m[1].round() as i32);
        let range_ink = range_ink(weapon, distance, ink);
        pen.text(
            at(RANGE_RIGHT, base),
            TABLE_TEXT,
            &range,
            range_ink,
            Align::Right,
        );
        let name = crate::cockpit_instruments::weapon_label(&weapon.name);
        pen.text(at(NAME_LEFT, base), TABLE_TEXT, &name, ink, Align::Left);
        let (words, colour) = match status {
            Status::Ready => ("RDY".to_owned(), GREEN),
            Status::Firing => ("FIRE".to_owned(), FLASH),
            Status::Empty => ("EMPTY".to_owned(), RED),
            Status::Lost => ("DST".to_owned(), RED),
            Status::Recycling { left, .. } => (format!("{left:.1}"), AMBER),
        };
        pen.text(
            at(STATUS_LEFT, base),
            TABLE_TEXT,
            &words,
            colour,
            Align::Left,
        );
        for g in 1..=GROUPS {
            let u = GROUP_FIRST + f32::from(g - 1) * GROUP_STEP;
            let colour = if lost { RED } else { GREEN };
            let (across, up) = (GROUP_STEP / 2.0 - 0.5, 9.5);
            // **`RULE` 142** (item 29): every group the weapon is in is lit,
            // and the grid cursor's cell is ringed.
            if hud.group_cell == Some((weapon.slot, g - 1)) {
                let d = 2.5;
                let ring = [
                    (u - across - d) / k,
                    v - up - d,
                    (u + across + d) / k,
                    v + up + d,
                ];
                pen.frame(ring, GROUP_CHAIN_LINE, YELLOW);
            }
            if in_group(hud, weapon, g - 1) {
                let square = [(u - across) / k, v - up, (u + across) / k, v + up];
                // **`RULE` 135** (ADR 0267): a group in chain fire is the
                // square's outline, one in group fire the lit square as
                // before; with one toggle for the whole Mech (`None`) every
                // group's square is lit, as before.
                let chain = !lost
                    && hud
                        .group_fire_by_group
                        .is_some_and(|modes| !modes[usize::from(g - 1)]);
                if chain {
                    pen.frame(square, GROUP_CHAIN_LINE, GROUP_CHAIN);
                } else {
                    let fill = if lost { LOST_DIM } else { GROUP_LIT };
                    pen.c.fill_rect(square, 1.5, fill);
                }
            }
            pen.text(
                at(u, base),
                TABLE_TEXT,
                &format!("{g}"),
                colour,
                Align::Centre,
            );
        }
    }
    // **Its ground is the table's own extent**, from the header's words to
    // the last row's band, not what was drawn: the selected row's outline
    // stood past the words and grew it up or down with the selection (the
    // owner, 2026-09-30).
    let last = (first + rows_drawn as f32 - 1.0) * SIDE_PITCH;
    let left = (ROW_LEFT.min(AMMO_HEAD - pen.c.atlas.width(TABLE_HEAD_TEXT, "AMMO") / 2.0)) / k;
    let ground = [
        left - 4.0,
        head - rise_head - 5.0,
        ROW_RIGHT / k + 4.0,
        last + ROW_BAND + 3.0,
    ];
    pen.ground(mark, ground, PANEL_GROUND);
    pen.s = scale;
    pen.c.flat();
}

/// **The lance list**, the reference's, on its plane at the frame's top
/// left: the player's own row first (its chassis and health, no key), then
/// each lancemate's key (the F key its point will take when the keys move
/// to the lance, the reference's; `CTRL+F` and the point today), its
/// chassis (its designation when those are wired, E7), its health as one
/// bar in its band's colour, and its pilot or DESTROYED; a rule down
/// between the keys and the rest. **`F1`, the order to all, stands on the
/// player's own row** and there is no Order All row (the owner,
/// 2026-09-30: the lance on `F1` to `F4`, `F5` free). **Each Mech by its
/// designation** (`CPLT-C1`), as the reference writes it, where
/// `mechs.lance` and `mechs.own` carry one; else the chassis. None while
/// the player flies without a lance. Returns the rows it drew.
fn lance(pen: &mut Pen<'_, '_>, hud: &HudState, mechs: &Mechs<'_>) -> Option<usize> {
    let mates: Vec<_> = hud.lance.iter().flatten().collect();
    if mates.is_empty() {
        return None;
    }
    let k = LANCE_WIDEN;
    pen.c
        .enter(side_panel(pen.c.size, LANCE_PLANE, false, false, k));
    let at = |u: f32, v: f32| [u / k, v];
    // The player's own health, as a lancemate's is reckoned.
    let own = hud
        .sections
        .iter()
        .map(|s| {
            if s.destroyed {
                0.0
            } else {
                (s.armour + s.internal) / 2.0
            }
        })
        .sum::<f32>()
        / hud.sections.len() as f32;
    let player = mechs.own.as_ref().map_or_else(
        || text_of(&hud.player_chassis).to_ascii_uppercase(),
        Card::short_label,
    );
    let scale = std::mem::replace(&mut pen.s, 1.0);
    lance_row(pen, 0, Some("F1"), &player, Some(own), None, false);
    let mut row = 0usize;
    for mate in &mates {
        row += 1;
        let chassis = mechs
            .lance
            .iter()
            .find(|(point, _)| *point == mate.point)
            .map_or_else(
                || text_of(&mate.chassis).to_ascii_uppercase(),
                |(_, label)| label.clone(),
            );
        let (pilot, colour) = if mate.destroyed {
            ("DESTROYED".to_owned(), RED)
        } else {
            (text_of(&mate.pilot), GREEN)
        };
        let health = if mate.destroyed { 0.0 } else { mate.health };
        let key = format!("F{}", mate.point);
        lance_row(
            pen,
            row,
            Some(&key),
            &chassis,
            Some(health),
            Some((&pilot, colour)),
            mate.destroyed,
        );
    }
    // The rule down between the keys and the rest, from the first row's top
    // to the last row's foot.
    let top = -SIDE_PITCH * 0.4;
    let foot = row as f32 * SIDE_PITCH + SIDE_PITCH * 0.2;
    pen.line(at(LANCE_RULE, top), at(LANCE_RULE, foot), 1.5, GREEN);
    pen.s = scale;
    pen.c.flat();
    Some(row + 1)
}

/// **The lance list and the objectives under it**, on one ground. The
/// objectives only while the player has them up (F12, the recovered pane's
/// toggle, which fills `objectives`), as the owner has it.
fn left_block(pen: &mut Pen<'_, '_>, hud: &HudState, mechs: &Mechs<'_>) {
    let mark = pen.c.instances.len();
    let lance_rows = lance(pen, hud, mechs);
    if hud.objectives.is_some() {
        objectives(pen, hud, lance_rows);
    }
    if pen.c.instances.len() > mark {
        pen.c.enter(side_panel(
            pen.c.size,
            LANCE_PLANE,
            false,
            false,
            LANCE_WIDEN,
        ));
        pen.ground_behind(mark, [5.0, 4.0], PANEL_GROUND);
        pen.c.flat();
    }
}

/// **One row of the lance list** on its plane: its key, its name fitted to
/// the designation's column, its health as one bar in its band's colour
/// over a dark one, and its pilot.
#[allow(clippy::too_many_arguments)]
fn lance_row(
    pen: &mut Pen<'_, '_>,
    row: usize,
    key: Option<&str>,
    name: &str,
    health: Option<f32>,
    pilot: Option<(&str, Colour)>,
    dim: bool,
) {
    let k = LANCE_WIDEN;
    let at = |u: f32, v: f32| [u / k, v];
    let v = row as f32 * SIDE_PITCH;
    if let Some(key) = key {
        let rise = pen.c.atlas.cap_height(LANCE_TEXT) / 2.0;
        pen.text(at(KEY_LEFT, v + rise), LANCE_TEXT, key, GREEN, Align::Left);
    }
    let room = (BAR_LEFT - DESIGNATION_LEFT - 6.0) / k;
    let (name, size) = fitted(pen, name, LANCE_TEXT, 14.0, room);
    let colour = if dim { DIM } else { GREEN };
    let lift = pen.c.atlas.cap_height(size) / 2.0;
    pen.text(
        at(DESIGNATION_LEFT, v + lift),
        size,
        &name,
        colour,
        Align::Left,
    );
    if let Some(health) = health {
        let bar = [BAR_LEFT / k, v - 8.0, BAR_RIGHT / k, v + 8.0];
        pen.c.fill_rect(bar, 1.0, [0, 0, 0, 120]);
        let share = health.clamp(0.0, 1.0);
        if share > 0.0 {
            let right = (BAR_LEFT + (BAR_RIGHT - BAR_LEFT) * share) / k;
            let fill = [bar[0] + 1.5, bar[1] + 1.5, right - 1.5, bar[3] - 1.5];
            pen.fill(fill, 1.0, armour_colour(share), false);
        }
        pen.c.stroke_rect(bar, 1.0, 1.0, DIM);
    }
    if let Some((pilot, colour)) = pilot {
        let rise = pen.c.atlas.cap_height(PILOT_TEXT) / 2.0;
        pen.text(
            at(PILOT_LEFT, v + rise),
            PILOT_TEXT,
            pilot,
            colour,
            Align::Left,
        );
    }
}

/// **The objectives**, the reference's, on the lance list's plane under it
/// (or where it would stand with no lance): a rule, PRIMARY and its lines,
/// SECONDARY and its, each line behind a bar in its state's colour, the
/// settled ones' word after it; on the PRIMARY line the time the mission
/// has left where it has a deadline, else how long it has run.
fn objectives(pen: &mut Pen<'_, '_>, hud: &HudState, lance_rows: Option<usize>) {
    use mercs_render::hud::ObjectiveStatus;
    let rows: Vec<_> = hud.objective_rows.iter().flatten().collect();
    if rows.is_empty() {
        return;
    }
    let k = LANCE_WIDEN;
    pen.c
        .enter(side_panel(pen.c.size, LANCE_PLANE, false, false, k));
    let scale = std::mem::replace(&mut pen.s, 1.0);
    let at = |u: f32, v: f32| [u / k, v];
    // Under the lance's last row, or where its first would stand with none.
    let last = lance_rows.map_or(-OBJECTIVES_HEAD, |n| (n - 1) as f32 * SIDE_PITCH);
    let rule = last + OBJECTIVES_RULE;
    if lance_rows.is_some() {
        pen.line(at(-8.0, rule), at(242.0, rule), 1.5, GREEN);
    }
    let mut v = last + OBJECTIVES_HEAD;
    let rise = pen.c.atlas.cap_height(OBJECTIVE_TEXT) / 2.0;
    let clock = |seconds: i32| format!("{:02}:{:02}", seconds.max(0) / 60, seconds.max(0) % 60);
    let primary: Vec<_> = rows.iter().filter(|o| o.primary).collect();
    let secondary: Vec<_> = rows.iter().filter(|o| !o.primary).collect();
    let mut first = true;
    for (heading, list) in [("PRIMARY", &primary), ("SECONDARY", &secondary)] {
        if list.is_empty() {
            continue;
        }
        if !first {
            v += OBJECTIVE_STEP;
        }
        pen.text(
            at(-8.0, v + rise),
            OBJECTIVE_TEXT,
            heading,
            GREEN,
            Align::Left,
        );
        if first {
            let (words, colour) = match hud.deadline_seconds {
                Some(deadline) => (
                    format!("TIME LEFT {}", clock(deadline - hud.mission_seconds)),
                    AMBER,
                ),
                None => (clock(hud.mission_seconds), LABEL),
            };
            pen.text(
                at(242.0, v + rise),
                OBJECTIVE_TEXT,
                &words,
                colour,
                Align::Right,
            );
            first = false;
        }
        v += OBJECTIVE_STEP;
        for objective in list.iter() {
            let (colour, word) = match objective.status {
                ObjectiveStatus::InProgress => (GREEN, None),
                ObjectiveStatus::NotStarted => (LABEL, None),
                ObjectiveStatus::Complete => (DIM, Some("DONE")),
                ObjectiveStatus::Failed => (RED, Some("FAILED")),
                ObjectiveStatus::OutOfTime => (AMBER, Some("OUT OF TIME")),
            };
            pen.line(
                at(-6.0, v - rise * 1.2),
                at(-6.0, v + rise * 1.2),
                2.0,
                colour,
            );
            let mut line = text_of(&objective.text);
            if let Some(word) = word {
                line = format!("{line}  {word}");
            } else if let Some(progress) = identify_progress(objective) {
                line = format!("{line}  {progress}");
            }
            let (line, size) = fitted(pen, &line, OBJECTIVE_TEXT, 14.0, 330.0 / k);
            let lift = pen.c.atlas.cap_height(size) / 2.0;
            pen.text(at(2.0, v + lift), size, &line, colour, Align::Left);
            v += OBJECTIVE_STEP;
        }
    }
    pen.s = scale;
    pen.c.flat();
}

// ------------------------------------------------------------ the Mech panels

/// **What the Mech panels show that `HudState` does not carry**, gathered
/// by the client: the player's own Mech and the target, where it is a Mech.
#[derive(Default)]
pub struct Mechs<'a> {
    /// The terrain about the player's Mech for the circular radar.
    pub ground: Option<Ground>,
    pub own: Option<Card<'a>>,
    pub target: Option<Card<'a>>,
    /// **The lancemates' labels for the lance list**, by their point
    /// (`Lancemate::point`): each one's [`Card::short_label`].
    pub lance: Vec<(u8, String)>,
    /// **The own Mech's weapons' figures**, by chassis slot, for the
    /// cockpit's HEAT AND WEAPONS page.
    pub own_weapons: Vec<WeaponFigures>,
}

/// **Whether the dash's side displays show the 3D models** (E5) rather
/// than the silhouettes: the player's choice (the owner, 2026-09-30), on
/// the Graphics tab (E8; `MERCS_DASH_MODEL=silhouettes` overrides it).
#[must_use]
pub fn dash_models() -> bool {
    crate::graphics_settings::dash_models()
}

/// **A weapon's figures** as the game's weapon record gives them: its
/// chassis slot, a volley's heat and damage, and its cycle (first round to
/// first round) in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponFigures {
    pub slot: u8,
    pub heat: f32,
    pub damage: f32,
    pub cycle_s: f32,
    /// The arm it is mounted in, `None` in the body or a leg.
    pub arm: Option<Arm>,
}

/// **An arm, by the side of the Mech its shots leave from**: the chassis's
/// own fire origin for the weapon's location, not the location's name, which
/// a chassis may tag the other way round (`mech_silhouette::named_by_side`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arm {
    Left,
    Right,
}

impl Card<'_> {
    /// **Its label in the lance list**: its designation where that is a
    /// model's (`CPLT-C1`), else its name with a Clan configuration's
    /// letter after it (`TIMBER WOLF PRIME`), else its name.
    #[must_use]
    pub fn short_label(&self) -> String {
        match &self.designation {
            Some(d) if d.contains('-') => d.clone(),
            Some(d) => format!("{} {d}", self.name),
            None => self.name.clone(),
        }
    }
}

/// **One Mech's card**: its silhouettes (none where its model gave none),
/// its chassis's name and its designation as the HUD writes them
/// (`CATAPULT`, `CPLT-C1`; `crate::designations`), its tonnage, the band of
/// range its loadout fights at, and its weapons in the chassis's order,
/// each with whether it is lost; an AI unit's faction and its pilot's rank
/// (E7, `crate::factions`), none for the player's own.
pub struct Card<'a> {
    pub silhouette: Option<&'a Silhouette>,
    /// **Its doll as the Mech stands now** (`Silhouette::posed`): the walk,
    /// the torso's twist, the arms' elevation; `None` at rest.
    pub posed: Option<Vec<mercs_render::device::DollVertex>>,
    pub name: String,
    pub designation: Option<String>,
    pub tons: Option<i32>,
    pub range: Option<RangeBand>,
    pub weapons: Vec<(String, bool)>,
    pub faction: Option<&'static str>,
    pub rank: Option<Rank>,
}

impl Card<'_> {
    /// **The panel's heading**: the name and the designation, a bar
    /// between (`CATAPULT  |  CPLT-C1`, the owner's), or the name alone.
    fn heading(&self) -> String {
        match &self.designation {
            Some(designation) => format!("{}  |  {designation}", self.name),
            None => self.name.clone(),
        }
    }
}

/// **The band of range a loadout fights at**, the own panel's CLOSE, MID
/// and LONG (the reference's, under its Mech's role and weight).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeBand {
    Close,
    Mid,
    Long,
}

/// **A weapon's band**, from the game's own range brackets (the shell's
/// weapon table, `mercs_campaign::catalog::SHELL_WEAPONS`, in BattleTech's
/// hexes): its medium bracket to 6 close (lasers' 6, short range missiles'
/// 6), to 12 mid (the PPC's and the AC/5's 12), past it long (long range
/// missiles' 14, the Gauss rifle's 15); a weapon with no bracket and a
/// reach (Arrow IV) long, and one with neither (the anti-missile system)
/// none.
#[must_use]
pub fn band_of(medium_bracket: i32, maximum_range: i32) -> Option<RangeBand> {
    match medium_bracket {
        ..=0 if maximum_range > 0 => Some(RangeBand::Long),
        ..=0 => None,
        1..=6 => Some(RangeBand::Close),
        7..=12 => Some(RangeBand::Mid),
        _ => Some(RangeBand::Long),
    }
}

/// **The band a loadout fights at** (the owner, 2026-09-29: the Catapult
/// is a long range, fire support Mech, its two LRM 15s its primary
/// armament; weigh the weapons' damage and their share of the loadout's
/// tons): each weapon, by its band, a volley's damage and its tons, weighs
/// half its share of the loadout's damage and half its share of its tons;
/// the band that weighs most. The Catapult's launchers are 60% of its
/// damage and 78% of its weapons' tons: LONG. `None` with no weapon.
#[must_use]
pub fn range_band(weapons: &[(RangeBand, f32, f32)]) -> Option<RangeBand> {
    let damage: f32 = weapons.iter().map(|w| w.1).sum();
    let tons: f32 = weapons.iter().map(|w| w.2).sum();
    let share = |part: f32, whole: f32| if whole > 0.0 { part / whole } else { 0.0 };
    let weight = |band: RangeBand| {
        let (d, t) = weapons
            .iter()
            .filter(|w| w.0 == band)
            .fold((0.0, 0.0), |(d, t), w| (d + w.1, t + w.2));
        share(d, damage) + share(t, tons)
    };
    [RangeBand::Long, RangeBand::Mid, RangeBand::Close]
        .into_iter()
        .filter(|band| weight(*band) > 0.0)
        .max_by(|a, b| weight(*a).total_cmp(&weight(*b)))
}

/// **The own Mech panel's plane**, the reference's at the frame's bottom
/// left, **fitted to it by its pixels** as the side panels' are
/// (`fit_mech_panels.py`, scratch: 0.6 pixels rms over its header, rule,
/// column, labels and silhouettes' extents): the header's cap middle at
/// its left at `(0, 0)`, the column's rows every [`OWN_PITCH`]. On it: the
/// rule under the header, its ends and height; the column's left and first
/// row; the labels' row; and the silhouettes' boxes, the front's left, the
/// rear's, their width, top and foot.
const OWN_PLANE: [f32; 9] = [
    1.076_511,
    -0.077_336_5,
    64.021_64,
    0.271_615_1,
    0.689_014_5,
    833.612_3,
    0.000_370_5,
    -0.000_353_5,
    1.0,
];
const OWN_PITCH: f32 = 21.0;
const OWN_RULE: [f32; 3] = [1.5, 353.8, 12.5];
const OWN_COLUMN: [f32; 2] = [227.3, 32.7];
const OWN_LABELS: f32 = 185.5;
const OWN_BOXES: [f32; 5] = [-1.1, 107.9, 99.3, 27.3, 168.8];
/// Its ground, on the plane: its left, top and right, and how far under
/// the lowest row it ends (the labels', which follow the silhouettes' feet,
/// or the column's).
const OWN_GROUND: [f32; 3] = [-10.0, -14.0, 362.0];
const OWN_GROUND_UNDER: f32 = 12.0;
/// **The target panel's plane**, the reference's at the frame's top right,
/// fitted likewise (0.4 pixels rms over its weapons, rule, name line,
/// labels and silhouettes' extents): the first weapon's cap middle at its
/// left at `(0, 0)`, a weapon every [`TARGET_PITCH`], at most
/// [`TARGET_ROWS`] before the rule. The rule's ends and height; the name
/// line's left and height; the labels' row; the silhouettes' boxes.
const TARGET_PLANE: [f32; 9] = [
    0.264_623_7,
    0.432_101_1,
    1_721.969_5,
    -0.140_798_5,
    1.012_644_7,
    63.055_46,
    -0.000_452_1,
    0.000_191_6,
    1.0,
];
const TARGET_PITCH: f32 = 22.0;
const TARGET_ROWS: usize = 8;
const TARGET_RULE: [f32; 3] = [-221.1, 124.3, 176.5];
const TARGET_NAME_AT: [f32; 2] = [-221.1, 189.6];
const TARGET_LABELS: f32 = 157.9;
const TARGET_BOXES: [f32; 5] = [-230.5, -120.6, 99.2, -11.4, 142.4];
const TARGET_GROUND: [f32; 4] = [-240.0, -22.0, 140.0, 201.0];
/// **Their words**: how much wider the reference's face is than Barlow
/// Condensed's (its words' width to their cap height against ours: the
/// header, name and weapons 1.4, the own column 1.1, the labels 1.16), and
/// their sizes on the planes (the reference's caps, over the planes' scale
/// there, over Barlow's cap of 0.7 its size).
const HEADER_WIDEN: f32 = 1.4;
const COLUMN_WIDEN: f32 = 1.1;
const LABEL_WIDEN: f32 = 1.16;
const OWN_HEADER_TEXT: f32 = 18.0;
const OWN_COLUMN_TEXT: f32 = 21.0;
const OWN_LABEL_TEXT: f32 = 15.0;
const TARGET_TEXT: f32 = 17.0;
const TARGET_NAME_TEXT: f32 = 19.0;
const TARGET_LABEL_TEXT: f32 = 14.0;
/// A label's side letter from its box's middle, a share of its width.
const LABEL_SIDE: f32 = 0.38;
/// A section's fill: its line's colour at this alpha.
const SECTION_FILL: u8 = 70;

/// **A Mech panel's plane on this frame**, widened by `widen`; flat while
/// [`FLAT_CARDS`] is set (B7).
fn mech_plane(size: (u32, u32), own: bool, widen: f32) -> Panel {
    let (fitted, right, bottom) = if own {
        (OWN_PLANE, false, true)
    } else {
        (TARGET_PLANE, true, false)
    };
    if FLAT_CARDS.with(std::cell::Cell::get) {
        flat_panel(size, fitted, right, bottom, widen)
    } else {
        side_plane(size, fitted, right, bottom, widen)
    }
}

/// **The weight class** BattleTech names a tonnage by.
fn weight_class(tons: i32) -> &'static str {
    match tons {
        ..=35 => "LIGHT",
        36..=55 => "MEDIUM",
        56..=75 => "HEAVY",
        _ => "ASSAULT",
    }
}

/// **The player's own Mech as its figure is coloured** (the owner,
/// 2026-12-23: "yes to both, auto shut-off and structural leg damage"): each
/// section by the worse of its armour and its structure, front and rear alike,
/// so what goes past the armour shows, MASC's cost to the legs and an
/// ammunition explosion among it. The colours and their steps are the
/// figure's as they were. For the figures and their section marks alone: the
/// numbers beside them stay the armour's and the structure's own, and a
/// target's figure stays its armour's.
#[must_use]
pub(crate) fn own_figure(sections: &[SectionState; SECTIONS]) -> [SectionState; SECTIONS] {
    sections.map(|section| {
        let structure = section.internal.clamp(0.0, 1.0);
        SectionState {
            armour: section.armour.min(structure),
            front_armour: section.front_armour.min(section.front_built * structure),
            rear_armour: section.rear_armour.min(section.rear_built * structure),
            ..section
        }
    })
}

/// **A section's share of its armour as a view shows it**: a torso's front
/// or rear armour from the front or behind, the rest's whole armour.
fn section_share(section: &SectionState, index: usize, view: usize) -> f32 {
    let (armour, built) = if view == FRONT {
        (section.front_armour, section.front_built)
    } else {
        (section.rear_armour, section.rear_built)
    };
    if (1..=3).contains(&index) && built > 0.0 {
        (armour / built).clamp(0.0, 1.0)
    } else {
        section.armour.clamp(0.0, 1.0)
    }
}

/// **How many of the frame's pixels a unit of `panel` spans** at `at`,
/// the mean of across and down.
fn pixels_per_unit(panel: &Panel, at: [f32; 2]) -> f32 {
    let o = apply(&panel.forward, at);
    let across = apply(&panel.forward, [at[0] + 1.0, at[1]]);
    let down = apply(&panel.forward, [at[0], at[1] + 1.0]);
    let span = |p: [f32; 2]| ((p[0] - o[0]).powi(2) + (p[1] - o[1]).powi(2)).sqrt();
    (span(across) * span(down)).sqrt()
}

/// **One silhouette** on `plane` (unwidened), `q` of the plane's units a
/// view unit, its top left at `corner`, from `built` (its masks at the
/// density it is drawn at): the rim, then each section's fill and line in
/// its armour's band, a lost section's line dim red and unfilled.
#[allow(clippy::too_many_arguments)]
fn silhouette(
    pen: &mut Pen<'_, '_>,
    plane: &Panel,
    shape: &Silhouette,
    built: &Views,
    view: usize,
    q: f32,
    corner: [f32; 2],
    sections: &[SectionState; SECTIONS],
) {
    let place = [q, 0.0, corner[0], 0.0, q, corner[1], 0.0, 0.0, 1.0];
    pen.c
        .enter(Panel::from_forward(times(plane.forward, place)));
    let v = &built.views[view];
    // A key a mask: the chassis's, its density, its view, its kind, its
    // section.
    let key = |kind: u64, section: usize| {
        shape
            .key
            .wrapping_mul(1_000_003)
            .wrapping_add(u64::from(built.density) * 256)
            .wrapping_add(view as u64 * 64 + kind * 16 + section as u64)
    };
    let put = |pen: &mut Pen<'_, '_>, mask: &Mask, key: u64, colour: Colour| {
        let at = [
            mask.at[0] as f32 * built.texel,
            mask.at[1] as f32 * built.texel,
        ];
        pen.c
            .image_scaled(at, key, mask.size, &mask.texels, built.texel, colour);
    };
    if let Some(rim) = &v.rim {
        put(pen, rim, key(0, 0), RIM);
    }
    for (index, section) in sections.iter().enumerate() {
        let colour = armour_colour(section_share(section, index, view));
        if section.destroyed {
            continue;
        }
        if let Some(fill) = &v.fill[index] {
            let [r, g, b, _] = colour;
            put(pen, fill, key(1, index), [r, g, b, SECTION_FILL]);
        }
    }
    for (index, section) in sections.iter().enumerate() {
        let colour = if section.destroyed {
            LOST_DIM
        } else {
            armour_colour(section_share(section, index, view))
        };
        if let Some(line) = &v.line[index] {
            put(pen, line, key(2, index), colour);
        }
    }
}

/// **The front and rear silhouettes and their labels** on a panel: the
/// silhouettes fitted into `boxes` (the front's left, the rear's, their
/// width, top and foot, on the plane), centred across; the own Mech's
/// **hanging from the boxes' top** (`hang`), under the rule as the
/// reference's stand (the owner, 2026-09-29: a wide Mech stood on the foot
/// left a gap under the rule), the target's standing on their foot, over
/// its labels and rule; `R FRONT L` and `L REAR R` under their feet, as far
/// as the reference's labels stand under its (`labels` its row under the
/// boxes' foot). Returns the labels' row.
#[allow(clippy::too_many_arguments)]
fn silhouettes(
    pen: &mut Pen<'_, '_>,
    own: bool,
    shape: Option<&Silhouette>,
    sections: &[SectionState; SECTIONS],
    boxes: [f32; 5],
    hang: bool,
    labels: f32,
    label_size: f32,
    colour: Colour,
) -> f32 {
    let [front, rear, width, top, foot] = boxes;
    let plane = mech_plane(pen.c.size, own, 1.0);
    let mut labels = labels;
    if let Some(shape) = shape {
        let q = (width / shape.size[0]).min((foot - top) / shape.size[1]);
        let inset = (width - shape.size[0] * q) / 2.0;
        // The masks at the frame's density between the two, a view unit
        // `q` of the plane's.
        let high = if hang { top } else { foot - shape.size[1] * q };
        let middle = [(front + rear + width) / 2.0, high + shape.size[1] * q / 2.0];
        let built = shape.at(pixels_per_unit(&plane, middle) * q);
        for (view, left) in [(FRONT, front), (REAR, rear)] {
            let corner = [left + inset, high];
            silhouette(pen, &plane, shape, &built, view, q, corner, sections);
        }
        labels -= foot - (high + shape.size[1] * q);
    }
    let k = LABEL_WIDEN;
    pen.c.enter(mech_plane(pen.c.size, own, k));
    let base = labels + pen.c.atlas.cap_height(label_size) / 2.0;
    for (left, words) in [(front, ["R", "FRONT", "L"]), (rear, ["L", "REAR", "R"])] {
        let middle = left + width / 2.0;
        for (words, u) in words.into_iter().zip([
            middle - LABEL_SIDE * width,
            middle,
            middle + LABEL_SIDE * width,
        ]) {
            pen.text([u / k, base], label_size, words, colour, Align::Centre);
        }
    }
    labels
}

/// **The own Mech panel**, the reference's, on its plane at the frame's
/// bottom left: the chassis over a rule; its silhouettes front and rear, a
/// section a shape in its armour's band; under them `R FRONT L` and
/// `L REAR R`; beside them its weight class and tonnage, and RANGE with
/// the band its loadout fights at lit.
fn own_mech(pen: &mut Pen<'_, '_>, hud: &HudState, card: &Card<'_>) {
    let figure = own_figure(&hud.sections);
    let size = pen.c.size;
    let scale = std::mem::replace(&mut pen.s, 1.0);
    pen.c.enter(mech_plane(size, true, 1.0));
    let mark = pen.c.instances.len();
    let [u0, u1, v] = OWN_RULE;
    pen.line([u0, v], [u1, v], 1.5, GREEN);
    let labels = silhouettes(
        pen,
        true,
        card.silhouette,
        &figure,
        OWN_BOXES,
        true,
        OWN_LABELS,
        OWN_LABEL_TEXT,
        GREEN,
    );
    let k = HEADER_WIDEN;
    pen.c.enter(mech_plane(size, true, k));
    let rise = pen.c.atlas.cap_height(OWN_HEADER_TEXT) / 2.0;
    let room = (OWN_RULE[1] - 4.0) / k;
    let (name, name_size) = fitted(pen, &card.heading(), OWN_HEADER_TEXT, 13.0, room);
    pen.text([0.0, rise], name_size, &name, GREEN, Align::Left);
    let k = COLUMN_WIDEN;
    pen.c.enter(mech_plane(size, true, k));
    let [u, first] = OWN_COLUMN;
    let rise = pen.c.atlas.cap_height(OWN_COLUMN_TEXT) / 2.0;
    let row = |pen: &mut Pen<'_, '_>, n: f32, words: &str, colour: Colour| {
        let v = first + n * OWN_PITCH + rise;
        pen.text([u / k, v], OWN_COLUMN_TEXT, words, colour, Align::Left);
    };
    if let Some(tons) = card.tons {
        row(pen, 0.0, &format!("{} {tons}t", weight_class(tons)), GREEN);
    }
    if let Some(band) = card.range {
        row(pen, 2.0, "RANGE:", GREEN);
        for (n, (words, this)) in [
            ("CLOSE", RangeBand::Close),
            ("MID", RangeBand::Mid),
            ("LONG", RangeBand::Long),
        ]
        .into_iter()
        .enumerate()
        {
            let colour = if this == band { YELLOW } else { GREEN };
            row(pen, 3.0 + n as f32, words, colour);
        }
    }
    // The ground, under all of it, to just under its lowest row.
    pen.c.enter(mech_plane(size, true, 1.0));
    let lowest = labels.max(first + 5.0 * OWN_PITCH) + OWN_GROUND_UNDER;
    let [left, top, right] = OWN_GROUND;
    pen.ground(mark, [left, top, right, lowest], PANEL_GROUND);
    pen.s = scale;
    pen.c.flat();
}

/// **The target's weapons as rows**: each on its own, or where there are
/// more than `rows`, alike ones counted on one (`M LASER ×2`), and past
/// that the last row how many more.
fn weapon_rows(weapons: &[(String, bool)], rows: usize) -> Vec<(String, bool)> {
    if weapons.len() <= rows {
        return weapons.to_vec();
    }
    let mut counted: Vec<(String, bool, usize)> = Vec::new();
    for (name, lost) in weapons {
        match counted.iter_mut().find(|(n, l, _)| n == name && l == lost) {
            Some(entry) => entry.2 += 1,
            None => counted.push((name.clone(), *lost, 1)),
        }
    }
    let mut out: Vec<(String, bool)> = counted
        .into_iter()
        .map(|(name, lost, n)| {
            if n > 1 {
                (format!("{name} ×{n}"), lost)
            } else {
                (name, lost)
            }
        })
        .collect();
    if out.len() > rows {
        let more = out.len() - (rows - 1);
        out.truncate(rows - 1);
        out.push((format!("+{more} MORE"), false));
    }
    out
}

/// **The target panel**, the reference's, on its plane at the frame's top
/// right, while the target is a Mech whose damage the player sees: its
/// weapons down the right, a lost one red; its silhouettes front and rear
/// in their armour's bands, `R FRONT L` and `L REAR R` under them; a rule,
/// and its name under it, in its relation's colour, with its pilot's rank
/// at the rule's right end once scanned (E7, the reference's VETERAN).
fn target_mech(pen: &mut Pen<'_, '_>, hud: &HudState, card: &Card<'_>) {
    let Some(target) = hud.target.as_ref().filter(|t| !t.destroyed) else {
        return;
    };
    let Some(sections) = target.sections.as_ref() else {
        return;
    };
    let size = pen.c.size;
    let colour = relation_colour(target.relation);
    let scale = std::mem::replace(&mut pen.s, 1.0);
    pen.c.enter(mech_plane(size, false, 1.0));
    pen.c.fill_rect(TARGET_GROUND, 0.0, PANEL_GROUND);
    let [u0, u1, v] = TARGET_RULE;
    pen.line([u0, v], [u1, v], 1.5, colour);
    silhouettes(
        pen,
        false,
        card.silhouette,
        sections,
        TARGET_BOXES,
        false,
        TARGET_LABELS,
        TARGET_LABEL_TEXT,
        colour,
    );
    let k = HEADER_WIDEN;
    pen.c.enter(mech_plane(size, false, k));
    let rise = pen.c.atlas.cap_height(TARGET_TEXT) / 2.0;
    for (n, (words, lost)) in weapon_rows(&card.weapons, TARGET_ROWS)
        .into_iter()
        .enumerate()
    {
        let ink = if lost { RED } else { GREEN };
        let v = n as f32 * TARGET_PITCH + rise;
        let width = pen.text([0.0, v], TARGET_TEXT, &words, ink, Align::Left);
        if lost {
            let v = n as f32 * TARGET_PITCH;
            pen.line([0.0, v], [width, v], 1.5, RED);
        }
    }
    let [left, v] = TARGET_NAME_AT;
    let rise = pen.c.atlas.cap_height(TARGET_NAME_TEXT) / 2.0;
    let mut room = (TARGET_RULE[1] - left) / k;
    // The pilot's rank at the rule's right end once scanned, the
    // reference's VETERAN; the name fitted to what it leaves.
    if let Some(rank) = card.rank.filter(|_| target.identified) {
        let width = pen.text(
            [TARGET_RULE[1] / k, v + rise],
            TARGET_NAME_TEXT,
            rank.word(),
            colour,
            Align::Right,
        );
        room -= width + TARGET_NAME_TEXT;
    }
    let (name, name_size) = fitted(pen, &card.heading(), TARGET_NAME_TEXT, 14.0, room);
    pen.text([left / k, v + rise], name_size, &name, colour, Align::Left);
    pen.s = scale;
    pen.c.flat();
}

// ------------------------------------------------------------ the warnings

/// **The warnings round the crosshair**, the first board's (E7), laid out
/// about the frame's middle at 1080 lines: an incoming missile's red arc on
/// a ring of 196 and its triangle at 176 pointing in, and MISSILE boxed 228
/// above the middle, blinking; the lock's five red dashes on a ring of 206,
/// and LOCKED ON boxed under MISSILE's place (40 higher when both show),
/// steady.
const MISSILE_RING: f32 = 196.0;
const MISSILE_POINT: f32 = 176.0;
const MISSILE_ARC: f32 = 14.0;
const LOCK_RING: f32 = 206.0;
const LOCK_DASH: f32 = 2.5;
const LOCK_STEP: f32 = 7.0;
const WARNING_TOP: f32 = -228.0;
const WARNING_STEP: f32 = 40.0;
/// **An incoming missile's triangle grows as it closes**, the reference's
/// (the owner's description: small when far, larger when near): from 6 at
/// the test's reach (`mercs_app::hud::INCOMING_REACH`) to 12 at the player.
const MISSILE_TRIANGLE: [f32; 2] = [6.0, 12.0];
/// **The off-screen target's chevron**, outside both warnings' rings.
const TARGET_RING: f32 = 232.0;
const TARGET_CHEVRON: f32 = 10.0;

/// **Where a point in the legs' frame lies from the torso**, in degrees
/// clockwise from where the torso points: the warnings turn with the pilot's
/// view, as the torso-up radar does ([`torso_frame`]).
fn torso_bearing(hud: &HudState, east: f32, north: f32) -> f32 {
    let (sin, cos) = hud.torso_twist_degrees.to_radians().sin_cos();
    let (east, north) = (east * cos + north * sin, north * cos - east * sin);
    east.atan2(north).to_degrees()
}

/// **A warning's box**, the board's: its ground, a red frame and the words
/// in red, centred `y` from the frame's middle, as the mode indicator draws
/// its own.
fn warning_box(pen: &mut Pen<'_, '_>, y: f32, half: f32, words: &str) {
    let s = pen.s;
    let (w, h) = (pen.c.size.0 as f32, pen.c.size.1 as f32);
    let (x, y) = (w / 2.0, h / 2.0 + y * s);
    let r = [x - half * s, y - 16.0 * s, x + half * s, y + 16.0 * s];
    pen.c.fill_rect(r, 0.0, PANEL_GROUND);
    pen.frame(r, 2.5 * s, RED);
    pen.text_centred([x, y], 20.0 * s, words, RED);
}

/// **The warnings** (E7, the first board's): each missile coming at the
/// player (`HudState::incoming`, the game's own test) an arc and a
/// triangle toward it, nearest drawn last, and MISSILE blinking; an AI
/// actor's missile lock on the player (`HudState::locked_on`, the
/// recovered `0x10005C42`) five dashes toward it and LOCKED ON, steady.
fn warnings(pen: &mut Pen<'_, '_>, hud: &HudState, blink: bool) {
    let s = pen.s;
    let middle = [pen.c.size.0 as f32 / 2.0, pen.c.size.1 as f32 / 2.0];
    let mut y = WARNING_TOP;
    let missiles: Vec<_> = hud.incoming.iter().flatten().collect();
    if !missiles.is_empty() {
        let reach = mercs_app::hud::INCOMING_REACH;
        for missile in missiles.iter().rev() {
            let a = torso_bearing(hud, missile.east, missile.north);
            pen.arc(
                middle,
                MISSILE_RING * s,
                5.0 * s,
                (a - MISSILE_ARC).to_radians(),
                (2.0 * MISSILE_ARC).to_radians(),
                RED,
            );
            let near = 1.0 - (missile.distance / reach).clamp(0.0, 1.0);
            let [far, close] = MISSILE_TRIANGLE;
            let size = (far + (close - far) * near) * s;
            pen.triangle(polar(middle, a, MISSILE_POINT * s), size, a + 180.0, RED);
        }
        if blink {
            warning_box(pen, y, 70.0, "MISSILE");
        }
        y -= WARNING_STEP;
    }
    if let Some([east, north]) = hud.locked_on {
        let a = torso_bearing(hud, east, north);
        for k in -2..=2 {
            let at = a + k as f32 * LOCK_STEP;
            pen.arc(
                middle,
                LOCK_RING * s,
                3.0 * s,
                (at - LOCK_DASH).to_radians(),
                (2.0 * LOCK_DASH).to_radians(),
                RED,
            );
        }
        warning_box(pen, y, 80.0, "LOCKED ON");
    }
}

/// **The target's marker while it is off the screen** (E7): a chevron in
/// its relation's colour on a ring outside the warnings', at its bearing
/// from the torso, pointing out toward it. No range: the centre writes it
/// beside the right bracket already, and here it lay across the warnings'
/// rings (`buz1scn1`'s fighter, locked, firing and targeted at once).
/// Off the screen is the recovered box's own reading
/// ([`TargetScreen::OffScreen`](mercs_render::hud::TargetScreen), or no
/// projection at all); the bearing is its radar contact's, so a target
/// behind reads at the foot rather than at a clamped edge.
fn target_marker(pen: &mut Pen<'_, '_>, hud: &HudState) {
    use mercs_render::hud::TargetScreen;
    let s = pen.s;
    let Some(target) = hud.target.as_ref().filter(|t| !t.destroyed) else {
        return;
    };
    if matches!(target.screen, Some(TargetScreen::OnScreen { .. })) {
        return;
    }
    let Some((east, north)) = hud
        .contacts
        .iter()
        .flatten()
        .find(|c| c.is_target)
        .map(|c| (c.east, c.north))
        .or_else(|| {
            hud.nav_points
                .iter()
                .flatten()
                .find(|m| m.is_target)
                .map(|m| (m.east, m.north))
        })
    else {
        return;
    };
    let middle = [pen.c.size.0 as f32 / 2.0, pen.c.size.1 as f32 / 2.0];
    let a = torso_bearing(hud, east, north);
    // A nav point's in its own yellow, not as the enemy its missing side
    // would make it.
    let colour = if target.kind == TargetKind::NavPoint {
        YELLOW
    } else {
        relation_colour(target.relation)
    };
    pen.triangle(
        polar(middle, a, TARGET_RING * s),
        TARGET_CHEVRON * s,
        a,
        colour,
    );
}

// ------------------------------------------------------------ the compass

/// **The compass, the reference's** (the owner, 2026-09-29: "closer to
/// this"), measured by threshold off it at 1080 lines (`compass_ref.py`,
/// scratch): 9.2 pixels a degree, reading 48 degrees either side of the
/// torso's bearing; a thin major tick every 10 degrees from 40 to 52 lines
/// down, a short thick one at each 5 from 41 to 49; the numbers' baseline at
/// 31; the ticks and the numbers leaning out toward a point 1,150 lines
/// under the ticks' foot, as the reference's lie on the canopy's frame
/// above the eye; the contacts hollow triangles 21 tall on the ticks'
/// band; the bearing in a box 60 by 30 from 71, a chevron over it from 53.
/// No ground: the reference's strip is drawn straight over the frame, the
/// rim keeping it legible over the sky.
const PER_DEGREE: f32 = 9.2;
const COMPASS_SPAN: f32 = 48.0;
const MAJOR_TOP: f32 = 40.0;
const MINOR_TOP: f32 = 41.0;
const MINOR_FOOT: f32 = 49.0;
const TICK_FOOT: f32 = 52.0;
const LABEL_BASE: f32 = 31.0;
const TICK_VANISH: f32 = 1150.0;
const COMPASS_MARK: f32 = 42.0;
const HEADING_BOX: [f32; 4] = [-30.0, 71.0, 30.0, 101.0];
const CHEVRON: f32 = 53.0;
/// **The compass's words are wider than the HUD's face**: the reference's
/// numbers stand as tall as Barlow Condensed's at 15 and half as wide again
/// and more (30 against 16 for its 280), so they are drawn widened about
/// their middles, the bearing in its box likewise.
const COMPASS_WIDEN: f32 = 1.7;
const BOX_WIDEN: f32 = 1.4;
/// Its ground: how far past the last tick either side (the numbers lean
/// out and are widened), and its top and foot, over the numbers and under
/// the legs' caret.
const COMPASS_GROUND: [f32; 3] = [30.0, 12.0, 68.0];

/// **Words widened and slanted** about their middle at `centre`, their
/// baseline `base`: `widen` across, and each point leaning `slant` across
/// for each pixel it stands above the baseline, on a plane in the frame's
/// own, as the reference's compass numbers lean with their ticks.
#[allow(clippy::too_many_arguments)]
fn shaped_text(
    pen: &mut Pen<'_, '_>,
    centre: f32,
    base: f32,
    size: f32,
    words: &str,
    colour: Colour,
    widen: f32,
    slant: f32,
) {
    let forward = [
        widen,
        -slant,
        centre * (1.0 - widen) + slant * base,
        0.0,
        1.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ];
    pen.c.enter(Panel::from_forward(forward));
    pen.text([centre, base], size, words, colour, Align::Centre);
    pen.c.flat();
}

/// An angle into `-180..180`.
fn wrap(degrees: f32) -> f32 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

/// **A contact's compass bearing**, degrees clockwise from north, from where
/// it stands in the radar's frame: the legs' own frame, or north-up on the
/// full-screen map (`HudState::radar_mode` 4).
fn bearing_of(hud: &HudState, east: f32, north: f32) -> f32 {
    let off = east.atan2(north).to_degrees();
    if hud.radar_mode == 4 {
        off
    } else {
        // The legs' bearing is their heading's negative: a heading rises to
        // the pilot's left, a bearing to the right.
        -hud.heading_degrees + off
    }
}

/// A nav point's letter, the last word of its name's first (*Nav Alpha*,
/// `A`), for the compass and the radar.
fn nav_letter(mark: &mercs_render::hud::NavMark) -> String {
    let name = text_of(&mark.name);
    name.split_whitespace()
        .last()
        .and_then(|word| word.chars().next())
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_default()
}

/// A hollow diamond about `at`, `size` from its middle to each point.
fn diamond(pen: &mut Pen<'_, '_>, at: [f32; 2], size: f32, width: f32, colour: Colour) {
    let points = [
        [at[0], at[1] - size],
        [at[0] + size, at[1]],
        [at[0], at[1] + size],
        [at[0] - size, at[1]],
    ];
    for k in 0..4 {
        pen.line(points[k], points[(k + 1) % 4], width, colour);
    }
}

/// How far outside a nav point's diamond the selected one's second
/// diamond stands, at the HUD's scale.
const NAV_HELD_GAP: f32 = 4.0;

/// **A nav point's mark** (the tester's ask, the owner's word of 19
/// December): a diamond in the HUD's yellow, hollow, its letter beside it,
/// dimmed once reached; the selected one doubled, a second diamond about
/// the first, never a target's box, so a nav point and a hostile beside it
/// cannot be taken for each other. The compass, the radar, the map and the
/// target's place on the frame all draw it.
fn nav_mark(pen: &mut Pen<'_, '_>, mark: &mercs_render::hud::NavMark, at: [f32; 2], size: f32) {
    let s = pen.s;
    let colour = if mark.reached { NAV_REACHED } else { YELLOW };
    diamond(pen, at, size, 2.0 * s, colour);
    let outer = if mark.is_target {
        let outer = size + NAV_HELD_GAP * s;
        diamond(pen, at, outer, 2.0 * s, colour);
        outer
    } else {
        size
    };
    let letter = nav_letter(mark);
    if !letter.is_empty() {
        let rise = pen.c.atlas.cap_height(16.0 * s) / 2.0;
        pen.text(
            [at[0] + outer + 4.0 * s, at[1] + rise],
            16.0 * s,
            &letter,
            colour,
            Align::Left,
        );
    }
}

/// **A held nav point where it stands on the frame**: its doubled yellow
/// diamond and letter ([`nav_mark`]) in place of a target's box, its name
/// over it in the same yellow and its range under it.
fn nav_box(pen: &mut Pen<'_, '_>, target: &mercs_render::hud::TargetState, at: [f32; 2]) {
    let s = pen.s;
    let mark = mercs_render::hud::NavMark {
        east: 0.0,
        north: 0.0,
        name: target.name,
        reached: target.identified,
        is_target: true,
    };
    let size = 14.0 * s;
    nav_mark(pen, &mark, at, size);
    let colour = if mark.reached { NAV_REACHED } else { YELLOW };
    let reach = size + NAV_HELD_GAP * s;
    let name = target_name(target);
    pen.text_centred([at[0], at[1] - reach - 16.0 * s], 18.0 * s, &name, colour);
    let metres = target.distance_units / mercs_sim::audio::UNITS_PER_METRE;
    pen.text_centred(
        [at[0], at[1] + reach + 30.0 * s],
        18.0 * s,
        &format!("{} M", metres.round() as i32),
        GREEN,
    );
}

// ------------------------------------------------------------ the map's nav points

/// A nav point's diamond on the full-screen map, from its middle to each
/// point, at the HUD's scale: a little over the compass's, the map being
/// busier.
const MAP_NAV_SIZE: f32 = 10.0;
/// How far in from the frame's edges the map keeps a nav point that lies
/// past them, at the HUD's scale: the held one's second diamond and the
/// letter beside it stay whole on the frame.
const MAP_NAV_PIN: f32 = 36.0;

/// **Where the full-screen map stands each of the HUD's nav points** (the
/// owner, 20 December: Enhanced's `F3` map shows them as the HUD's yellow
/// diamonds): [`HudState::nav_points`], the list the compass, the radar and
/// the frame's held mark already draw from, in its order, each with its
/// place on a frame of `size` and whether it was pinned. The map is the
/// recovered radar's drawing (`HudState::radar_mode` 4, north up), and a
/// nav point stands where it places a contact (`hud_original::radar`): its
/// pane the whole frame, its range across the pane's width, the player at
/// the pane's middle. One past the frame is pinned [`MAP_NAV_PIN`] in from
/// its edge along its bearing, as the HUD's radar pins one at its rim.
pub(crate) fn map_nav_places(
    hud: &HudState,
    size: (u32, u32),
) -> Vec<(mercs_render::hud::NavMark, [f32; 2], bool)> {
    use mercs_render::hud_original::{Space, radar_rect};
    let Some(rect) = radar_rect(Space::new(size.0 as i32, size.1 as i32), 4) else {
        return Vec::new();
    };
    let s = size.1 as f32 / 1080.0;
    let centre = [
        (rect.x + rect.width / 2) as f32,
        (rect.y + rect.height / 2) as f32,
    ];
    let per_unit = rect.width as f32 / hud.radar_range.max(1.0);
    let pin = MAP_NAV_PIN * s;
    let pins = [
        rect.x as f32 + pin,
        rect.y as f32 + pin,
        (rect.x + rect.width) as f32 - pin,
        (rect.y + rect.height) as f32 - pin,
    ];
    hud.nav_points
        .iter()
        .flatten()
        .map(|mark| {
            let d = [mark.east * per_unit, -mark.north * per_unit];
            let (at, pinned) = pinned(centre, d, pins);
            (*mark, at, pinned)
        })
        .collect()
}

/// **The HUD's nav points over Enhanced's full-screen map**: each of
/// [`map_nav_places`] as the HUD marks a nav point ([`nav_mark`]: the yellow
/// diamond with its letter, doubled when held, dimmed once reached), the
/// held one drawn last so no other covers it. Presentation only; the
/// recovered map under it is unchanged.
pub(crate) fn map_nav_points(canvas: &mut Canvas<'_>, hud: &HudState) {
    let size = canvas.size;
    let s = size.1 as f32 / 1080.0;
    let mut places = map_nav_places(hud, size);
    places.sort_by_key(|(mark, ..)| mark.is_target);
    let mut pen = Pen { c: canvas, s };
    for (mark, at, _) in &places {
        nav_mark(&mut pen, mark, *at, MAP_NAV_SIZE * s);
    }
}

/// **Where the commander's *Attack* target is marked** (ADR 0222 §8,
/// C12h): on the screen, about it; off it (beside, behind), a pointer on
/// the screen's edge turned toward it (the owner's ask, 2026-11-29).
#[derive(Debug, Clone, PartialEq)]
pub enum OrderMark {
    On {
        at: [f32; 2],
        words: String,
    },
    /// `turn`: degrees clockwise from up.
    Off {
        at: [f32; 2],
        turn: f32,
    },
}

/// **The commander's *Attack* target** (ADR 0222 §8, C12h), marked on a
/// person's HUD in a co-op mission (the order is shown, not enforced): an
/// amber diamond about it with the order's words beside, or a yellow
/// triangle on the screen's edge pointing the way to it.
pub fn order_mark(canvas: &mut Canvas<'_>, mark: &OrderMark) {
    let s = canvas.size.1 as f32 / 1080.0;
    let mut pen = Pen { c: canvas, s };
    let (at, words) = match mark {
        OrderMark::Off { at, turn } => {
            // A narrow arrowhead, so its way reads at a glance (the HUD's
            // own triangle is near equilateral).
            let (sin, cos) = turn.to_radians().sin_cos();
            let corners = |k: f32| {
                [[0.0, -1.25 * k], [0.55 * k, 0.6 * k], [-0.55 * k, 0.6 * k]]
                    .map(|[x, y]| [at[0] + x * cos - y * sin, at[1] + x * sin + y * cos])
            };
            let [a, b, c] = corners(22.0 * s + 2.0 * s);
            pen.c.triangle(a, b, c, RIM);
            let [a, b, c] = corners(22.0 * s);
            pen.c.triangle(a, b, c, YELLOW);
            return;
        }
        OrderMark::On { at, words } => (*at, words.as_str()),
    };
    let size = 18.0 * s;
    let corners = [
        [at[0], at[1] - size],
        [at[0] + size, at[1]],
        [at[0], at[1] + size],
        [at[0] - size, at[1]],
    ];
    for k in 0..4 {
        pen.line(corners[k], corners[(k + 1) % 4], 2.5 * s, AMBER);
    }
    let rise = pen.c.atlas.cap_height(16.0 * s) / 2.0;
    pen.text(
        [at[0] + size + 6.0 * s, at[1] + rise],
        16.0 * s,
        words,
        AMBER,
        Align::Left,
    );
}

/// **A hollow triangle** about `at`, `size` from its middle to its point,
/// point up, as the reference marks a contact on its compass.
fn hollow_triangle(pen: &mut Pen<'_, '_>, at: [f32; 2], size: f32, colour: Colour) {
    let corners = [[0.0, -1.0], [0.72, 0.62], [-0.72, 0.62]]
        .map(|[x, y]| [at[0] + x * size, at[1] + y * size]);
    for k in 0..3 {
        pen.line(corners[k], corners[(k + 1) % 3], 2.5 * pen.s, colour);
    }
}

/// How far the compass's ground runs either side of the frame's middle, in
/// pixels: what the touch controls along the top keep clear of.
pub(crate) fn compass_half(size: (u32, u32)) -> f32 {
    (COMPASS_SPAN * PER_DEGREE + COMPASS_GROUND[0]) * size.1 as f32 / 1080.0
}

/// **The compass**, the reference's, at the frame's top centre: the
/// bearings either side of the torso's, a thin tick every 10 degrees
/// numbered over it, the cardinals lettered, a short thick one between, all
/// leaning out as they lie on the canopy's frame; the contacts at their
/// bearings on the ticks, hollow triangles upright in their relation's
/// colour, the target's filled; the player's nav points, diamonds; the
/// torso's bearing boxed under the strip, a chevron over the box; and a
/// small caret under the strip where the legs point while the torso is
/// twisted (on the strip the legs lie the twist's own way from the torso,
/// as the recovered compass has them).
fn compass(pen: &mut Pen<'_, '_>, hud: &HudState) {
    let s = pen.s;
    let cx = pen.c.size.0 as f32 / 2.0;
    let mark = pen.c.instances.len();
    let torso = (-(hud.heading_degrees + hud.torso_twist_degrees)).rem_euclid(360.0);
    // Where a bearing's tick stands at its foot, and where a point `rise`
    // above the foot leans out to, toward the point under the strip.
    let foot_x = |degrees: f32| cx + wrap(degrees - torso) * PER_DEGREE * s;
    let lean = |x: f32, rise: f32| x + (x - cx) * rise / TICK_VANISH;
    let foot = TICK_FOOT * s;
    let first = ((torso - COMPASS_SPAN) / 5.0).ceil() as i32 * 5;
    let mut bearing = first;
    while bearing as f32 <= torso + COMPASS_SPAN {
        let b = bearing.rem_euclid(360);
        let x = cx + (bearing as f32 - torso) * PER_DEGREE * s;
        if b % 10 == 0 {
            let top = MAJOR_TOP * s;
            pen.line([x, foot], [lean(x, foot - top), top], 1.5 * s, GREEN);
            let words = match b {
                0 => "N".to_owned(),
                90 => "E".to_owned(),
                180 => "S".to_owned(),
                270 => "W".to_owned(),
                _ => format!("{b}"),
            };
            let base = LABEL_BASE * s;
            let middle = lean(x, foot - base);
            let slant = (middle - cx) / TICK_VANISH;
            shaped_text(
                pen,
                middle,
                base,
                15.0 * s,
                &words,
                GREEN,
                COMPASS_WIDEN,
                slant,
            );
        } else {
            let (top, bottom) = (MINOR_TOP * s, MINOR_FOOT * s);
            pen.line(
                [lean(x, foot - bottom), bottom],
                [lean(x, foot - top), top],
                3.0 * s,
                GREEN,
            );
        }
        bearing += 5;
    }
    // The contacts and the nav points at their bearings, on the ticks.
    let at_y = COMPASS_MARK * s;
    let within = |b: f32| wrap(b - torso).abs() <= COMPASS_SPAN - 1.0;
    let mut contacts: Vec<&Contact> = hud.contacts.iter().flatten().collect();
    contacts.sort_by_key(|c| (c.is_target, c.kind == TargetKind::Actor));
    for contact in contacts {
        let b = bearing_of(hud, contact.east, contact.north);
        if !within(b) {
            continue;
        }
        let at = [lean(foot_x(b), foot - at_y), at_y];
        let colour = relation_colour(contact.relation);
        if let Some(mark) = identify_of(hud, contact.id) {
            let ink = if mark.identified { DIM } else { AMBER };
            pen.ring(at, 11.0 * s, 1.5 * s, ink);
        }
        if contact.is_target {
            pen.triangle([at[0], at[1] + 1.0 * s], 11.0 * s, 0.0, colour);
        } else if contact.kind == TargetKind::Static {
            let e = 7.0 * s;
            pen.frame(
                [at[0] - e, at[1] - e, at[0] + e, at[1] + e],
                2.5 * s,
                colour,
            );
        } else {
            hollow_triangle(pen, [at[0], at[1] + 1.0 * s], 11.0 * s, colour);
        }
    }
    for mark in hud.nav_points.iter().flatten() {
        let b = bearing_of(hud, mark.east, mark.north);
        if within(b) {
            nav_mark(pen, mark, [lean(foot_x(b), foot - at_y), at_y], 8.0 * s);
        }
    }
    // Where the legs point, under the strip, while the torso is twisted.
    let legs = hud.torso_twist_degrees;
    if legs.abs() > 1.0 {
        let legs = legs.clamp(-(COMPASS_SPAN - 1.0), COMPASS_SPAN - 1.0);
        pen.triangle(
            [cx + legs * PER_DEGREE * s, foot + 8.0 * s],
            5.0 * s,
            0.0,
            LABEL,
        );
    }
    // The torso's bearing, boxed, a chevron over it.
    let [x0, y0, x1, y1] = HEADING_BOX.map(|v| v * s);
    let apex = [cx, CHEVRON * s];
    pen.line(apex, [cx - 10.0 * s, (CHEVRON + 10.0) * s], 1.5 * s, GREEN);
    pen.line(apex, [cx + 10.0 * s, (CHEVRON + 10.0) * s], 1.5 * s, GREEN);
    pen.frame([cx + x0, y0, cx + x1, y1], 2.5 * s, GREEN);
    // The bearing whole, as the reference truncates it.
    let heading = format!("{:03}", torso.floor() as i32 % 360);
    let rise = pen.c.atlas.cap_height(20.0 * s) / 2.0;
    shaped_text(
        pen,
        cx,
        (y0 + y1) / 2.0 + rise,
        20.0 * s,
        &heading,
        GREEN,
        BOX_WIDEN,
        0.0,
    );
    // The ground: the strip's band, its numbers and the legs' caret, and
    // the box's own under it.
    let half = compass_half(pen.c.size);
    let (top, foot) = (COMPASS_GROUND[1] * s, COMPASS_GROUND[2] * s);
    let e = 3.0 * s;
    pen.ground(
        mark,
        [cx + x0 - e, y0 - e, cx + x1 + e, y1 + e],
        PANEL_GROUND,
    );
    pen.ground(mark, [cx - half, top, cx + half, foot], PANEL_GROUND);
}

// ------------------------------------------------------------ the radar

/// **The radar on the console** (the owner, 2026-09-29): tilted back on the
/// bars' plane, so it lies flat on the console as they do, **the large
/// radar only**, sized between the bars and **fitted to the reference by
/// its pixels** (`row_fit.py`, `rules.py`, scratch, the reference laid
/// under a render): its rim's top and bottom rows on the bars' top and
/// bottom rows, as the owner asked and the reference has them (833 and
/// 1057 against its bars' 833 and 1060), and across, half `RADAR_ACROSS`
/// on the plane, which lands the rim as wide on the frame as the
/// reference's, row by row.
/// Up the plane, its disc is stretched by what puts those two rows there,
/// less than the bars', so it reads as the reference's does, a circle seen
/// on a console, wider than it is tall. At 1080 lines.
const RADAR_ACROSS: f32 = 190.0;
const RIM_WIDTH: f32 = 2.5;
/// The board's small radar's radius, which its marks and words are sized
/// against.
const BOARD_RADAR: f32 = 118.0;
/// **The view cone's half-angle**, the recovered radar's (`0x10050677`, the
/// view block's field, `hud_original::radar`), not the board's 35.
const CONE_HALF_ANGLE: f32 = 45.0;

/// **The radar's place**: the plane it lies on, its middle and its radius
/// there, and the size its marks are drawn at against the board's.
struct Radar {
    plane: Panel,
    centre: [f32; 2],
    r: f32,
    k: f32,
}

impl Radar {
    /// The radar for its mode: the large one for both the small's and the
    /// large's (the owner: "the large radar only"); off and the full-screen
    /// map, none.
    fn of(size: (u32, u32), mode: u8, s: f32, pose: Pose) -> Option<Radar> {
        if !matches!(mode, 1 | 2) {
            return None;
        }
        let x = size.0 as f32 / 2.0;
        let (plane, foot) = console_plane(size, x, s, pose);
        let (bars, height) = bar_stretch(&plane, x, foot, s, pose);
        // The rim's two rows on the frame, taken back onto the plane: the
        // bars' top and foot.
        let top = apply(&plane.stretched(foot, bars).forward, [x, foot - height])[1];
        let bottom = foot;
        let up = |y: f32| apply(&plane.inverse, [x, y])[1];
        let (far, near) = (up(top), up(bottom));
        // Across, the rim's outside edge; up the plane, the stretch that
        // spans those rows with its diameter, and its middle between them.
        let outer = RADAR_ACROSS * s;
        let k = (near - far) / (2.0 * outer);
        let middle = foot + ((near + far) / 2.0 - foot) / k;
        let r = outer - RIM_WIDTH * s / 2.0;
        Some(Radar {
            plane: plane.stretched(foot, k),
            centre: [x, middle],
            r,
            k: r / (BOARD_RADAR * s),
        })
    }

    /// A point of the radar's plane on the frame.
    fn on_frame(&self, p: [f32; 2]) -> [f32; 2] {
        apply(&self.plane.forward, p)
    }

    /// The frame's pixels to a unit across the plane at `p`: a mark drawn
    /// flat there is sized by it, so the far side's are smaller.
    fn scale_at(&self, p: [f32; 2]) -> f32 {
        let (a, b) = (self.on_frame(p), self.on_frame([p[0] + 1.0, p[1]]));
        (b[0] - a[0]).hypot(b[1] - a[1])
    }

    /// Which way on the frame a heading `angle` degrees clockwise from the
    /// plane's up at `p` points, clockwise from the frame's up.
    fn turned(&self, p: [f32; 2], angle: f32) -> f32 {
        let a = self.on_frame(p);
        let b = self.on_frame(polar(p, angle, 1.0));
        (b[0] - a[0]).atan2(a[1] - b[1]).to_degrees()
    }
}

/// **The radar's state turned into the torso's frame** (the owner,
/// 2026-09-30): the Enhanced radars stand up on the torso's facing, not the
/// legs', so the view cone points straight up and the legs are the ones
/// that turn. Every contact and nav point, their facings and north turned
/// by the twist, and the twist spent; the legs' bearing is the twist itself
/// ([`legs_mark`]). Classic's radar keeps the legs up.
pub(crate) fn torso_frame(hud: &HudState) -> HudState {
    let t = hud.torso_twist_degrees;
    let (sin, cos) = t.to_radians().sin_cos();
    let turn = |east: f32, north: f32| (east * cos + north * sin, north * cos - east * sin);
    let mut turned = *hud;
    for contact in turned.contacts.iter_mut().flatten() {
        (contact.east, contact.north) = turn(contact.east, contact.north);
        contact.facing_degrees = contact.facing_degrees.map(|f| f + t);
    }
    for mark in turned.nav_points.iter_mut().flatten() {
        (mark.east, mark.north) = turn(mark.east, mark.north);
    }
    turned.heading_degrees = hud.heading_degrees + t;
    turned.torso_twist_degrees = 0.0;
    turned
}

/// **The legs' bearing on a torso-up radar**: a soft dashed line out from
/// the player's mark along it, `from` to `to` of the way from `centre`, and
/// an arrowhead at its end, on the present plane.
fn legs_mark(
    pen: &mut Pen<'_, '_>,
    centre: [f32; 2],
    legs: f32,
    from: f32,
    to: f32,
    colour: Colour,
) {
    let s = pen.s;
    let (dash, gap) = (7.0 * s, 5.0 * s);
    let mut at = from;
    while at < to - 2.0 * s {
        let end = (at + dash).min(to);
        pen.c.line(
            polar(centre, legs, at),
            polar(centre, legs, end),
            1.5 * s,
            colour,
        );
        at = end + gap;
    }
    let tip = polar(centre, legs, to);
    for side in [-1.0f32, 1.0] {
        let back = polar(tip, legs + 180.0 + side * 30.0, 9.0 * s);
        pen.c.line(tip, back, 1.5 * s, colour);
    }
}

/// The legs' dashed line's ink: soft.
const LEGS_INK: Colour = [61, 226, 92, 120];

/// A contact's colour by who it is.
fn relation_colour(relation: Relation) -> Colour {
    match relation {
        Relation::Friendly => FRIEND,
        Relation::Enemy => RED,
        Relation::Neutral => NEUTRAL,
    }
}

/// A point `angle` degrees clockwise from up at `reach` from `centre`.
fn polar(centre: [f32; 2], angle: f32, reach: f32) -> [f32; 2] {
    let (sin, cos) = angle.to_radians().sin_cos();
    [centre[0] + sin * reach, centre[1] - cos * reach]
}

/// Transform each world line to the contacts' torso frame before projecting
/// the console plane. Clip the segment against the inner rim in that plane.
fn disc_contours(
    pen: &mut Pen<'_, '_>,
    ground: &Ground,
    centre: [f32; 2],
    r: f32,
    scale: f32,
    reach: f32,
    twist: f32,
) {
    let [fx, fz] = ground.forward;
    let (sin, cos) = twist.to_radians().sin_cos();
    let project = |[x, z]: [f32; 2]| {
        let (dx, dz) = (x - ground.at[0], z - ground.at[1]);
        let east = -dx * fz + dz * fx;
        let north = dx * fx + dz * fz;
        [
            (east * cos + north * sin) * scale,
            (east * sin - north * cos) * scale,
        ]
    };
    let width = 1.2 * pen.s;
    let radius = r - (RIM_WIDTH * pen.s + width) * 0.5;
    ground.disc_lines(reach, |level, segment| {
        let [a, b] = segment.map(project);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        if len2 <= f32::EPSILON {
            return;
        }
        // Intersection of the infinite line and circle, restricted to [0, 1].
        let mid = -(a[0] * dx + a[1] * dy) / len2;
        let cross = a[0] * dy - a[1] * dx;
        let d = radius * radius * len2 - cross * cross;
        if d <= 0.0 {
            return;
        }
        let half = d.sqrt() / len2;
        let (lo, hi) = ((mid - half).max(0.0), (mid + half).min(1.0));
        if lo < hi {
            let at = |t: f32| [centre[0] + a[0] + t * dx, centre[1] + a[1] + t * dy];
            let ink = if level % CONTOUR_MAJOR == 0 {
                CONTOUR_STRONG
            } else {
                CONTOUR
            };
            pen.c.line(at(lo), at(hi), width, ink);
        }
    });
}

/// **The radar**, the board's, torso-up as the dash radar
/// is, lying on the console: on its plane, a dark disc, a ring at half the
/// range, a tick every 30 degrees turning round the rim with the heading,
/// the sweep and its glow, the torso's view cone, the rim. Flat at their
/// places on it, as the bars' words are: `N`, **each contact** where it
/// stands, a triangle turned to its facing for a Mech or vehicle and a
/// square for a structure, coloured by who it is, smaller toward the far
/// side; past the range, a smaller one on the rim at its bearing, for every
/// contact (the recovered radar keeps only the target there); the target
/// in four corner marks; the player's triangle at the middle; the range
/// over the rim.
fn radar_disc(
    pen: &mut Pen<'_, '_>,
    hud: &HudState,
    radar: &Radar,
    sweep: f32,
    ground: Option<&Ground>,
) {
    let legs = hud.torso_twist_degrees;
    let turned = torso_frame(hud);
    let hud = &turned;
    let s = pen.s;
    let (centre, r, k) = (radar.centre, radar.r, radar.k);
    pen.c.enter(radar.plane);
    pen.c.disc(centre, r, DISC);
    // The range across its pane is the radar's whole width, so its reach is
    // half: a contact at the reach stands just inside the rim.
    let reach = (hud.radar_range / 2.0).max(1.0);
    let inside = r - 9.0 * s * k;
    if let Some(ground) = ground {
        disc_contours(pen, ground, centre, r, inside / reach, reach, legs);
    }
    pen.ring(centre, r * 0.5, 1.5 * s, DIM);
    // The bearings turn with the legs: north stands the heading clockwise of
    // up, since a heading rises to the pilot's left.
    let north = hud.heading_degrees;
    for a in (0..360).step_by(30) {
        let angle = north + a as f32;
        pen.line(
            polar(centre, angle, r - 8.0 * s),
            polar(centre, angle, r),
            1.5 * s,
            DIM,
        );
    }
    // The sweep, the only glow on the HUD: a wide faint line under a fine
    // one, no rim.
    let edge = polar(centre, sweep, r);
    pen.c.line(centre, edge, 7.0 * s * k, GLOW);
    pen.c.line(centre, edge, 1.5 * s, DIM);
    // The view cone, as the recovered radar turns it: the twist rises to the
    // left, so the cone swings anticlockwise with it.
    for side in [-1.0f32, 1.0] {
        let angle = -hud.torso_twist_degrees + side * CONE_HALF_ANGLE;
        pen.line(
            polar(centre, angle, 10.0 * s * k),
            polar(centre, angle, r * 0.94),
            1.5 * s,
            LABEL,
        );
    }
    pen.ring(centre, r, RIM_WIDTH * s, GREEN);
    pen.c.flat();
    let at = polar(centre, north, r - 18.0 * s * k);
    let size = 16.0 * s * k.sqrt() * radar.scale_at(at).sqrt();
    pen.text_centred(radar.on_frame(at), size, "N", LABEL);
    let contacts = hud.contacts.iter().flatten();
    // Structures under Mechs, and the target over both.
    let order = |c: &&Contact| (c.is_target, c.kind == TargetKind::Actor);
    let mut ordered: Vec<&Contact> = contacts.collect();
    ordered.sort_by_key(order);
    for contact in ordered {
        let (x, y) = (contact.east / reach, contact.north / reach);
        let distance = x.hypot(y);
        let past = distance > 1.0;
        let fit = if past { 1.0 / distance } else { 1.0 };
        let at = [centre[0] + x * fit * inside, centre[1] - y * fit * inside];
        let size = if past { 5.5 } else { 7.0 } * s * k * radar.scale_at(at);
        let facing = contact.facing_degrees.map(|f| radar.turned(at, f));
        contact_mark(
            pen,
            contact,
            radar.on_frame(at),
            size,
            facing,
            identify_of(hud, contact.id),
        );
    }
    // The player's nav points, diamonds, pinned to the rim past the reach.
    for mark in hud.nav_points.iter().flatten() {
        let (x, y) = (mark.east / reach, mark.north / reach);
        let distance = x.hypot(y);
        let fit = if distance > 1.0 { 1.0 / distance } else { 1.0 };
        let at = [centre[0] + x * fit * inside, centre[1] - y * fit * inside];
        let size = 6.0 * s * k * radar.scale_at(at);
        nav_mark(pen, mark, radar.on_frame(at), size);
    }
    // The legs dashed out along their bearing, on the plane; the player's
    // mark turned to them.
    pen.c.enter(radar.plane);
    legs_mark(pen, centre, legs, 12.0 * s * k, r * 0.8, LEGS_INK);
    pen.c.flat();
    let own = [centre[0], centre[1] + 2.0 * s * k];
    pen.triangle(
        radar.on_frame(own),
        7.0 * s * k * radar.scale_at(own),
        radar.turned(own, legs),
        GREEN,
    );
    // The range over the rim's top: the board set it at the top left, where
    // the speed bar's top leans in on the locked pose.
    let top = radar.on_frame([centre[0], centre[1] - r]);
    let metres = (hud.radar_range / 200.0).round() as i32;
    pen.text(
        [top[0], top[1] - 8.0 * s],
        16.0 * s,
        &format!("{metres} M"),
        LABEL,
        Align::Centre,
    );
}

// ------------------------------------------------------------ the dash's pages

/// **A display page's scale**: the HUD's marks are 18 at 1080 lines, the
/// displays' floor 24 (the first board's), so the console's elements are
/// drawn a third larger on a page; the page is laid out for the dash's 512
/// by 384 and scaled with its height.
const PAGE_S: f32 = 24.0 / 18.0;
pub(crate) const PAGE_HEIGHT: f32 = 384.0;
/// A bar's value over it, in the pen's units on a page: 28 of the page's
/// pixels.
const PAGE_VALUE: f32 = 21.0;
/// Its bars, in the page's pixels: the speed bar at the left edge and the
/// heat bar at the right, laid over the radar, the pips' top and foot.
const PAGE_BAR_EDGE: f32 = 16.0;
const PAGE_BAR_TOP: f32 = 66.0;
const PAGE_BAR_FOOT: f32 = 326.0;
/// The dimming ground under each bar, round its value, pips and symbol:
/// how far past the bar it reaches either side and up and down, in the
/// page's pixels (the owner, 2026-09-29: no wider than it needs to be);
/// black at 62%, the HUD's radar's ground. The throttle's caret stands just
/// outside it, against its inner edge.
const PAGE_GROUND_SIDE: f32 = 6.0;
const PAGE_GROUND_UP: f32 = 38.0;
const PAGE_GROUND_DOWN: f32 = 48.0;
const PAGE_DIM: Colour = [0, 0, 0, 158];
/// **The radar over the whole page**: the player at its middle, the reach
/// a ring this far from it (the page's height less a margin), so a contact
/// anywhere on the page stands where it is and one past the page is pinned
/// to its edge, [`PAGE_PIN`] in.
const PAGE_REACH: f32 = 176.0;
/// How far in from a bar the pinned marks keep: its ground and the caret
/// against it.
const PAGE_CARET_CLEAR: f32 = 30.0;
const PAGE_PIN: f32 = 10.0;
/// The warning's baseline, at the foot, on its own ground.
const PAGE_WARNING: f32 = 372.0;
/// **The radar's centre**, how far down the page: its middle (the board's
/// and the HUD's). `console_page_at` takes another, for the forward-biased
/// look the owner asked to see (more ahead than behind, the radar being
/// heading-up).
const PAGE_CENTRE_DOWN: f32 = 0.5;
/// **The jump jets' fuel** on a chassis with jets, a small bar across right
/// of the speed's icon (the owner, 2026-09-29): its length and height, and
/// the gap from the icon's middle, in the page's pixels. Lit from the left
/// to the fuel, green full and amber recharging, as the dash's JUMP lamp.
const PAGE_JUMP_LENGTH: f32 = 44.0;
const PAGE_JUMP_HEIGHT: f32 = 9.0;
const PAGE_JUMP_FROM: f32 = 26.0;
/// **The heat sinks' warning**, left of the heat's icon, while critical
/// hits have taken any (`HudState::heat_sinks_lost`): its right end's gap
/// from the icon's middle.
const PAGE_SINKS_FROM: f32 = 26.0;
/// **The altitude over the speed**, while the Mech is off the ground by
/// more than this many metres, and how far its line stands over the value's.
const PAGE_AIRBORNE: f32 = 0.5;
const PAGE_ALTITUDE_RISE: f32 = 30.0;
/// Black: a backlit screen's off.
const PAGE_OFF: Colour = [0, 0, 0, 255];

/// Where the ray from `centre` at `angle` degrees clockwise from up leaves
/// the rectangle `r`, as its distance.
fn to_edge(centre: [f32; 2], angle: f32, r: [f32; 4]) -> f32 {
    let (sin, cos) = angle.to_radians().sin_cos();
    let (dx, dy) = (sin, -cos);
    let across = if dx > 0.0 {
        (r[2] - centre[0]) / dx
    } else if dx < 0.0 {
        (r[0] - centre[0]) / dx
    } else {
        f32::MAX
    };
    let down = if dy > 0.0 {
        (r[3] - centre[1]) / dy
    } else if dy < 0.0 {
        (r[1] - centre[1]) / dy
    } else {
        f32::MAX
    };
    across.min(down)
}

/// A point `d` from `centre`, pulled back onto the rectangle `r` where it
/// lies past it; and whether it did.
fn pinned(centre: [f32; 2], d: [f32; 2], r: [f32; 4]) -> ([f32; 2], bool) {
    let x = if d[0] > 0.0 {
        d[0] / (r[2] - centre[0])
    } else {
        d[0] / (r[0] - centre[0])
    };
    let y = if d[1] > 0.0 {
        d[1] / (r[3] - centre[1])
    } else {
        d[1] / (r[1] - centre[1])
    };
    let t = x.max(y);
    if t > 1.0 {
        ([centre[0] + d[0] / t, centre[1] + d[1] / t], true)
    } else {
        ([centre[0] + d[0], centre[1] + d[1]], false)
    }
}

/// **The dash centre's page in the Active cockpit** (E6; the owner's notes
/// on its first cut, 2026-09-29): **the radar over the whole screen**, the
/// HUD's heading-up radar on the legs with the player at the middle, its
/// reach a ring as tall as the page and its half-reach another, the
/// bearings' ticks on the reach, `N` just inside it on north's bearing,
/// **a pulse** out from the player every few seconds in place of the sweep,
/// brightening the contours as it passes, the view cone out to the edges,
/// a contact's **detection ring** the first time it comes within the reach, every contact where it
/// stands between the bars and those under them or past the page pinned
/// small at their edge; **the
/// speed and heat bars laid over it** at its edges, each on a dimming
/// ground, **with no scale**: each bar's value, whole, over it, the
/// throttle's caret on its inner side, its symbol under it; SHUTDOWN or
/// OVERRIDE at the foot on its own ground. At the canvas's size, the dash's
/// 512 by 384.
///
/// `detected` holds, a contact of `hud.contacts` each, the mission tick it
/// first came within the radar's reach, for its detection ring.
///
/// `grow`, 0 to 1: the radar growing from its centre as the cockpit starts
/// (E9); 1 whole.
pub fn console_page(
    canvas: &mut Canvas<'_>,
    hud: &HudState,
    tick: i32,
    ground: Option<&Ground>,
    detected: &[Option<i32>],
    grow: f32,
) {
    console_page_at(canvas, hud, tick, PAGE_CENTRE_DOWN, ground, detected, grow);
}

/// [`console_page`] with the radar's centre `centre_down` of the way down
/// the page.
fn console_page_at(
    canvas: &mut Canvas<'_>,
    hud: &HudState,
    tick: i32,
    centre_down: f32,
    ground: Option<&Ground>,
    detected: &[Option<i32>],
    grow: f32,
) {
    let (w, h) = (canvas.size.0 as f32, canvas.size.1 as f32);
    let unit = h / PAGE_HEIGHT;
    let s = PAGE_S * unit;
    let seconds = tick as f32 / TICKS_PER_SECOND;
    let blink = blinking(seconds);
    let mut pen = Pen { c: canvas, s };
    // Its layers named for the radar's census (K8, `radar_map::canvas`).
    pen.c.layer("page");
    pen.c.fill_rect([0.0, 0.0, w, h], 0.0, PAGE_OFF);
    let (top, foot) = (PAGE_BAR_TOP * unit, PAGE_BAR_FOOT * unit);
    let (edge, width) = (PAGE_BAR_EDGE * unit, BAR_WIDTH * s);
    if matches!(hud.radar_mode, 1 | 2) {
        // Pinned marks between the bars' grounds, clear of their values and
        // pips.
        let pin = PAGE_PIN * unit;
        let clear = edge + width + PAGE_CARET_CLEAR * unit + pin;
        let pins = [clear, pin, w - clear, h - pin];
        let centre = [w / 2.0, h * centre_down];
        let field = Field {
            r: [0.0, 0.0, w, h],
            centre,
            pins,
            unit,
        };
        let time = Time { tick, seconds };
        let mark = pen.c.mark();
        radar_field(&mut pen, hud, &field, time, ground, detected);
        iris(pen.c, mark, grow);
    }
    pen.c.layer("bars");
    let side = PAGE_GROUND_SIDE * unit;
    let ground = |x0: f32, x1: f32| {
        [
            x0 - side,
            top - PAGE_GROUND_UP * unit,
            x1 + side,
            foot + PAGE_GROUND_DOWN * unit,
        ]
    };
    let (x0, x1) = (edge, edge + width);
    let airborne = hud.altitude_m > PAGE_AIRBORNE;
    let mut left_ground = ground(x0, x1);
    if airborne {
        left_ground[1] -= PAGE_ALTITUDE_RISE * unit;
    }
    pen.c.fill_rect(left_ground, 3.0 * unit, PAGE_DIM);
    let b = flat_bar(&mut pen, [x0, top, x1, foot], 1.0);
    speed_bar(&mut pen, hud, &b, Words::Page);
    if let Some(fuel) = hud.jump_fuel {
        // Right of the speed's icon, on a ground of its own from the bar's.
        let icon = b.symbol_under(s);
        let (u0, u1) = (
            icon[0] + PAGE_JUMP_FROM * unit,
            icon[0] + (PAGE_JUMP_FROM + PAGE_JUMP_LENGTH) * unit,
        );
        let half = PAGE_JUMP_HEIGHT * unit / 2.0;
        let r = [u0, icon[1] - half, u1, icon[1] + half];
        let pad = 8.0 * unit;
        pen.c.fill_rect(
            [left_ground[2], r[1] - pad, r[2] + pad, r[3] + pad],
            3.0 * unit,
            PAGE_DIM,
        );
        jump_bar(&mut pen, r, fuel);
    }
    if airborne {
        // Over the speed's value, the altitude whole, in metres.
        let at = [
            (x0 + x1) / 2.0,
            top - (BAR_PAD + 6.0) * s - PAGE_ALTITUDE_RISE * unit,
        ];
        let words = format!("{} M", hud.altitude_m.floor() as i32);
        pen.text(at, 24.0 * unit, &words, LABEL, Align::Centre);
    }
    let (x0, x1) = (w - edge - width, w - edge);
    let right_ground = ground(x0, x1);
    pen.c.fill_rect(right_ground, 3.0 * unit, PAGE_DIM);
    let b = flat_bar(&mut pen, [x0, top, x1, foot], -1.0);
    heat_bar(&mut pen, hud, blink, &b, Words::Page);
    if hud.heat_sinks_lost > 0 {
        // Left of the heat's icon, on a ground of its own to the bar's.
        pen.c.flat();
        let icon = b.symbol_under(s);
        let n = hud.heat_sinks_lost;
        let words = if n == 1 {
            "1 SINK LOST".to_owned()
        } else {
            format!("{n} SINKS LOST")
        };
        let size = 20.0 * unit;
        let right = icon[0] - PAGE_SINKS_FROM * unit;
        let left = right - pen.c.atlas.width(size, &words);
        let rise = pen.c.atlas.cap_height(size);
        let pad = 8.0 * unit;
        pen.c.fill_rect(
            [
                left - pad,
                icon[1] - rise / 2.0 - pad,
                right_ground[0],
                icon[1] + rise / 2.0 + pad,
            ],
            3.0 * unit,
            PAGE_DIM,
        );
        pen.text(
            [right, icon[1] + rise / 2.0],
            size,
            &words,
            AMBER,
            Align::Right,
        );
    }
    let warning = match hud.heat_warning {
        HeatWarning::Imminent if blink => Some(("SHUTDOWN", RED)),
        HeatWarning::Overridden => Some(("OVERRIDE", AMBER)),
        _ => None,
    };
    if let Some((words, colour)) = warning {
        pen.c.flat();
        let size = 24.0 * unit;
        let across = pen.c.atlas.width(size, words) / 2.0 + 10.0 * unit;
        let base = PAGE_WARNING * unit;
        let rise = pen.c.atlas.cap_height(size);
        pen.c.fill_rect(
            [
                w / 2.0 - across,
                base - rise - 7.0 * unit,
                w / 2.0 + across,
                base + 7.0 * unit,
            ],
            3.0 * unit,
            PAGE_DIM,
        );
        pen.text([w / 2.0, base], size, words, colour, Align::Centre);
    }
}

/// **The jump jets' fuel** in `r`, across: a frame, and the fuel lit from
/// the left, green full and amber while it recharges (the dash's JUMP
/// lamp's colours).
fn jump_bar(pen: &mut Pen<'_, '_>, r: [f32; 4], fuel: f32) {
    let s = pen.s;
    pen.c.enter(Panel::FLAT);
    let p = 2.5 * s;
    pen.frame([r[0] - p, r[1] - p, r[2] + p, r[3] + p], 1.5 * s, DIM);
    pen.c.fill_rect(r, s, UNLIT);
    let colour = if fuel >= 0.999 { GREEN } else { AMBER };
    let lit = r[0] + fuel.clamp(0.0, 1.0) * (r[2] - r[0]);
    if lit > r[0] {
        pen.fill([r[0], r[1], lit, r[3]], s, colour, true);
    }
}

/// Where a page's radar lies: the page's rectangle, the player's place on
/// it, the clear field between the bars that pinned marks keep to, and the
/// page's pixel.
struct Field {
    r: [f32; 4],
    centre: [f32; 2],
    pins: [f32; 4],
    unit: f32,
}

/// The mission's clock for the page's motion: its tick, and in seconds.
#[derive(Debug, Clone, Copy)]
struct Time {
    tick: i32,
    seconds: f32,
}

/// **The radar's pulse** (the owner, 2026-09-29, in place of the sweep): a
/// soft ring out from the player's mark every [`PULSE_PERIOD`] seconds,
/// crossing past the page's farthest corner in [`PULSE_TRAVEL`], the
/// contours under it brightening as it passes. Its trailing glow, how far
/// behind its edge it reaches (the page's pixels) and in how many rings.
const PULSE_PERIOD: f32 = 4.0;
const PULSE_TRAVEL: f32 = 2.6;
const PULSE_TRAIL: f32 = 30.0;
const PULSE_TRAIL_RINGS: usize = 6;
const PULSE_EDGE: Colour = [61, 226, 92, 120];
const PULSE_GLOW: Colour = [61, 226, 92, 18];
/// How much brighter a contour stands under the pulse, at most, and how far
/// either side of its edge the brightening reaches (the page's pixels).
const PULSE_CONTOUR: Colour = [61, 226, 92, 170];
const PULSE_REACH: f32 = 36.0;
/// **A contact's detection ring**, the first time it comes within the
/// radar's reach: out from its mark to this many of the page's pixels past
/// it over this many seconds, fading, in its relation's colour.
const DETECT_SECONDS: f32 = 1.2;
const DETECT_SPREAD: f32 = 26.0;

/// Where the pulse's edge stands now, from the player's mark, in the page's
/// pixels: `None` between pulses. It reaches `far`, the farthest corner.
fn pulse_radius(seconds: f32, far: f32) -> Option<f32> {
    let into = seconds.rem_euclid(PULSE_PERIOD);
    (into < PULSE_TRAVEL).then(|| into / PULSE_TRAVEL * far)
}

/// **The contours**: every fifth level drawn a little stronger (the
/// interval is the mission's, `Heights::interval`); the grid they are
/// traced through, one sample every this many of the page's pixels; their
/// inks.
const CONTOUR_MAJOR: i32 = 5;
const CONTOUR_STEP: f32 = 8.0;
const CONTOUR: Colour = [61, 226, 92, 40];
const CONTOUR_STRONG: Colour = [61, 226, 92, 80];

/// **The ground's contours under the radar** (the owner's topographic map):
/// the ground sampled on a grid over the page in the radar's frame, heading
/// up, and each level's contour traced through it (`topography::contours`)
/// as a thin line, no rim, under everything else the radar draws.
fn ground_contours(
    pen: &mut Pen<'_, '_>,
    hud: &HudState,
    field: &Field,
    ground: &Ground,
    pulse: Option<f32>,
    twist: f32,
) {
    // The page is the torso's frame, the ground the legs': a sample turned
    // back by the twist (`torso_frame`'s inverse, `radar_map::lines`).
    let s = pen.s;
    let (r, centre, unit) = (field.r, field.centre, field.unit);
    let reach = (hud.radar_range / 2.0).max(1.0);
    let per_pixel = reach / (PAGE_REACH * unit);
    // **Drawn once and moved** where the device draws maps
    // (`crate::radar_map`, 2026-10-12); the lines (`radar_map::lines`)
    // where it does not, or no map fits yet. The pulse lifts only the
    // alpha: the lines and the pulse share their colour.
    let shown = [r[0], r[2]]
        .into_iter()
        .flat_map(|x| [r[1], r[3]].map(|y| (x - centre[0]).hypot(y - centre[1])))
        .fold(0.0f32, f32::max);
    let look = crate::radar_map::Look {
        centre,
        shown,
        per_pixel,
        twist,
        step: CONTOUR_STEP * unit,
        width: 1.2 * s,
        major: CONTOUR_MAJOR,
        minor_colour: CONTOUR,
        major_colour: CONTOUR_STRONG,
        pulse_alpha: PULSE_CONTOUR[3],
        pulse_reach: PULSE_REACH * unit,
    };
    if pen.c.maps
        && crate::radar_map::on()
        && crate::radar_map::draw(pen.c, r, ground, pulse, &look)
    {
        return;
    }
    crate::radar_map::lines(pen.c, r, ground, pulse, &look);
}

/// **Words on a page by their middle**, as the first board sets them: `at`
/// the left, middle or right of the line and its cap's middle.
fn page_words(
    pen: &mut Pen<'_, '_>,
    at: [f32; 2],
    size: f32,
    words: &str,
    colour: Colour,
    align: Align,
) {
    let rise = pen.c.atlas.cap_height(size) / 2.0;
    pen.text([at[0], at[1] + rise], size, words, colour, align);
}

/// **A page's reserved rectangle for the 3D model** (E5, the dash's own),
/// the first board's dim corner marks round it, and until E5 fills it **the
/// chassis's silhouettes** in it, the front over the rear, each coloured by
/// its armour as the HUD's panels are. `r` is `[x, y, width, height]`.
fn page_model(
    pen: &mut Pen<'_, '_>,
    r: [f32; 4],
    shape: Option<&Silhouette>,
    sections: Option<&[SectionState; SECTIONS]>,
) {
    let s = pen.s;
    let [x, y, w, h] = r;
    pen.c.enter(Panel::FLAT);
    let l = 16.0 * s / PAGE_S;
    for (cx, cy, sx, sy) in [
        (x, y, 1.0, 1.0),
        (x + w, y, -1.0, 1.0),
        (x + w, y + h, -1.0, -1.0),
        (x, y + h, 1.0, -1.0),
    ] {
        pen.c
            .line([cx + sx * l, cy], [cx, cy], 2.0 * s / PAGE_S, DIM);
        pen.c
            .line([cx, cy], [cx, cy + sy * l], 2.0 * s / PAGE_S, DIM);
    }
    let (Some(shape), Some(sections)) = (shape, sections) else {
        return;
    };
    // Two views stacked in the rectangle, a margin in from its marks.
    let pad = 12.0 * s / PAGE_S;
    let half = (h - 3.0 * pad) / 2.0;
    let q = ((w - 2.0 * pad) / shape.size[0]).min(half / shape.size[1]);
    let built = shape.at(q);
    let across = x + (w - shape.size[0] * q) / 2.0;
    for (view, top) in [(FRONT, y + pad), (REAR, y + 2.0 * pad + half)] {
        let down = (half - shape.size[1] * q) / 2.0;
        silhouette(
            pen,
            &Panel::FLAT,
            shape,
            &built,
            view,
            q,
            [across, top + down],
            sections,
        );
    }
    pen.c.enter(Panel::FLAT);
}

/// **The rectangles the first board reserved for the 3D model** (E5),
/// `[x, y, width, height]` in its pixels of the dash's 384-high page: the
/// target page's and the damage page's.
pub const TARGET_MODEL: [f32; 4] = [16.0, 52.0, 220.0, 296.0];
pub const DAMAGE_MODEL: [f32; 4] = [16.0, 52.0, 200.0, 316.0];

/// **The ORDNANCE page's picture**, `[x, y, width, height]` in the page's
/// pixels: under the title, clear of the page marks, 1.6 wide to 1 high;
/// the device copies the captured view into it.
pub const ORDNANCE_PICTURE: [f32; 4] = [16.0, 48.0, 480.0, 300.0];

/// **The ORDNANCE page** (the owner's, 2026-10-01): the original's weapon
/// view live on the centre display, the player's newest missile's own view
/// at zoom 2.0 (`docs/behavior/external-camera.md`, *Mode 3*). With
/// `feeding` the picture's ground is left for the device's copy and the
/// title says IN FLIGHT; without, NO ORDNANCE IN FLIGHT stands in it.
pub fn ordnance_page(canvas: &mut Canvas<'_>, feeding: bool, dim: bool) {
    let (w, h) = (canvas.size.0 as f32, canvas.size.1 as f32);
    let unit = h / PAGE_HEIGHT;
    let mut pen = Pen {
        c: canvas,
        s: PAGE_S * unit,
    };
    pen.c.fill_rect([0.0, 0.0, w, h], 0.0, PAGE_OFF);
    let at = |x: f32, y: f32| [x * unit, y * unit];
    let size = PAGE_HEAD * unit;
    page_words(
        &mut pen,
        at(16.0, 26.0),
        size,
        "ORDNANCE",
        lit(LABEL, dim, Lit::Base),
        Align::Left,
    );
    if feeding {
        page_words(
            &mut pen,
            at(496.0, 26.0),
            size,
            "IN FLIGHT",
            lit(GREEN, dim, Lit::Base),
            Align::Right,
        );
    }
    let [x, y, pw, ph] = ORDNANCE_PICTURE.map(|v| v * unit);
    let frame = 3.0 * unit;
    pen.c.stroke_rect(
        [x - frame, y - frame, x + pw + frame, y + ph + frame],
        1.5 * unit,
        0.0,
        lit(DIM, dim, Lit::Base),
    );
    if !feeding {
        page_words(
            &mut pen,
            [x + pw / 2.0, y + ph / 2.0],
            size,
            "NO ORDNANCE IN FLIGHT",
            lit(DIM, dim, Lit::Base),
            Align::Centre,
        );
    }
}

/// **The dash's 3D model's colours** (E5) for `sections`, by the
/// silhouettes' own rule: each section in its armour's band facing ahead
/// (a torso's own front armour against what it was built with, else the
/// section's share), the three torsos' backs by their rear armour, a lost
/// section the silhouettes' dim red, a part tagged none dim. sRGB, 0 to 1,
/// premultiplied, in `InteriorDoll::colours`' order.
#[must_use]
pub fn doll_colours(sections: &[SectionState; SECTIONS]) -> [[f32; 4]; 12] {
    doll_colours_in(sections, GREEN, DIM)
}

/// [`doll_colours`] with its intact band in `intact` and an untagged part
/// in `untagged` (the Clan band's blue, the owner, 2026-11-01); the damaged
/// bands and a lost section as ever.
#[must_use]
pub fn doll_colours_in(
    sections: &[SectionState; SECTIONS],
    intact: Colour,
    untagged: Colour,
) -> [[f32; 4]; 12] {
    let f = |c: Colour| {
        let a = f32::from(c[3]) / 255.0;
        [
            f32::from(c[0]) / 255.0 * a,
            f32::from(c[1]) / 255.0 * a,
            f32::from(c[2]) / 255.0 * a,
            1.0,
        ]
    };
    let mut out = [f(untagged); 12];
    for (i, section) in sections.iter().enumerate() {
        let colour = |view| {
            if section.destroyed {
                LOST_DIM
            } else {
                match armour_colour(section_share(section, i, view)) {
                    GREEN => intact,
                    other => other,
                }
            }
        };
        out[i] = f(colour(FRONT));
        if (1..=3).contains(&i) {
            out[8 + i - 1] = f(colour(REAR));
        }
    }
    out
}

/// The first board's pages' type: a heading, a line, a name.
const PAGE_HEAD: f32 = 24.0;
const PAGE_NAME: f32 = 32.0;

/// **The dash's left display in the Active cockpit: the target** (E6, the
/// first board's page): TARGET and its range over the page; the reserved
/// rectangle for its 3D model (E5), the silhouettes in it until then; its
/// name in its relation's colour over a rule, its designation, its faction
/// (E7), and once scanned its pilot's rank with the board's five pips and
/// its weapons (lost ones red, repeats folded where they would not fit),
/// else NOT SCANNED; SCANNED or NOT SCANNED at the foot. With no target, NO
/// TARGET and STANDBY. At the canvas's size, the dash's 512
/// by 384. `modelled`: the device draws the 3D model over the rectangle
/// (E5), so it carries only its corner marks.
pub fn target_page(
    canvas: &mut Canvas<'_>,
    hud: &HudState,
    card: Option<&Card<'_>>,
    modelled: bool,
) {
    let (w, h) = (canvas.size.0 as f32, canvas.size.1 as f32);
    let unit = h / PAGE_HEIGHT;
    let mut pen = Pen {
        c: canvas,
        s: PAGE_S * unit,
    };
    pen.c.fill_rect([0.0, 0.0, w, h], 0.0, PAGE_OFF);
    let at = |x: f32, y: f32| [x * unit, y * unit];
    page_words(
        &mut pen,
        at(16.0, 26.0),
        PAGE_HEAD * unit,
        "TARGET",
        LABEL,
        Align::Left,
    );
    let model = TARGET_MODEL.map(|v| v * unit);
    let Some(target) = hud.target.as_ref().filter(|t| !t.destroyed) else {
        page_model(&mut pen, model, None, None);
        page_words(
            &mut pen,
            at(376.0, 180.0),
            PAGE_NAME * unit,
            "NO TARGET",
            LABEL,
            Align::Centre,
        );
        page_words(
            &mut pen,
            at(376.0, 216.0),
            PAGE_HEAD * unit,
            "STANDBY",
            DIM,
            Align::Centre,
        );
        return;
    };
    let colour = relation_colour(target.relation);
    if let Some(metres) = target_metres(hud) {
        let words = format!("{} M", metres.round() as i32);
        page_words(
            &mut pen,
            at(496.0, 26.0),
            PAGE_HEAD * unit,
            &words,
            GREEN,
            Align::Right,
        );
    }
    page_model(
        &mut pen,
        model,
        card.and_then(|c| c.silhouette).filter(|_| !modelled),
        target.sections.as_ref(),
    );
    let name = card.map_or_else(|| target_name(target), |c| c.name.clone());
    page_words(
        &mut pen,
        at(252.0, 76.0),
        PAGE_NAME * unit,
        &name,
        colour,
        Align::Left,
    );
    pen.line(at(252.0, 98.0), at(496.0, 98.0), 2.5 * unit, colour);
    let mut y = 124.0;
    if let Some(designation) = card.and_then(|c| c.designation.as_ref()) {
        page_words(
            &mut pen,
            at(252.0, y),
            PAGE_HEAD * unit,
            designation,
            GREEN,
            Align::Left,
        );
        y += 30.0;
    }
    // Its faction, fitted to the page's column (FREE RASALHAGUE REPUBLIC).
    if let Some(faction) = card.and_then(|c| c.faction) {
        let (words, size) = fitted(&pen, faction, PAGE_HEAD * unit, 16.0 * unit, 244.0 * unit);
        page_words(&mut pen, at(252.0, y), size, &words, LABEL, Align::Left);
        y += 30.0;
    }
    if target.identified
        && let Some(rank) = card.and_then(|c| c.rank)
    {
        page_words(
            &mut pen,
            at(252.0, y),
            PAGE_HEAD * unit,
            rank.word(),
            colour,
            Align::Left,
        );
        rank_pips(&mut pen, at(386.0, y), unit, rank, colour);
        y += 38.0;
    }
    if target.identified {
        if let Some(card) = card.filter(|c| !c.weapons.is_empty()) {
            page_words(
                &mut pen,
                at(252.0, y),
                PAGE_HEAD * unit,
                "WEAPONS",
                LABEL,
                Align::Left,
            );
            // As many as the page holds, a weapon carried more than once
            // folded as the HUD's panel folds it (`M LASER ×4`) where they
            // would not all fit, the rest counted.
            let room = ((340.0 - y) / 28.0).floor().max(1.0) as usize;
            for (i, (weapon, lost)) in weapon_rows(&card.weapons, room).iter().enumerate() {
                let ink = if *lost {
                    RED
                } else if weapon.starts_with('+') {
                    LABEL
                } else {
                    GREEN
                };
                page_words(
                    &mut pen,
                    at(252.0, y + 30.0 + i as f32 * 28.0),
                    PAGE_HEAD * unit,
                    weapon,
                    ink,
                    Align::Left,
                );
            }
        }
    } else {
        page_words(
            &mut pen,
            at(252.0, y),
            PAGE_HEAD * unit,
            "NOT SCANNED",
            AMBER,
            Align::Left,
        );
    }
    let (foot, ink) = if target.identified {
        ("SCANNED", GREEN)
    } else {
        ("NOT SCANNED", AMBER)
    };
    page_words(
        &mut pen,
        at(16.0, 368.0),
        PAGE_HEAD * unit,
        foot,
        ink,
        Align::Left,
    );
}

/// **What [`target_page`] draws from** (task B4), with whether the device
/// draws its model, which the dash page's key carries: the target as the
/// pages read it and its card.
pub(crate) fn target_page_key(key: &mut PageKey, hud: &HudState, card: Option<&Card<'_>>) {
    target_key(key, hud);
    key.card(card);
}

/// The damage table's rows: the first board's order and names, and each
/// one's place in `HudState::sections` (head, left, centre and right torso,
/// arms, legs).
const DAMAGE_ROWS: [(&str, usize); 8] = [
    ("HD", 0),
    ("CT", 2),
    ("LT", 1),
    ("RT", 3),
    ("LA", 4),
    ("RA", 5),
    ("LL", 6),
    ("RL", 7),
];

/// **The dash's right display in the Active cockpit: the own Mech's damage**
/// (E6, the first board's page): DAMAGE and its designation over the page;
/// the reserved rectangle for its 3D model (E5), the silhouettes in it
/// until then; a table of each section's front armour, rear armour (the
/// three torsos') and structure in percent, coloured by band, a lost
/// section's LOST; its tonnage and weight class at the foot. At the
/// canvas's size, the dash's 512 by 384. `modelled`: the device draws the
/// 3D model over the rectangle (E5), so it carries only its corner marks.
pub fn damage_page(
    canvas: &mut Canvas<'_>,
    hud: &HudState,
    card: Option<&Card<'_>>,
    modelled: bool,
) {
    let (w, h) = (canvas.size.0 as f32, canvas.size.1 as f32);
    let unit = h / PAGE_HEIGHT;
    let mut pen = Pen {
        c: canvas,
        s: PAGE_S * unit,
    };
    pen.c.fill_rect([0.0, 0.0, w, h], 0.0, PAGE_OFF);
    let at = |x: f32, y: f32| [x * unit, y * unit];
    let size = PAGE_HEAD * unit;
    page_words(&mut pen, at(16.0, 26.0), size, "DAMAGE", LABEL, Align::Left);
    if let Some(card) = card {
        let label = card
            .designation
            .clone()
            .unwrap_or_else(|| card.name.clone());
        page_words(&mut pen, at(496.0, 26.0), size, &label, GREEN, Align::Right);
    }
    page_model(
        &mut pen,
        DAMAGE_MODEL.map(|v| v * unit),
        card.and_then(|c| c.silhouette).filter(|_| !modelled),
        Some(&own_figure(&hud.sections)),
    );
    for (words, x, align) in [
        ("SEC", 236.0, Align::Left),
        ("ARM", 336.0, Align::Right),
        ("REAR", 414.0, Align::Right),
        ("INT", 494.0, Align::Right),
    ] {
        page_words(&mut pen, at(x, 70.0), size, words, LABEL, align);
    }
    pen.line(at(236.0, 86.0), at(496.0, 86.0), 1.5 * unit, DIM);
    let percent = |v: f32| format!("{}", (v.clamp(0.0, 1.0) * 100.0).round() as i32);
    // **Each row names the side its part stands on**: on a chassis whose
    // tags are mirrored, the row called LA reads the section tagged RA
    // (`mech_silhouette::named_by_side`), as the doll beside it shows.
    let mirrored = card.and_then(|c| c.silhouette).is_some_and(|s| s.mirrored);
    for (row, (name, index)) in DAMAGE_ROWS.into_iter().enumerate() {
        let index = crate::mech_silhouette::named_by_side(index, mirrored);
        let section = &hud.sections[index];
        let y = 108.0 + row as f32 * 32.0;
        let ink = if section.destroyed { RED } else { GREEN };
        page_words(&mut pen, at(236.0, y), size, name, ink, Align::Left);
        if section.destroyed {
            page_words(&mut pen, at(494.0, y), size, "LOST", RED, Align::Right);
            continue;
        }
        let front = section_share(section, index, FRONT);
        let ink = if front <= 0.0 {
            RED
        } else {
            armour_colour(front)
        };
        page_words(
            &mut pen,
            at(336.0, y),
            size,
            &percent(front),
            ink,
            Align::Right,
        );
        if (1..=3).contains(&index) && section.rear_built > 0.0 {
            let rear = section_share(section, index, REAR);
            page_words(
                &mut pen,
                at(414.0, y),
                size,
                &percent(rear),
                armour_colour(rear),
                Align::Right,
            );
        } else {
            page_words(&mut pen, at(414.0, y), size, "\u{2014}", DIM, Align::Right);
        }
        let internal = section.internal;
        let ink = if internal < 1.0 {
            armour_colour(internal)
        } else {
            LABEL
        };
        page_words(
            &mut pen,
            at(494.0, y),
            size,
            &percent(internal),
            ink,
            Align::Right,
        );
    }
    if let Some(tons) = card.and_then(|c| c.tons) {
        let words = format!("{tons} T  \u{b7}  {}", weight_class(tons));
        page_words(&mut pen, at(236.0, 366.0), size, &words, LABEL, Align::Left);
    }
}

/// **What [`damage_page`] draws from** (task B4), with whether the device
/// draws its model: the sections whole and the own card.
pub(crate) fn damage_page_key(key: &mut PageKey, hud: &HudState, card: Option<&Card<'_>>) {
    key.debug(&hud.sections).card(card);
}

/// **The status page's rectangles for the two 3D models**, `[x, y, width,
/// height]` in the dash's 384-high page: the target's in the top row, the
/// own Mech's in the bottom one.
pub const STATUS_TARGET_MODEL: [f32; 4] = [12.0, 40.0, 164.0, 144.0];
pub const STATUS_OWN_MODEL: [f32; 4] = [12.0, 232.0, 164.0, 144.0];

/// **The status page** (the owner, 2026-10-30, for the Commando's two-display
/// dash): one medium display in two rows of simplified data, the target's
/// on top and the own Mech's below, each its model (E5) beside its name, a
/// grid of its eight sections coloured by their armour, and its armour and
/// structure overall. `modelled`: the device draws the target's and the own
/// Mech's models over their rectangles.
pub fn status_page(
    canvas: &mut Canvas<'_>,
    hud: &HudState,
    target_card: Option<&Card<'_>>,
    own_card: Option<&Card<'_>>,
    modelled: [bool; 2],
) {
    let (w, h) = (canvas.size.0 as f32, canvas.size.1 as f32);
    let unit = h / PAGE_HEIGHT;
    let mut pen = Pen {
        c: canvas,
        s: PAGE_S * unit,
    };
    pen.c.fill_rect([0.0, 0.0, w, h], 0.0, PAGE_OFF);
    pen.line([0.0, 192.0 * unit], [w, 192.0 * unit], 1.5 * unit, DIM);
    match hud.target.as_ref().filter(|t| !t.destroyed) {
        Some(target) => {
            let range = target_metres(hud).map(|m| format!("{} M", m.round() as i32));
            let name = target_card.map_or_else(|| target_name(target), |c| c.name.clone());
            let mirrored = target_card
                .and_then(|c| c.silhouette)
                .is_some_and(|s| s.mirrored);
            status_row(
                &mut pen,
                unit,
                0.0,
                (
                    "TARGET",
                    range.as_deref().unwrap_or(""),
                    &name,
                    relation_colour(target.relation),
                ),
                STATUS_TARGET_MODEL,
                target_card
                    .and_then(|c| c.silhouette)
                    .filter(|_| !modelled[0]),
                target.sections.as_ref(),
                target.sections.as_ref(),
                mirrored,
            );
        }
        None => {
            let at = |x: f32, y: f32| [x * unit, y * unit];
            page_words(
                &mut pen,
                at(16.0, 22.0),
                PAGE_HEAD * unit,
                "TARGET",
                LABEL,
                Align::Left,
            );
            page_model(&mut pen, STATUS_TARGET_MODEL.map(|v| v * unit), None, None);
            page_words(
                &mut pen,
                at(336.0, 100.0),
                PAGE_NAME * unit,
                "NO TARGET",
                LABEL,
                Align::Centre,
            );
            page_words(
                &mut pen,
                at(336.0, 136.0),
                PAGE_HEAD * unit,
                "STANDBY",
                DIM,
                Align::Centre,
            );
        }
    }
    let designation = own_card
        .and_then(|c| c.designation.clone())
        .unwrap_or_default();
    let name = own_card.map_or_else(String::new, |c| c.name.clone());
    status_row(
        &mut pen,
        unit,
        192.0,
        ("STATUS", &designation, &name, GREEN),
        STATUS_OWN_MODEL,
        own_card.and_then(|c| c.silhouette).filter(|_| !modelled[1]),
        Some(&hud.sections),
        Some(&own_figure(&hud.sections)),
        own_card
            .and_then(|c| c.silhouette)
            .is_some_and(|s| s.mirrored),
    );
}

/// One row of [`status_page`], `top` units down the page: its label and the
/// words at its right over it (`words`: label, right words, name, the
/// name's ink), the model's rectangle, the name, the eight sections in two
/// rows of four by [`DAMAGE_ROWS`] (a lost one red), and the armour and
/// structure overall; `NO SCAN` where the sections are not known.
#[allow(clippy::too_many_arguments)]
fn status_row(
    pen: &mut Pen<'_, '_>,
    unit: f32,
    top: f32,
    (label, right, name, ink): (&str, &str, &str, Colour),
    model: [f32; 4],
    shape: Option<&Silhouette>,
    sections: Option<&[SectionState; SECTIONS]>,
    figure: Option<&[SectionState; SECTIONS]>,
    mirrored: bool,
) {
    let at = |x: f32, y: f32| [x * unit, (top + y) * unit];
    let size = PAGE_HEAD * unit;
    page_words(pen, at(16.0, 22.0), size, label, LABEL, Align::Left);
    page_words(pen, at(496.0, 22.0), size, right, GREEN, Align::Right);
    page_model(pen, model.map(|v| v * unit), shape, figure);
    let (words, name_size) = fitted(pen, name, PAGE_NAME * unit, 20.0 * unit, 300.0 * unit);
    page_words(pen, at(196.0, 60.0), name_size, &words, ink, Align::Left);
    pen.line(at(196.0, 80.0), at(496.0, 80.0), 2.0 * unit, ink);
    let (Some(sections), Some(figure)) = (sections, figure) else {
        page_words(pen, at(346.0, 128.0), size, "NO SCAN", DIM, Align::Centre);
        return;
    };
    for (k, (tag, index)) in DAMAGE_ROWS.into_iter().enumerate() {
        let section = &figure[crate::mech_silhouette::named_by_side(index, mirrored)];
        let cell_ink = if section.destroyed {
            RED
        } else {
            armour_colour(section.armour.min(section.internal.max(section.armour)))
        };
        let [x, y] = at(196.0 + (k % 4) as f32 * 76.0, 92.0 + (k / 4) as f32 * 36.0);
        let [r, g, b, _] = cell_ink;
        pen.c.fill_rect(
            [x, y, x + 70.0 * unit, y + 30.0 * unit],
            3.0 * unit,
            [r, g, b, 70],
        );
        pen.c.stroke_rect(
            [x, y, x + 70.0 * unit, y + 30.0 * unit],
            1.5 * unit,
            3.0 * unit,
            cell_ink,
        );
        page_words(
            pen,
            [x + 35.0 * unit, y + 15.0 * unit],
            size * 0.8,
            tag,
            cell_ink,
            Align::Centre,
        );
    }
    let mean = |f: fn(&SectionState) -> f32| sections.iter().map(f).sum::<f32>() / SECTIONS as f32;
    let percent = |v: f32| (v.clamp(0.0, 1.0) * 100.0).round() as i32;
    let words = format!(
        "ARMOUR {}%   STRUCTURE {}%",
        percent(mean(|s| s.armour)),
        percent(mean(|s| s.internal))
    );
    page_words(
        pen,
        at(196.0, 176.0),
        size * 0.8,
        &words,
        LABEL,
        Align::Left,
    );
}

/// **What [`status_page`] draws from**: the target page's readings and the
/// damage page's.
pub(crate) fn status_page_key(
    key: &mut PageKey,
    hud: &HudState,
    target_card: Option<&Card<'_>>,
    own_card: Option<&Card<'_>>,
) {
    target_page_key(key, hud, target_card);
    damage_page_key(key, hud, own_card);
}

/// **The quiet pages' dimming** (the second board's tokens): every ink at
/// 0.40 on a quiet page, an amber, yellow or red value at 0.70 while its
/// condition holds, a fresh log line and a warning at full. Off on the
/// Active cockpit's pages, whatever they show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lit {
    Base,
    Alert,
    Full,
}

const QUIET_BASE: f32 = 0.40;
const QUIET_ALERT: f32 = 0.70;
/// How long a new log line stands at full, seconds.
const FRESH_SECONDS: f32 = 3.0;

/// `colour` as a page lights it: dimmed on a quiet page by `lit`.
fn lit(colour: Colour, dim: bool, lit: Lit) -> Colour {
    let k = match (dim, lit) {
        (false, _) | (true, Lit::Full) => 1.0,
        (true, Lit::Alert) => QUIET_ALERT,
        (true, Lit::Base) => QUIET_BASE,
    };
    [
        colour[0],
        colour[1],
        colour[2],
        (f32::from(colour[3]) * k).round() as u8,
    ]
}

/// **Which page a display shows among its pages**: `of` small squares at
/// the page's foot, the one it stands on filled (the second board's).
pub fn page_marks(canvas: &mut Canvas<'_>, at: usize, of: usize, dim: bool) {
    if of < 2 {
        return;
    }
    let unit = canvas.size.1 as f32 / PAGE_HEIGHT;
    let (w, h) = (canvas.size.0 as f32, canvas.size.1 as f32);
    canvas.enter(Panel::FLAT);
    let (side, gap) = (8.0 * unit, 5.0 * unit);
    let right = w - 16.0 * unit;
    let y = h - 14.0 * unit;
    for i in 0..of {
        let x = right - (of - i) as f32 * (side + gap) + gap;
        let r = [x, y - side / 2.0, x + side, y + side / 2.0];
        if i == at {
            canvas.fill_rect(r, unit, lit(GREEN, dim, Lit::Base));
        } else {
            canvas.stroke_rect(r, 1.5 * unit, unit, lit(DIM, dim, Lit::Base));
        }
    }
}

/// The mission's clock as the pages write it.
fn clock_words(seconds: i32) -> String {
    let s = seconds.max(0);
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// **The LOG page** (E6, the second board's quiet page, on the dash's left
/// in the Quiet cockpit): the combat log newest first, each line stamped
/// with the mission's time and coloured by its kind (a kill green, a
/// warning amber, a loss red), a fresh one at full with a mark at its left
/// for [`FRESH_SECONDS`]; NO ENTRIES while there are none; the clock over
/// the page. `dim` for the Quiet cockpit's dimming.
pub fn log_page(
    canvas: &mut Canvas<'_>,
    hud: &HudState,
    log: &[crate::combat_log::Entry],
    tick: i32,
    dim: bool,
) {
    use crate::combat_log::Kind;
    let (w, h) = (canvas.size.0 as f32, canvas.size.1 as f32);
    let unit = h / PAGE_HEIGHT;
    let mut pen = Pen {
        c: canvas,
        s: PAGE_S * unit,
    };
    pen.c.fill_rect([0.0, 0.0, w, h], 0.0, PAGE_OFF);
    let at = |x: f32, y: f32| [x * unit, y * unit];
    let size = PAGE_HEAD * unit;
    page_words(
        &mut pen,
        at(16.0, 26.0),
        size,
        "LOG",
        lit(LABEL, dim, Lit::Base),
        Align::Left,
    );
    let clock = clock_words(hud.mission_seconds);
    page_words(
        &mut pen,
        at(496.0, 26.0),
        size,
        &clock,
        lit(GREEN, dim, Lit::Base),
        Align::Right,
    );
    if log.is_empty() {
        page_words(
            &mut pen,
            at(256.0, 190.0),
            size,
            "NO ENTRIES",
            lit(DIM, dim, Lit::Base),
            Align::Centre,
        );
        return;
    }
    for (row, entry) in log.iter().take(10).enumerate() {
        let y = 66.0 + row as f32 * 29.0;
        let fresh = (tick - entry.tick) as f32 / TICKS_PER_SECOND < FRESH_SECONDS;
        let level = if fresh { Lit::Full } else { Lit::Base };
        let ink = match entry.kind {
            Kind::Kill => GREEN,
            Kind::Warning => AMBER,
            Kind::Loss => RED,
        };
        if fresh {
            pen.c
                .line(at(7.0, y - 10.0), at(7.0, y + 10.0), 3.0 * unit, ink);
        }
        let stamp = clock_words(entry.tick / TICKS_PER_SECOND as i32);
        page_words(
            &mut pen,
            at(16.0, y),
            size,
            &stamp,
            lit(LABEL, dim, level),
            Align::Left,
        );
        let (words, fit) = fitted(&pen, &entry.words, size, 18.0 * unit, 400.0 * unit);
        page_words(
            &mut pen,
            at(92.0, y),
            fit,
            &words,
            lit(ink, dim, level),
            Align::Left,
        );
    }
}

/// **What [`log_page`] draws from** (task B4), the dimming with the page's:
/// the clock, and each line it shows with whether it is fresh.
pub(crate) fn log_page_key(
    key: &mut PageKey,
    hud: &HudState,
    log: &[crate::combat_log::Entry],
    tick: i32,
) {
    key.i32(hud.mission_seconds).usize(log.len().min(10));
    for entry in log.iter().take(10) {
        let fresh = (tick - entry.tick) as f32 / TICKS_PER_SECOND < FRESH_SECONDS;
        key.i32(entry.tick)
            .debug(&entry.kind)
            .str(&entry.words)
            .bool(fresh);
    }
}

/// **The MISSION page** (E6, the second board's quiet page, on the dash's
/// centre in the Quiet cockpit): the clock, and the time left in amber
/// where the mission has a deadline; the PRIMARY and SECONDARY objectives,
/// each with its mark and its status; each nav point's bearing, distance
/// and the time to it at the present speed, dim once reached. `dim` for the
/// Quiet cockpit's dimming.
pub fn mission_page(canvas: &mut Canvas<'_>, hud: &HudState, dim: bool) {
    use mercs_render::hud::ObjectiveStatus::{Complete, Failed, InProgress, NotStarted, OutOfTime};
    let (w, h) = (canvas.size.0 as f32, canvas.size.1 as f32);
    let unit = h / PAGE_HEIGHT;
    let mut pen = Pen {
        c: canvas,
        s: PAGE_S * unit,
    };
    pen.c.fill_rect([0.0, 0.0, w, h], 0.0, PAGE_OFF);
    let at = |x: f32, y: f32| [x * unit, y * unit];
    let size = PAGE_HEAD * unit;
    page_words(
        &mut pen,
        at(16.0, 26.0),
        size,
        "MISSION",
        lit(LABEL, dim, Lit::Base),
        Align::Left,
    );
    let clock = clock_words(hud.mission_seconds);
    match hud.deadline_seconds {
        Some(deadline) => {
            let left = format!("LEFT {}", clock_words(deadline - hud.mission_seconds));
            let width = pen.c.atlas.width(size, &left);
            page_words(
                &mut pen,
                at(496.0, 26.0),
                size,
                &left,
                lit(AMBER, dim, Lit::Alert),
                Align::Right,
            );
            page_words(
                &mut pen,
                [496.0 * unit - width - 16.0 * unit, 26.0 * unit],
                size,
                &clock,
                lit(GREEN, dim, Lit::Base),
                Align::Right,
            );
        }
        None => page_words(
            &mut pen,
            at(496.0, 26.0),
            size,
            &clock,
            lit(GREEN, dim, Lit::Base),
            Align::Right,
        ),
    }
    let mut y = 60.0;
    for primary in [true, false] {
        let rows: Vec<_> = hud
            .objective_rows
            .iter()
            .flatten()
            .filter(|o| o.primary == primary)
            .collect();
        if rows.is_empty() {
            continue;
        }
        let head = if primary { "PRIMARY" } else { "SECONDARY" };
        page_words(
            &mut pen,
            at(16.0, y),
            20.0 * unit,
            head,
            lit(LABEL, dim, Lit::Base),
            Align::Left,
        );
        y += 26.0;
        for objective in rows.into_iter().take(3) {
            let (ink, word, level) = match objective.status {
                Complete => (GREEN, "COMPLETE", Lit::Base),
                Failed => (RED, "FAILED", Lit::Alert),
                OutOfTime => (AMBER, "OUT OF TIME", Lit::Alert),
                InProgress => (GREEN, "IN PROGRESS", Lit::Base),
                NotStarted => (DIM, "NOT STARTED", Lit::Base),
            };
            // Its mark: a box, ticked once done, crossed once lost.
            let (x0, y0, e) = (18.0 * unit, y * unit - 7.0 * unit, 14.0 * unit);
            let mark = lit(ink, dim, level);
            pen.c
                .stroke_rect([x0, y0, x0 + e, y0 + e], 1.5 * unit, 0.0, mark);
            match objective.status {
                Complete => {
                    pen.c.line(
                        [x0 + 3.0 * unit, y0 + 7.0 * unit],
                        [x0 + 6.0 * unit, y0 + 11.0 * unit],
                        2.0 * unit,
                        mark,
                    );
                    pen.c.line(
                        [x0 + 6.0 * unit, y0 + 11.0 * unit],
                        [x0 + 12.0 * unit, y0 + 3.0 * unit],
                        2.0 * unit,
                        mark,
                    );
                }
                Failed | OutOfTime => {
                    pen.c.line(
                        [x0 + 3.0 * unit, y0 + 3.0 * unit],
                        [x0 + 11.0 * unit, y0 + 11.0 * unit],
                        2.0 * unit,
                        mark,
                    );
                    pen.c.line(
                        [x0 + 11.0 * unit, y0 + 3.0 * unit],
                        [x0 + 3.0 * unit, y0 + 11.0 * unit],
                        2.0 * unit,
                        mark,
                    );
                }
                InProgress | NotStarted => {}
            }
            let status_width = pen.c.atlas.width(20.0 * unit, word);
            let room = (496.0 - 40.0) * unit - status_width - 12.0 * unit;
            let mut line = text_of(&objective.text);
            if let Some(progress) = identify_progress(objective) {
                line = format!("{line}  {progress}");
            }
            let (text, fit) = fitted(&pen, &line, 22.0 * unit, 18.0 * unit, room);
            let words = if objective.status == NotStarted {
                DIM
            } else {
                GREEN
            };
            page_words(
                &mut pen,
                at(40.0, y),
                fit,
                &text,
                lit(words, dim, Lit::Base),
                Align::Left,
            );
            page_words(
                &mut pen,
                at(496.0, y),
                20.0 * unit,
                word,
                lit(ink, dim, level),
                Align::Right,
            );
            y += 27.0;
        }
        y += 6.0;
    }
    let marks: Vec<_> = hud.nav_points.iter().flatten().collect();
    if marks.is_empty() {
        return;
    }
    let y0 = y.max(236.0);
    pen.line(
        at(16.0, y0 - 14.0),
        at(496.0, y0 - 14.0),
        1.5 * unit,
        lit(DIM, dim, Lit::Base),
    );
    for (words, x, align) in [
        ("NAV", 16.0, Align::Left),
        ("BRG", 316.0, Align::Right),
        ("DIST", 404.0, Align::Right),
        ("ETA", 496.0, Align::Right),
    ] {
        page_words(
            &mut pen,
            at(x, y0 + 4.0),
            20.0 * unit,
            words,
            lit(LABEL, dim, Lit::Base),
            align,
        );
    }
    let speed = (hud.speed_kph.abs() as f32) / 3.6;
    let room = ((360.0 - y0) / 27.0).floor().max(0.0) as usize;
    for (row, mark) in marks.into_iter().take(room).enumerate() {
        let y = y0 + 32.0 + row as f32 * 27.0;
        let ink = lit(if mark.reached { DIM } else { GREEN }, dim, Lit::Base);
        let c = at(24.0, y);
        let e = 6.0 * unit;
        for k in 0..4 {
            let corner = |k: usize| match k % 4 {
                0 => [c[0], c[1] - e],
                1 => [c[0] + e, c[1]],
                2 => [c[0], c[1] + e],
                _ => [c[0] - e, c[1]],
            };
            pen.c.line(corner(k), corner(k + 1), 1.5 * unit, ink);
        }
        let name = text_of(&mark.name).to_ascii_uppercase();
        let (name, fit) = fitted(&pen, &name, 22.0 * unit, 18.0 * unit, 220.0 * unit);
        page_words(&mut pen, at(40.0, y), fit, &name, ink, Align::Left);
        let bearing = bearing_of(hud, mark.east, mark.north)
            .rem_euclid(360.0)
            .floor() as i32;
        page_words(
            &mut pen,
            at(316.0, y),
            22.0 * unit,
            &format!("{bearing:03}"),
            ink,
            Align::Right,
        );
        let metres = mark.east.hypot(mark.north) / 100.0;
        let distance = if metres >= 1000.0 {
            format!("{:.1} KM", metres / 1000.0)
        } else {
            format!("{} M", metres.round() as i32)
        };
        page_words(
            &mut pen,
            at(404.0, y),
            22.0 * unit,
            &distance,
            ink,
            Align::Right,
        );
        let eta = if mark.reached {
            "REACHED".to_owned()
        } else if speed < 0.5 {
            "\u{2014}".to_owned()
        } else {
            let seconds = (metres / speed).round() as i32;
            format!("{}:{:02}", seconds / 60, seconds % 60)
        };
        page_words(&mut pen, at(496.0, y), 22.0 * unit, &eta, ink, Align::Right);
    }
}

/// **What [`mission_page`] draws from** (task B4), the dimming with the
/// page's: the clock and deadline, the objectives, the nav points with the
/// heading their bearings are read from and the speed their times are.
pub(crate) fn mission_page_key(key: &mut PageKey, hud: &HudState) {
    key.i32(hud.mission_seconds)
        .debug(&hud.deadline_seconds)
        .debug(&hud.objective_rows)
        .debug(&hud.nav_points);
    if hud.nav_points.iter().any(Option::is_some) {
        key.u32(u32::from(hud.radar_mode))
            .f32(hud.heading_degrees)
            .i32(hud.speed_kph);
    }
}

/// **The HEAT AND WEAPONS page** (E6, the second board's quiet page, on the
/// dash's right in the Quiet cockpit): the heat, which way it goes and how
/// fast a second, and what that means (the seconds to cool below 65 while
/// it falls above it, BELOW 65, SHUTDOWN and its countdown, OVERRIDE); then
/// each weapon's heat and damage a volley, its cycle and its rounds from
/// the game's weapon records (`figures`), a lost one DESTROYED. `dim` for
/// the Quiet cockpit's dimming.
pub fn heat_page(
    canvas: &mut Canvas<'_>,
    hud: &HudState,
    figures: &[WeaponFigures],
    tick: i32,
    dim: bool,
) {
    let (w, h) = (canvas.size.0 as f32, canvas.size.1 as f32);
    let unit = h / PAGE_HEIGHT;
    let seconds = tick as f32 / TICKS_PER_SECOND;
    let blink = blinking(seconds);
    let mut pen = Pen {
        c: canvas,
        s: PAGE_S * unit,
    };
    pen.c.fill_rect([0.0, 0.0, w, h], 0.0, PAGE_OFF);
    let at = |x: f32, y: f32| [x * unit, y * unit];
    let size = PAGE_HEAD * unit;
    page_words(
        &mut pen,
        at(16.0, 26.0),
        size,
        "HEAT AND WEAPONS",
        lit(LABEL, dim, Lit::Base),
        Align::Left,
    );
    let heat = hud.heat.max(0.0);
    let hot = heat >= HEAT_THRESHOLDS[1];
    let level = if hot { Lit::Alert } else { Lit::Base };
    let value = format!("{}", heat.floor() as i32);
    let big = 48.0 * unit;
    page_words(
        &mut pen,
        at(16.0, 76.0),
        big,
        &value,
        lit(heat_colour(heat), dim, level),
        Align::Left,
    );
    let across = pen.c.atlas.width(big, &value);
    let per_second = heat_rate(hud) * TICKS_PER_SECOND;
    let rate = format!("{:+.1} / S", per_second);
    let x = 16.0 * unit + across + 18.0 * unit;
    let rate_ink = if per_second > 0.05 { AMBER } else { GREEN };
    page_words(
        &mut pen,
        [x, 62.0 * unit],
        22.0 * unit,
        &rate,
        lit(rate_ink, dim, Lit::Base),
        Align::Left,
    );
    let (state, ink, state_lit) = match (hud.heat_warning, hud.shutdown_in_s) {
        (HeatWarning::Imminent, Some(left)) => (
            if blink {
                format!("SHUTDOWN {left:.1}")
            } else {
                String::new()
            },
            RED,
            Lit::Full,
        ),
        (HeatWarning::Overridden, _) => ("OVERRIDE".to_owned(), AMBER, Lit::Full),
        _ if heat > HEAT_THRESHOLDS[1] && per_second < -0.05 => (
            format!(
                "BELOW 65 IN {:.1} S",
                (heat - HEAT_THRESHOLDS[1]) / -per_second
            ),
            AMBER,
            Lit::Alert,
        ),
        _ if heat > HEAT_THRESHOLDS[1] => ("ABOVE 65".to_owned(), AMBER, Lit::Alert),
        _ => ("BELOW 65".to_owned(), GREEN, Lit::Base),
    };
    page_words(
        &mut pen,
        [x, 90.0 * unit],
        22.0 * unit,
        &state,
        lit(ink, dim, state_lit),
        Align::Left,
    );
    pen.line(
        at(16.0, 118.0),
        at(496.0, 118.0),
        1.5 * unit,
        lit(DIM, dim, Lit::Base),
    );
    let head = 20.0 * unit;
    for (words, x, align) in [
        ("WEAPON", 16.0, Align::Left),
        ("HEAT", 296.0, Align::Right),
        ("DMG", 356.0, Align::Right),
        ("CYC S", 428.0, Align::Right),
        ("AMMO", 496.0, Align::Right),
    ] {
        page_words(
            &mut pen,
            at(x, 138.0),
            head,
            words,
            lit(LABEL, dim, Lit::Base),
            align,
        );
    }
    let rows = table_rows(hud);
    let room = 8usize;
    let shown = if rows.len() > room {
        room - 1
    } else {
        rows.len()
    };
    let line = 22.0 * unit;
    for (row, weapon) in rows.iter().take(shown).enumerate() {
        let y = 166.0 + row as f32 * 26.0;
        let name = crate::cockpit_instruments::weapon_label(&weapon.name);
        if weapon.destroyed {
            page_words(
                &mut pen,
                at(16.0, y),
                line,
                &name,
                lit(RED, dim, Lit::Alert),
                Align::Left,
            );
            page_words(
                &mut pen,
                at(496.0, y),
                line,
                "DESTROYED",
                lit(RED, dim, Lit::Alert),
                Align::Right,
            );
            continue;
        }
        let ink = lit(GREEN, dim, Lit::Base);
        page_words(&mut pen, at(16.0, y), line, &name, ink, Align::Left);
        if let Some(f) = figures.iter().find(|f| f.slot == weapon.slot) {
            page_words(
                &mut pen,
                at(296.0, y),
                line,
                &format!("{:.1}", f.heat),
                ink,
                Align::Right,
            );
            page_words(
                &mut pen,
                at(356.0, y),
                line,
                &format!("{}", f.damage.round() as i32),
                ink,
                Align::Right,
            );
            page_words(
                &mut pen,
                at(428.0, y),
                line,
                &format!("{:.1}", f.cycle_s),
                ink,
                Align::Right,
            );
        }
        match weapon.rounds {
            Some(n) => {
                let ammo = if n == 0 {
                    lit(RED, dim, Lit::Alert)
                } else {
                    ink
                };
                page_words(
                    &mut pen,
                    at(496.0, y),
                    line,
                    &format!("{n}"),
                    ammo,
                    Align::Right,
                );
            }
            None => page_words(&mut pen, at(496.0, y), line, "\u{221e}", ink, Align::Right),
        }
    }
    if rows.len() > shown {
        let more = format!("+{} MORE", rows.len() - shown);
        page_words(
            &mut pen,
            at(16.0, 166.0 + shown as f32 * 26.0),
            line,
            &more,
            lit(LABEL, dim, Lit::Base),
            Align::Left,
        );
    }
}

/// **What [`heat_page`] draws from** (task B4), the dimming with the page's:
/// the heat, its rate, the warning with its blink and countdown, and each
/// weapon's row as the table reads it with the weapons' figures.
pub(crate) fn heat_page_key(
    key: &mut PageKey,
    hud: &HudState,
    figures: &[WeaponFigures],
    tick: i32,
) {
    key.f32(hud.heat)
        .f32(heat_rate(hud))
        .debug(&hud.heat_warning)
        .debug(&hud.shutdown_in_s)
        .bool(blinking(tick as f32 / TICKS_PER_SECOND))
        .debug(figures);
    for weapon in table_rows(hud) {
        key.bytes(&weapon.name)
            .bool(weapon.destroyed)
            .u32(u32::from(weapon.slot))
            .debug(&weapon.rounds);
    }
}

// ------------------------------------------------------------ the small displays

/// **The small displays' heights**, the first board's pixels: the centre
/// stack's 360 by 180, the keypad's scratchpad 360 by 110 and the digital
/// gauges' 360 by 240 (the cockpit's screen atlas holds them at exactly
/// these).
const STACK_HEIGHT: f32 = 180.0;
const PAD_HEIGHT: f32 = 110.0;
const GAUGE_HEIGHT: f32 = 240.0;
/// Their type: the stack's lines (the board's floor of 20 there), and a
/// gauge's value.
const SMALL_TEXT: f32 = 20.0;
const GAUGE_VALUE: f32 = 128.0;
/// **A gauge's pips**: twenty across its foot, the board's.
const GAUGE_PIPS: usize = 20;
const GAUGE_PIP_LEFT: f32 = 16.0;
const GAUGE_PIP_PITCH: f32 = 16.4;
const GAUGE_PIP_WIDTH: f32 = 13.0;
const GAUGE_PIP_TOP: f32 = 204.0;
const GAUGE_PIP_FOOT: f32 = 222.0;
/// The speed gauge's pips for reverse, left of its zero.
const GAUGE_REVERSE_PIPS: usize = 4;

/// **A small display's pen**, its page blacked out, and its unit: the
/// board's pixel on the canvas, the page `height` of them tall.
fn small_pen<'p, 'a>(canvas: &'p mut Canvas<'a>, height: f32) -> (Pen<'p, 'a>, f32) {
    let (w, h) = (canvas.size.0 as f32, canvas.size.1 as f32);
    let unit = h / height;
    canvas.fill_rect([0.0, 0.0, w, h], 0.0, PAGE_OFF);
    (
        Pen {
            c: canvas,
            s: PAGE_S * unit,
        },
        unit,
    )
}

/// **A lancemate's order as the stack writes it**, the first board's
/// words and colours; none for a lancemate with no order.
fn order_word(order: mercs_render::hud::LanceOrder) -> Option<(&'static str, Colour)> {
    use mercs_render::hud::LanceOrder;
    match order {
        LanceOrder::Formation => Some(("FORM", GREEN)),
        LanceOrder::Attack => Some(("ATTACK", RED)),
        LanceOrder::Defend => Some(("DEFEND", GREEN)),
        LanceOrder::Disengage => Some(("DISENG", AMBER)),
        LanceOrder::Shutdown => Some(("SHTDN", LABEL)),
        LanceOrder::None => None,
    }
}

/// **The centre stack: the lance** (E6, the first board's page): LANCE and
/// `F1  ORDER ALL` over a rule; a row for each lancemate, its bare F key
/// (the owner's: no `CTRL+`, so the board's columns close up behind it),
/// its designation (the HUD's lance list's,
/// `Mechs::lance`), its pilot or DESTROYED, its health in percent by band
/// and its order; the lancemates engaging at will named at the foot in
/// amber. No distances (the board's: no room at 20 pixels; the radar
/// carries them). NO LANCEMATES while the player flies alone. At the
/// canvas's size, the stack's 360 by 180; `dim` for the Quiet cockpit's
/// dimming.
pub fn stack_page(canvas: &mut Canvas<'_>, hud: &HudState, mechs: &Mechs<'_>, dim: bool) {
    let (mut pen, unit) = small_pen(canvas, STACK_HEIGHT);
    let at = |x: f32, y: f32| [x * unit, y * unit];
    let size = SMALL_TEXT * unit;
    let least = 14.0 * unit;
    let label = lit(LABEL, dim, Lit::Base);
    page_words(&mut pen, at(10.0, 18.0), size, "LANCE", label, Align::Left);
    page_words(
        &mut pen,
        at(350.0, 18.0),
        size,
        "F1  ORDER ALL",
        label,
        Align::Right,
    );
    pen.line(
        at(10.0, 34.0),
        at(350.0, 34.0),
        1.5 * unit,
        lit(DIM, dim, Lit::Base),
    );
    let mates: Vec<_> = hud.lance.iter().flatten().collect();
    if mates.is_empty() {
        page_words(
            &mut pen,
            at(180.0, 100.0),
            size,
            "NO LANCEMATES",
            lit(DIM, dim, Lit::Base),
            Align::Centre,
        );
        return;
    }
    let pilot_of = |mate: &mercs_render::hud::Lancemate| text_of(&mate.pilot).to_ascii_uppercase();
    let at_will: Vec<String> = mates
        .iter()
        .filter(|m| m.engage_at_will && !m.destroyed)
        .map(|m| pilot_of(m))
        .collect();
    // The board's pitch for three; a fourth closes them up over the foot's
    // line.
    let last = if at_will.is_empty() { 170.0 } else { 140.0 };
    let pitch = if mates.len() > 1 {
        ((last - 56.0) / (mates.len() - 1) as f32).min(38.0)
    } else {
        38.0
    };
    for (row, mate) in mates.iter().enumerate() {
        let y = 56.0 + row as f32 * pitch;
        let key = format!("F{}", mate.point);
        page_words(&mut pen, at(10.0, y), size, &key, label, Align::Left);
        let designation = mechs
            .lance
            .iter()
            .find(|(point, _)| *point == mate.point)
            .map_or_else(
                || text_of(&mate.chassis).to_ascii_uppercase(),
                |(_, label)| label.clone(),
            );
        let (designation, fit) = fitted(&pen, &designation, size, least, 66.0 * unit);
        let name_ink = if mate.destroyed { DIM } else { GREEN };
        page_words(
            &mut pen,
            at(44.0, y),
            fit,
            &designation,
            lit(name_ink, dim, Lit::Base),
            Align::Left,
        );
        let (pilot, ink, level) = if mate.destroyed {
            ("DESTROYED".to_owned(), RED, Lit::Alert)
        } else {
            (pilot_of(mate), GREEN, Lit::Base)
        };
        let (pilot, fit) = fitted(&pen, &pilot, size, least, 116.0 * unit);
        page_words(
            &mut pen,
            at(116.0, y),
            fit,
            &pilot,
            lit(ink, dim, level),
            Align::Left,
        );
        if mate.destroyed {
            page_words(
                &mut pen,
                at(278.0, y),
                size,
                "\u{2014}",
                lit(RED, dim, Lit::Alert),
                Align::Right,
            );
            continue;
        }
        let health = mate.health.clamp(0.0, 1.0);
        let band = armour_colour(health);
        let level = if band == GREEN { Lit::Base } else { Lit::Alert };
        page_words(
            &mut pen,
            at(278.0, y),
            size,
            &format!("{}%", (health * 100.0).round() as i32),
            lit(band, dim, level),
            Align::Right,
        );
        if let Some((word, ink)) = order_word(mate.order) {
            page_words(
                &mut pen,
                at(350.0, y),
                size,
                word,
                lit(ink, dim, Lit::Base),
                Align::Right,
            );
        }
    }
    if !at_will.is_empty() {
        let words = format!("EAW  {}", at_will.join(", "));
        let (words, fit) = fitted(&pen, &words, size, least, 340.0 * unit);
        page_words(
            &mut pen,
            at(10.0, 170.0),
            fit,
            &words,
            lit(AMBER, dim, Lit::Alert),
            Align::Left,
        );
    }
}

/// **What [`stack_page`] draws from** (task B4): the lance as the HUD has
/// it, each lancemate whole, and the lance list's labels.
pub(crate) fn stack_key(key: &mut PageKey, hud: &HudState, mechs: &Mechs<'_>, dim: bool) {
    key.bool(dim).debug(&hud.lance).debug(&mechs.lance);
}

/// **What [`scratchpad_page`] draws from** (task B4): the target as the pad
/// reads it, with its range in whole metres, what inspecting it found, and
/// its card.
pub(crate) fn scratchpad_key(
    key: &mut PageKey,
    hud: &HudState,
    card: Option<&Card<'_>>,
    dim: bool,
) {
    key.bool(dim);
    target_key(key, hud);
    key.debug(&hud.inspection).card(card);
}

/// **A target as the pages read it**: whether there is one (a destroyed one
/// none), its relation, kind, name, sections and whether it is identified,
/// and its range in the whole metres they write; not where it stands on
/// the frame, which moves every frame and which no page draws.
fn target_key(key: &mut PageKey, hud: &HudState) {
    match hud.target.as_ref().filter(|t| !t.destroyed) {
        Some(t) => {
            key.tag(1)
                .debug(&t.relation)
                .debug(&t.kind)
                .bytes(&t.name)
                .debug(&t.sections)
                .bool(t.identified)
                .debug(&target_metres(hud).map(|m| m.round() as i32));
        }
        None => {
            key.tag(0);
        }
    }
}

/// **The keypad's scratchpad: the target's inspection** (E6, the first
/// board's page): a rule across the top in the verdict's colour, the
/// target's designation and name with its range, and under them what
/// inspecting it has found (`HudState::inspection`, the game's own
/// inspection). Once the target is identified, an actor's pilot (PILOT,
/// the name its spawn authored and its rank, E7) or a static's
/// contents, green (CONTENTS UNKNOWN where none were authored, the game's
/// words; PILOT UNKNOWN for an actor); before, NOT SCANNED in amber, or OUT
/// OF RANGE in red for the two seconds the readout shows an inspection's
/// miss. A nav point its name, and REACHED or NAV POINT. NO TARGET under a
/// dim rule with none. At the canvas's size, the scratchpad's 360 by 110;
/// `dim` for the Quiet cockpit's dimming.
pub fn scratchpad_page(
    canvas: &mut Canvas<'_>,
    hud: &HudState,
    card: Option<&Card<'_>>,
    dim: bool,
) {
    let (mut pen, unit) = small_pen(canvas, PAD_HEIGHT);
    let at = |x: f32, y: f32| [x * unit, y * unit];
    let Some(target) = hud.target.as_ref().filter(|t| !t.destroyed) else {
        pen.line(
            at(12.0, 10.0),
            at(348.0, 10.0),
            2.0 * unit,
            lit(DIM, dim, Lit::Base),
        );
        page_words(
            &mut pen,
            at(180.0, 56.0),
            PAGE_NAME * unit,
            "NO TARGET",
            lit(LABEL, dim, Lit::Base),
            Align::Centre,
        );
        return;
    };
    let inspection = hud.inspection.as_ref();
    let (verdict, ink, warning, level) = pad_verdict(target, inspection, card.and_then(|c| c.rank));
    let ink = lit(ink, dim, level);
    pen.line(at(12.0, 10.0), at(348.0, 10.0), 2.5 * unit, ink);
    let name = match card {
        Some(card) => match &card.designation {
            Some(d) if d.contains('-') => format!("{d}  {}", card.name),
            _ => card.short_label(),
        },
        None => inspection.map_or_else(
            || target_name(target),
            |i| text_of(&i.name).to_ascii_uppercase(),
        ),
    };
    let size = PAGE_HEAD * unit;
    let mut room = 336.0 * unit;
    if let Some(metres) = target_metres(hud) {
        let range = format!("{} M", metres.round() as i32);
        room -= pen.c.atlas.width(size, &range) + 16.0 * unit;
        page_words(&mut pen, at(348.0, 36.0), size, &range, ink, Align::Right);
    }
    let (name, fit) = fitted(&pen, &name, size, 16.0 * unit, room);
    page_words(&mut pen, at(12.0, 36.0), fit, &name, ink, Align::Left);
    let big = if warning { PAGE_NAME } else { 26.0 };
    let (verdict, fit) = fitted(&pen, &verdict, big * unit, 18.0 * unit, 336.0 * unit);
    page_words(&mut pen, at(12.0, 80.0), fit, &verdict, ink, Align::Left);
}

/// **The scratchpad's verdict** on `target` from what inspecting it has
/// found: its words, its colour, whether it is one of the two warnings (set
/// larger, the board's) and how a quiet page lights it. An identified
/// actor's pilot carries its `rank` after it, the board's
/// (`PILOT  K. MARSH  ·  VETERAN`).
fn pad_verdict(
    target: &mercs_render::hud::TargetState,
    inspection: Option<&mercs_render::hud::Inspection>,
    rank: Option<Rank>,
) -> (String, Colour, bool, Lit) {
    let contents = inspection
        .map(|i| text_of(&i.contents).to_ascii_uppercase())
        .filter(|c| !c.is_empty());
    match target.kind {
        TargetKind::NavPoint if target.identified => {
            ("REACHED".to_owned(), GREEN, false, Lit::Base)
        }
        TargetKind::NavPoint => ("NAV POINT".to_owned(), GREEN, false, Lit::Base),
        _ if inspection.is_some_and(|i| i.out_of_range) && !target.identified => {
            ("OUT OF RANGE".to_owned(), RED, true, Lit::Alert)
        }
        _ if !target.identified => ("NOT SCANNED".to_owned(), AMBER, true, Lit::Alert),
        TargetKind::Actor => (
            format!(
                "PILOT  {}{}",
                contents.unwrap_or_else(|| "UNKNOWN".to_owned()),
                rank.map_or_else(String::new, |r| format!("  ·  {}", r.word()))
            ),
            GREEN,
            false,
            Lit::Base,
        ),
        TargetKind::Static => (
            contents.unwrap_or_else(|| "CONTENTS UNKNOWN".to_owned()),
            GREEN,
            false,
            Lit::Base,
        ),
    }
}

/// **A rank's five pips** (the first board's `rankPips`), from `at`, their
/// left and their middle, each 8 across on a pitch of 11 at the page's
/// `unit`: as many lit in `colour` as the rank has, the rest unlit.
fn rank_pips(pen: &mut Pen<'_, '_>, at: [f32; 2], unit: f32, rank: Rank, colour: Colour) {
    for i in 0..5 {
        let x = at[0] + i as f32 * 11.0 * unit;
        let r = [x, at[1] - 4.0 * unit, x + 8.0 * unit, at[1] + 4.0 * unit];
        let ink = if i < rank.pips() { colour } else { UNLIT };
        pen.c.fill_rect(r, unit, ink);
    }
}

/// **A gauge's pips** across its foot, the `i`th lit in `lit_ink(i)` or
/// unlit.
fn gauge_pips(
    pen: &mut Pen<'_, '_>,
    unit: f32,
    dim: bool,
    lit_ink: impl Fn(usize) -> Option<Colour>,
) {
    for i in 0..GAUGE_PIPS {
        let x = (GAUGE_PIP_LEFT + i as f32 * GAUGE_PIP_PITCH) * unit;
        let r = [
            x,
            GAUGE_PIP_TOP * unit,
            x + GAUGE_PIP_WIDTH * unit,
            GAUGE_PIP_FOOT * unit,
        ];
        let colour = match lit_ink(i) {
            Some(ink) if ink == GREEN => lit(ink, dim, Lit::Base),
            Some(ink) => lit(ink, dim, Lit::Alert),
            None => lit(UNLIT, dim, Lit::Base),
        };
        pen.c.fill_rect(r, unit, colour);
    }
}

/// **The heat gauge** (E6, the first board's digital gauge, in place of the
/// kit's seven segments): HEAT; the heat large in its band's colour, whole
/// as the HUD writes it, its trend's triangle beside it (up rising, down
/// falling, none steady: the HUD's rule); SHUTDOWN and its countdown
/// blinking while one is due, OVERRIDE once overridden (the console page's
/// pair); and the scale as twenty pips of five, each lit in its band's
/// colour to the heat. At the canvas's size, the gauge's 360 by 240; `dim`
/// for the Quiet cockpit's dimming.
pub fn heat_gauge_page(canvas: &mut Canvas<'_>, hud: &HudState, tick: i32, dim: bool) {
    let (mut pen, unit) = small_pen(canvas, GAUGE_HEIGHT);
    let at = |x: f32, y: f32| [x * unit, y * unit];
    let blink = blinking(tick as f32 / TICKS_PER_SECOND);
    page_words(
        &mut pen,
        at(16.0, 26.0),
        PAGE_HEAD * unit,
        "HEAT",
        lit(LABEL, dim, Lit::Base),
        Align::Left,
    );
    let heat = hud.heat.max(0.0);
    let level = if heat >= HEAT_THRESHOLDS[1] {
        Lit::Alert
    } else {
        Lit::Base
    };
    let ink = lit(heat_colour(heat), dim, level);
    let value = format!("{}", heat.floor() as i32);
    let (value, fit) = fitted(&pen, &value, GAUGE_VALUE * unit, 64.0 * unit, 234.0 * unit);
    page_words(&mut pen, at(250.0, 108.0), fit, &value, ink, Align::Right);
    if let Some(turn) = heat_trend(hud) {
        pen.triangle(at(290.0, 72.0), 14.0 * unit, turn, ink);
    }
    let warning = match hud.heat_warning {
        HeatWarning::Imminent => blink.then(|| {
            let words = hud
                .shutdown_in_s
                .map_or_else(|| "SHUTDOWN".to_owned(), |s| format!("SHUTDOWN {s:.1}"));
            (words, RED)
        }),
        HeatWarning::Overridden => Some(("OVERRIDE".to_owned(), AMBER)),
        _ => None,
    };
    if let Some((words, colour)) = warning {
        page_words(
            &mut pen,
            at(180.0, 172.0),
            28.0 * unit,
            &words,
            lit(colour, dim, Lit::Full),
            Align::Centre,
        );
    }
    gauge_pips(&mut pen, unit, dim, |i| {
        let from = i as f32 * HEAT_THRESHOLDS[3] / GAUGE_PIPS as f32;
        (heat > from).then(|| heat_colour(from))
    });
}

/// **What [`heat_gauge_page`] draws from** (task B4, the screens' cache;
/// `cockpit_instruments::PageKey`): the heat as it shows (whole, its band,
/// its colour, the pips it lights), its trend, the warning and, while one
/// blinks, the blink and the countdown. A reading added to the page goes
/// here too.
pub(crate) fn heat_gauge_key(key: &mut PageKey, hud: &HudState, tick: i32, dim: bool) {
    let blink = blinking(tick as f32 / TICKS_PER_SECOND);
    let heat = hud.heat.max(0.0);
    key.bool(dim)
        .i32(heat.floor() as i32)
        .bool(heat >= HEAT_THRESHOLDS[1])
        .colour(heat_colour(heat))
        .debug(&heat_trend(hud))
        .debug(&hud.heat_warning);
    for i in 0..GAUGE_PIPS {
        key.bool(heat > i as f32 * HEAT_THRESHOLDS[3] / GAUGE_PIPS as f32);
    }
    if hud.heat_warning == HeatWarning::Imminent {
        key.bool(blink);
        if blink {
            key.debug(&hud.shutdown_in_s);
        }
    }
}

/// **The speed gauge** (E6, the first board's digital gauge, in place of
/// the kit's seven segments): SPEED and KPH; the speed large, green ahead,
/// amber with `R` before it backing up; THROTTLE and its scale as twenty
/// pips, sixteen ahead of a mark at zero lit green to the throttle's share,
/// four behind it lit amber to reverse's. At the canvas's size, the gauge's
/// 360 by 240; `dim` for the Quiet cockpit's dimming.
pub fn speed_gauge_page(canvas: &mut Canvas<'_>, hud: &HudState, dim: bool) {
    let (mut pen, unit) = small_pen(canvas, GAUGE_HEIGHT);
    let at = |x: f32, y: f32| [x * unit, y * unit];
    let label = lit(LABEL, dim, Lit::Base);
    let head = PAGE_HEAD * unit;
    page_words(&mut pen, at(16.0, 26.0), head, "SPEED", label, Align::Left);
    page_words(&mut pen, at(344.0, 26.0), head, "KPH", label, Align::Right);
    let speed = hud.speed_kph.abs();
    let (value, ink, level) = if hud.reverse {
        (format!("R {speed}"), AMBER, Lit::Alert)
    } else {
        (format!("{speed}"), GREEN, Lit::Base)
    };
    let (value, fit) = fitted(&pen, &value, GAUGE_VALUE * unit, 64.0 * unit, 234.0 * unit);
    page_words(
        &mut pen,
        at(250.0, 108.0),
        fit,
        &value,
        lit(ink, dim, level),
        Align::Right,
    );
    page_words(
        &mut pen,
        at(16.0, 172.0),
        head,
        "THROTTLE",
        label,
        Align::Left,
    );
    let (lit_ahead, lit_back) = throttle_pips(hud);
    gauge_pips(&mut pen, unit, dim, |i| {
        if i >= GAUGE_REVERSE_PIPS {
            (i - GAUGE_REVERSE_PIPS < lit_ahead).then_some(GREEN)
        } else {
            (GAUGE_REVERSE_PIPS - 1 - i < lit_back).then_some(AMBER)
        }
    });
    let zero = (GAUGE_PIP_LEFT + GAUGE_REVERSE_PIPS as f32 * GAUGE_PIP_PITCH - 2.0) * unit;
    pen.c.line(
        [zero, 198.0 * unit],
        [zero, 228.0 * unit],
        2.0 * unit,
        label,
    );
}

/// The speed gauge's throttle pips lit: ahead of its zero, and behind it.
fn throttle_pips(hud: &HudState) -> (usize, usize) {
    let ahead = GAUGE_PIPS - GAUGE_REVERSE_PIPS;
    let throttle = hud.throttle.clamp(-1.0, 1.0);
    let lit_ahead = (throttle.max(0.0) * ahead as f32).round() as usize;
    let lit_back = (-throttle.min(0.0) * GAUGE_REVERSE_PIPS as f32).round() as usize;
    (lit_ahead, lit_back)
}

/// **What [`speed_gauge_page`] draws from** (task B4): the speed whole,
/// reverse, and the throttle's pips.
pub(crate) fn speed_gauge_key(key: &mut PageKey, hud: &HudState, dim: bool) {
    let (ahead, back) = throttle_pips(hud);
    key.bool(dim)
        .i32(hud.speed_kph.abs())
        .bool(hud.reverse)
        .usize(ahead)
        .usize(back);
}

/// **The radar over the rectangle `r`** of a page, the player at `centre`:
/// the HUD's radar's marks, its disc's rim become the page's edge; `N` just
/// inside the reach's ring; a contact under a bar's ground or past the
/// page pinned to `pins`, the clear field between the bars.
fn radar_field(
    pen: &mut Pen<'_, '_>,
    hud: &HudState,
    field: &Field,
    time: Time,
    ground: Option<&Ground>,
    detected: &[Option<i32>],
) {
    let legs = hud.torso_twist_degrees;
    let turned = torso_frame(hud);
    let hud = &turned;
    let s = pen.s;
    let (r, centre, pins, unit) = (field.r, field.centre, field.pins, field.unit);
    pen.c.enter(Panel::FLAT);
    let reach_px = PAGE_REACH * unit;
    let k = reach_px / (BOARD_RADAR * s);
    let pin = PAGE_PIN * unit;
    let inset = [r[0] + pin, r[1] + pin, r[2] - pin, r[3] - pin];
    pen.c.layer("field");
    pen.c.fill_rect(r, 0.0, DISC);
    // **The still ground ends here** (K8, `radar_map::canvas`): the page's
    // black and the field's ground stand from frame to frame, so the device
    // may keep them drawn.
    pen.c.hold_still();
    // The pulse's edge now, out to the page's farthest corner.
    let far = [[r[0], r[1]], [r[2], r[1]], [r[0], r[3]], [r[2], r[3]]]
        .iter()
        .map(|p| (p[0] - centre[0]).hypot(p[1] - centre[1]))
        .fold(0.0, f32::max)
        + PULSE_TRAIL * unit;
    let pulse = pulse_radius(time.seconds, far);
    pen.c.layer("map");
    if let Some(ground) = ground {
        ground_contours(pen, hud, field, ground, pulse, legs);
    }
    pen.c.layer("pulse");
    if let Some(edge) = pulse {
        // A soft ring: faint rings trailing inside a brighter edge, all
        // fading as it goes out.
        let fade = 1.0 - edge / far;
        let faded = |c: Colour, k: f32| [c[0], c[1], c[2], (f32::from(c[3]) * k).round() as u8];
        for i in 1..=PULSE_TRAIL_RINGS {
            let back = PULSE_TRAIL * unit * i as f32 / PULSE_TRAIL_RINGS as f32;
            if edge > back {
                let k = fade * (1.0 - i as f32 / (PULSE_TRAIL_RINGS as f32 + 1.0));
                pen.c.arc(
                    centre,
                    edge - back,
                    PULSE_TRAIL * unit / PULSE_TRAIL_RINGS as f32 + 1.0,
                    0.0,
                    std::f32::consts::TAU,
                    faded(PULSE_GLOW, k),
                );
            }
        }
        pen.c.arc(
            centre,
            edge,
            2.0 * s,
            0.0,
            std::f32::consts::TAU,
            faded(PULSE_EDGE, fade),
        );
    }
    pen.c.layer("frame");
    pen.c.stroke_rect(
        [
            r[0] + 2.0 * unit,
            r[1] + 2.0 * unit,
            r[2] - 2.0 * unit,
            r[3] - 2.0 * unit,
        ],
        1.5 * s,
        2.0 * unit,
        DIM,
    );
    pen.c.layer("rings");
    pen.ring(centre, reach_px * 0.5, 1.5 * s, DIM);
    pen.ring(centre, reach_px, 1.5 * s, LABEL);
    pen.c.layer("ticks");
    let north = hud.heading_degrees;
    for a in (0..360).step_by(30) {
        let angle = north + a as f32;
        pen.line(
            polar(centre, angle, reach_px - 8.0 * s),
            polar(centre, angle, reach_px),
            1.5 * s,
            DIM,
        );
    }
    pen.c.layer("cone");
    for side in [-1.0f32, 1.0] {
        let angle = -hud.torso_twist_degrees + side * CONE_HALF_ANGLE;
        let out = to_edge(centre, angle, inset);
        pen.line(
            polar(centre, angle, 10.0 * s * k),
            polar(centre, angle, out),
            1.5 * s,
            LABEL,
        );
    }
    // `N` just inside the reach's ring on north's bearing (the owner,
    // 2026-09-29), in view at every heading.
    pen.c.layer("north");
    let words = 24.0 * unit;
    let n_at = polar(centre, north, reach_px - 20.0 * unit);
    pen.text_centred(n_at, words, "N", LABEL);
    // The range across its pane is the radar's whole width, so its reach is
    // half: a contact at the reach stands on the reach's ring.
    pen.c.layer("contacts");
    let reach = (hud.radar_range / 2.0).max(1.0);
    let mut ordered: Vec<(usize, &Contact)> = hud
        .contacts
        .iter()
        .enumerate()
        .filter_map(|(i, c)| c.as_ref().map(|c| (i, c)))
        .collect();
    ordered.sort_by_key(|(_, c)| (c.is_target, c.kind == TargetKind::Actor));
    for (i, contact) in ordered {
        let d = [
            contact.east / reach * reach_px,
            -contact.north / reach * reach_px,
        ];
        // Where it stands between the bars' grounds; under one, or past
        // the page, pinned small at their edge.
        let (at, past) = pinned(centre, d, pins);
        let size = if past { 5.5 } else { 7.0 } * s * k;
        // **Its detection ring**, for a moment after it first came within
        // the reach: out from its mark, fading.
        let age = detected
            .get(i)
            .copied()
            .flatten()
            .map(|at| (time.tick - at) as f32 / TICKS_PER_SECOND);
        if let Some(age) = age.filter(|a| (0.0..DETECT_SECONDS).contains(a)) {
            let t = age / DETECT_SECONDS;
            let colour = relation_colour(contact.relation);
            let alpha = (f32::from(colour[3]) * (1.0 - t) * 0.8).round() as u8;
            pen.c.arc(
                at,
                size + t * DETECT_SPREAD * unit,
                1.5 * s,
                0.0,
                std::f32::consts::TAU,
                [colour[0], colour[1], colour[2], alpha],
            );
        }
        contact_mark(
            pen,
            contact,
            at,
            size,
            contact.facing_degrees,
            identify_of(hud, contact.id),
        );
    }
    pen.c.layer("nav");
    for mark in hud.nav_points.iter().flatten() {
        let d = [mark.east / reach * reach_px, -mark.north / reach * reach_px];
        let (at, _) = pinned(centre, d, pins);
        nav_mark(pen, mark, at, 6.0 * s * k);
    }
    pen.c.layer("legs");
    legs_mark(pen, centre, legs, 14.0 * s * k, reach_px * 0.85, LEGS_INK);
    pen.triangle(
        [centre[0], centre[1] + 2.0 * s * k],
        7.0 * s * k,
        legs,
        GREEN,
    );
    // The range at the top, on a ground so the field under it stays quiet.
    pen.c.layer("range");
    let metres = (hud.radar_range / 200.0).round() as i32;
    let range = format!("{metres} M");
    let base = r[1] + 30.0 * unit;
    let middle = (r[0] + r[2]) / 2.0;
    let across = pen.c.atlas.width(words, &range) / 2.0 + 8.0 * unit;
    let rise = pen.c.atlas.cap_height(words);
    pen.c.fill_rect(
        [
            middle - across,
            base - rise - 6.0 * unit,
            middle + across,
            base + 6.0 * unit,
        ],
        3.0 * unit,
        PAGE_DIM,
    );
    pen.text([middle, base], words, &range, LABEL, Align::Centre);
}

/// **The identification mark of the contact with handle `id`**, where it is
/// a thing an identification objective names (`HudState::identify_marks`).
fn identify_of(hud: &HudState, id: u16) -> Option<IdentifyMark> {
    hud.identify_marks
        .iter()
        .flatten()
        .find(|mark| mark.id == id)
        .copied()
}

/// **An identification objective's progress, in the list's words**: `2 OF 4`
/// while it is open (a settled one says its own word), none for any other.
fn identify_progress(objective: &mercs_render::hud::Objective) -> Option<String> {
    use mercs_render::hud::ObjectiveStatus::{InProgress, NotStarted};
    let count = objective.identify?;
    matches!(objective.status, InProgress | NotStarted)
        .then(|| format!("{} OF {}", count.done, count.total))
}

/// **A contact's mark**, the board's, flat at `at`: a Mech or vehicle a
/// triangle turned to `facing` (on the frame), a structure a square, a nav
/// point a diamond, in its relation's colour; the target bracketed by four
/// corner marks.
fn contact_mark(
    pen: &mut Pen<'_, '_>,
    contact: &Contact,
    at: [f32; 2],
    size: f32,
    facing: Option<f32>,
    identify: Option<IdentifyMark>,
) {
    let s = pen.s;
    let colour = relation_colour(contact.relation);
    // **A thing an identification objective names** wears a ring: amber
    // while it is still to identify (the colour of NOT SCANNED), dim once
    // it is (the colour of a nav point reached and an objective done).
    if let Some(mark) = identify {
        let ink = if mark.identified { DIM } else { AMBER };
        pen.ring(at, size * 1.55 + 2.0 * s, 1.5 * s, ink);
    }
    match contact.kind {
        TargetKind::Actor => {
            pen.triangle(at, size, facing.unwrap_or(0.0), colour);
        }
        TargetKind::Static => {
            let e = size * 0.7;
            pen.frame(
                [at[0] - e, at[1] - e, at[0] + e, at[1] + e],
                2.0 * s,
                colour,
            );
        }
        // A nav point as [`nav_mark`] draws one: yellow, doubled when held.
        TargetKind::NavPoint => {
            diamond(pen, at, size, 2.0 * s, YELLOW);
            if contact.is_target {
                diamond(pen, at, size + NAV_HELD_GAP * s, 2.0 * s, YELLOW);
            }
        }
    }
    if contact.is_target && contact.kind != TargetKind::NavPoint {
        let (r, l) = (size + 5.0 * s, 4.0 * s);
        for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let corner = [at[0] + a * r, at[1] + b * r];
            pen.line([corner[0], corner[1] - b * l], corner, 2.0 * s, colour);
            pen.line(corner, [corner[0] - a * l, corner[1]], 2.0 * s, colour);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instrument::GlyphAtlas;

    fn state(heat: f32) -> HudState {
        let mut hud = mercs_render::hud_cases::cases(1920, 1080)
            .into_iter()
            .next()
            .expect("a HUD case")
            .state;
        hud.heat = heat;
        hud.heat_rate = 0.0;
        hud.heat_warning = HeatWarning::None;
        hud
    }

    /// The instances one element records on a 1920 by 1080 frame.
    fn instances(element: impl Fn(&mut Pen<'_, '_>)) -> Vec<crate::instrument::Instance> {
        let mut atlas = GlyphAtlas::new();
        let mut canvas = Canvas::new((1920, 1080), &mut atlas);
        element(&mut Pen {
            c: &mut canvas,
            s: 1.0,
        });
        std::mem::take(&mut canvas.instances)
    }

    fn rects(instances: &[crate::instrument::Instance], colour: Colour) -> usize {
        instances
            .iter()
            .filter(|i| i.kind == crate::instrument::RECT && i.colour == colour)
            .count()
    }

    /// **The own Mech's figure shows structure lost behind whole armour** (the
    /// owner, 2026-12-23), in every section, front and rear, in the figure's
    /// own colours and steps; armour lost shows as it did; a section with both
    /// takes the worse. The numbers beside it are not touched, and the target's
    /// figure is not asked.
    #[test]
    fn the_own_figure_is_coloured_by_the_worse_of_armour_and_structure() {
        let whole = SectionState {
            armour: 1.0,
            internal: 1.0,
            front_armour: 40.0,
            front_built: 40.0,
            rear_armour: 10.0,
            rear_built: 10.0,
            ..SectionState::default()
        };
        let colour = |section: SectionState, index: usize, view: usize| {
            let mut sections = [whole; SECTIONS];
            sections[index] = section;
            armour_colour(section_share(&own_figure(&sections)[index], index, view))
        };
        for index in 0..SECTIONS {
            for view in [FRONT, REAR] {
                assert_eq!(colour(whole, index, view), GREEN, "{index}");
                for (internal, expected) in [(0.9, GREEN), (0.5, YELLOW), (0.1, RED)] {
                    let hurt = SectionState { internal, ..whole };
                    assert_eq!(colour(hurt, index, view), expected, "{index} {internal}");
                    // Armour worse still is the armour's.
                    let bare = SectionState {
                        armour: 0.0,
                        front_armour: 0.0,
                        rear_armour: 0.0,
                        ..hurt
                    };
                    assert_eq!(colour(bare, index, view), RED);
                }
                let worn = SectionState {
                    armour: 0.5,
                    front_armour: 20.0,
                    rear_armour: 5.0,
                    ..whole
                };
                assert_eq!(colour(worn, index, view), YELLOW, "armour as before");
            }
        }
    }

    /// **And the drawn HUD follows it**: a leg's structure alone changes what
    /// the own figure draws, and the same loss on the target changes nothing of
    /// the target's; the dash's DAMAGE and status pages are drawn again for it.
    #[test]
    fn a_leg_hurt_behind_its_armour_changes_the_figure() {
        let mut hurt = HudState::default();
        for section in &mut hurt.sections {
            *section = SectionState {
                armour: 1.0,
                internal: 1.0,
                ..SectionState::default()
            };
        }
        let whole = hurt;
        hurt.sections[6].internal = 0.4;
        let dolls = |hud: &HudState| doll_colours(&own_figure(&hud.sections));
        assert_ne!(dolls(&whole), dolls(&hurt));
        assert_eq!(dolls(&whole)[7], dolls(&hurt)[7], "the other leg as it was");
        // The target's figure reads its sections as they are.
        assert_eq!(doll_colours(&whole.sections), doll_colours(&hurt.sections));
        let key = |hud: &HudState| {
            let mut key = PageKey::new();
            damage_page_key(&mut key, hud, None);
            key
        };
        assert!(key(&whole) != key(&hurt), "the page is drawn again");
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_bars_light_by_their_scales() {
        // the_heat_bar_lights_by_the_scale
        // **The heat bar lights a pip a 28th of the scale**: none cold, all at
        // the shutdown, each in the band its middle stands in.
        {
            let lit = |level: f32, colour: Colour| {
                let hud = state(level);
                rects(
                    &instances(|pen| heat(pen, &hud, false, console_pose())),
                    colour,
                )
            };
            assert_eq!(lit(0.0, GREEN), 0, "the_heat_bar_lights_by_the_scale");
            assert_eq!(lit(50.0, GREEN), 14, "the_heat_bar_lights_by_the_scale");
            // At the top: 18 green (middles to 64.3), 4 amber (to 78.6), 6 red.
            assert_eq!(lit(100.0, GREEN), 18, "the_heat_bar_lights_by_the_scale");
            assert_eq!(lit(100.0, AMBER), 4, "the_heat_bar_lights_by_the_scale");
            assert_eq!(lit(100.0, RED), 6, "the_heat_bar_lights_by_the_scale");
        }
        // the_speed_bar_lights_by_the_top_speed
        // **The speed bar lights forward against the top speed and reverse at
        // half that scale**: 24 green at the top speed, 12 at half; four amber
        // backing up at half the top speed, two at a quarter.
        {
            let lit = |kph: i32, reverse: bool, colour: Colour| {
                let mut hud = state(0.0);
                hud.top_speed_kph = 64;
                hud.speed_kph = if reverse { -kph } else { kph };
                hud.reverse = reverse;
                rects(&instances(|pen| speed(pen, &hud, console_pose())), colour)
            };
            assert_eq!(
                lit(64, false, GREEN),
                24,
                "the_speed_bar_lights_by_the_top_speed"
            );
            assert_eq!(
                lit(32, false, GREEN),
                12,
                "the_speed_bar_lights_by_the_top_speed"
            );
            assert_eq!(
                lit(0, false, GREEN),
                0,
                "the_speed_bar_lights_by_the_top_speed"
            );
            assert_eq!(
                lit(32, true, AMBER),
                4,
                "the_speed_bar_lights_by_the_top_speed"
            );
            assert_eq!(
                lit(16, true, AMBER),
                2,
                "the_speed_bar_lights_by_the_top_speed"
            );
            assert_eq!(
                lit(16, true, GREEN),
                0,
                "the_speed_bar_lights_by_the_top_speed"
            );
        }
    }

    /// **A contact past the radar's reach stands on its rim**, at its
    /// bearing, and one inside where it is: ahead is up, the pilot's right is
    /// right.
    #[test]
    fn the_radar_places_contacts_and_pins_the_far_ones() {
        let mut hud = state(0.0);
        hud.contacts = [None; mercs_render::hud::CONTACTS];
        hud.radar_range = 200_000.0;
        hud.heading_degrees = 0.0;
        let contact = |east, north| {
            Some(Contact {
                east,
                north,
                relation: Relation::Enemy,
                is_target: false,
                kind: TargetKind::Actor,
                facing_degrees: Some(0.0),
                id: 0,
            })
        };
        hud.contacts[0] = contact(0.0, 50_000.0);
        hud.contacts[1] = contact(900_000.0, 0.0);
        let radar = Radar::of((1920, 1080), 1, 1.0, console_pose()).expect("the radar");
        let found = instances(|pen| radar_disc(pen, &hud, &radar, 0.0, None));
        let marks: Vec<[f32; 4]> = found
            .iter()
            .filter(|i| i.colour == RED)
            .map(|i| i.quad)
            .collect();
        let middle = |q: &[f32; 4]| [(q[0] + q[2]) / 2.0, (q[1] + q[3]) / 2.0];
        assert_eq!(marks.len(), 2, "two contacts");
        let (centre, inside) = (radar.centre, radar.r - 9.0 * radar.k);
        // A triangle's bounds stand a fifth of its size above its middle.
        let near = |found: [f32; 2], want: [f32; 2]| {
            (found[0] - want[0]).abs() < 3.0 && (found[1] - want[1]).abs() < 4.0
        };
        // Half the reach ahead: straight up the plane, half way in.
        let ahead = middle(&marks[0]);
        let want = radar.on_frame([centre[0], centre[1] - inside / 2.0]);
        assert!(near(ahead, want), "{ahead:?} against {want:?}");
        // Far to the right: on the rim, level with the middle.
        let right = middle(&marks[1]);
        let want = radar.on_frame([centre[0] + inside, centre[1]]);
        assert!(near(right, want), "{right:?} against {want:?}");
    }

    #[test]
    fn the_disc_turns_and_clips_the_ground_beneath_contacts() {
        use crate::topography::{Heights, tests::hill_and_building};
        let ground = Ground {
            heights: Heights::from_support(&hill_and_building()).unwrap().into(),
            at: [0.0, 12_000.0],
            forward: [0.0, -1.0],
        };
        let mut hud = state(0.0);
        hud.radar_range = 30_000.0;
        hud.torso_twist_degrees = 90.0;
        let radar = Radar::of((1920, 1080), 2, 1.0, console_pose()).unwrap();
        let draw = |terrain| instances(|pen| radar_disc(pen, &hud, &radar, 0.0, terrain));
        let bare = draw(None);
        let shown = draw(Some(&ground));
        let added = shown.len() - bare.len();
        assert!(added > 0);
        assert_eq!(shown[0].colour, DISC);
        let mut edge = 0.0f32;
        for line in &shown[1..=added] {
            assert!(matches!(line.colour, CONTOUR | CONTOUR_STRONG));
            for p in line.p[..4].chunks_exact(2) {
                let (x, y) = (p[0] - radar.centre[0], p[1] - radar.centre[1]);
                assert!(x > 0.0, "hill ahead rotates right with the contacts");
                edge = edge.max(x.hypot(y));
            }
        }
        assert!((edge - (radar.r - RIM_WIDTH * 0.5 - 0.6)).abs() < 0.01);
        for (a, b) in bare[1..].iter().zip(&shown[added + 1..]) {
            assert_eq!((a.p, a.colour), (b.p, b.colour));
        }
    }

    /// **The large radar stands between the bars**, the owner's rule and the
    /// reference's: its rim's top and bottom rows on the bars' top and
    /// bottom rows, and its widest clear of their inner edges.
    #[test]
    fn the_large_radar_meets_the_bars_rows() {
        let (size, s, pose) = ((1920u32, 1080u32), 1.0, console_pose());
        let radar = Radar::of(size, 2, s, pose).expect("the large radar");
        let x = 960.0 + BAR_INSET + BAR_WIDTH / 2.0;
        let (plane, foot) = console_plane(size, x, s, pose);
        let (k, height) = bar_stretch(&plane, x, foot, s, pose);
        let bar = plane.stretched(foot, k);
        let bar_top = apply(&bar.forward, [x, foot - height])[1];
        let bar_foot = apply(&bar.forward, [x, foot])[1];
        let outer = radar.r + RIM_WIDTH / 2.0;
        let (c, r) = (radar.centre, outer);
        let top = radar.on_frame([c[0], c[1] - r])[1];
        let bottom = radar.on_frame([c[0], c[1] + r])[1];
        assert!((top - bar_top).abs() < 0.5, "top {top} against {bar_top}");
        assert!(
            (bottom - bar_foot).abs() < 0.5,
            "foot {bottom} against {bar_foot}"
        );
        // Across its middle, the rim stands inside the bars' inner edges.
        let rim = radar.on_frame([c[0] + r, c[1]]);
        // The bar's inner edge at the rim's own height on the frame: the
        // two planes are stretched differently, so up the plane is not it.
        let v = apply(&bar.inverse, [rim[0], rim[1]])[1];
        let edge = apply(&bar.forward, [960.0 + BAR_INSET, v]);
        assert!(rim[0] < edge[0] - 8.0, "rim {rim:?} against {edge:?}");
        // Wider than it is tall, as the reference's.
        let left = radar.on_frame([c[0] - r, c[1]]);
        assert!(
            rim[0] - left[0] > bottom - top,
            "{rim:?} {left:?} {top} {bottom}"
        );
    }

    #[cfg(feature = "instruments")]
    /// **The console's states**, the board's: calm, a fight, the large
    /// radar, hot, stopped, flat out and backing up, each with its name and
    /// the tick it is drawn at.
    fn console_states() -> [(&'static str, HudState, i32); 7] {
        let contact = |east: f32, north: f32, relation, kind, facing, target| {
            Some(Contact {
                east,
                north,
                relation,
                is_target: target,
                kind,
                facing_degrees: facing,
                id: 0,
            })
        };
        let mut calm = state(20.0);
        calm.heat_rate = -0.01;
        calm.top_speed_kph = 64;
        calm.speed_kph = 45;
        calm.throttle = 0.7;
        calm.radar_mode = 1;
        calm.radar_range = 200_000.0;
        calm.heading_degrees = -312.0;
        calm.torso_twist_degrees = 0.0;
        calm.contacts = [None; mercs_render::hud::CONTACTS];
        calm.contacts[0] = contact(
            -8_000.0,
            -12_000.0,
            Relation::Friendly,
            TargetKind::Actor,
            Some(0.0),
            false,
        );
        calm.contacts[1] = contact(
            8_000.0,
            -12_000.0,
            Relation::Friendly,
            TargetKind::Actor,
            Some(0.0),
            false,
        );
        calm.contacts[2] = contact(
            0.0,
            -20_000.0,
            Relation::Friendly,
            TargetKind::Actor,
            Some(10.0),
            false,
        );
        calm.contacts[3] = contact(
            -60_000.0,
            30_000.0,
            Relation::Neutral,
            TargetKind::Static,
            None,
            false,
        );
        let mut fight = calm;
        fight.heat = 58.0;
        fight.heat_rate = 0.02;
        fight.speed_kph = 38;
        fight.throttle = 0.6;
        fight.torso_twist_degrees = -16.0;
        fight.contacts[4] = contact(
            30_000.0,
            42_000.0,
            Relation::Enemy,
            TargetKind::Actor,
            Some(160.0),
            true,
        );
        fight.contacts[5] = contact(
            -40_000.0,
            60_000.0,
            Relation::Enemy,
            TargetKind::Actor,
            Some(200.0),
            false,
        );
        fight.contacts[6] = contact(
            250_000.0,
            150_000.0,
            Relation::Enemy,
            TargetKind::Actor,
            Some(270.0),
            false,
        );
        let mut large = fight;
        large.radar_mode = 2;
        let mut hot = fight;
        hot.heat = 88.0;
        hot.heat_warning = HeatWarning::Imminent;
        hot.speed_kph = 30;
        let mut stopped = calm;
        stopped.speed_kph = 0;
        stopped.throttle = 0.0;
        let mut flat_out = calm;
        flat_out.speed_kph = 64;
        flat_out.throttle = 1.0;
        let mut backing = calm;
        backing.speed_kph = -14;
        backing.reverse = true;
        backing.throttle = 0.6;
        [
            ("CALM 45 KPH, HEAT 20 FALLING", calm, 0),
            ("FIGHT: TARGET, TWIST 16 RIGHT, HEAT 58 RISING", fight, 50),
            ("LARGE RADAR", large, 100),
            ("HOT: 88, SHUTDOWN DUE", hot, 20),
            ("STOPPED", stopped, 200),
            ("TOP SPEED", flat_out, 250),
            ("REVERSE 14", backing, 300),
        ]
    }

    /// **The HUD in each cockpit mode, with its indicator**: the Catapult's
    /// weapons and a lance in a fight, drawn by the CPU over a daylit grey
    /// with Active's placement and then Quiet's, each just switched to.
    /// Written to `MERCS_INSTRUMENT_OUT` as `active-hud.png` and
    /// `quiet-hud.png`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_cockpit_modes_review() {
        use mercs_render::hud::LanceOrder::{Attack, Formation};
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let (w, h) = (1920u32, 1080u32);
        let mut hud = with_lance(&[
            ("Centurion", "Vasquez", 0.92, Attack, false, false),
            ("JagerMech", "Okafor", 0.8, Attack, true, false),
            ("Firestarter", "Lindqvist", 0.96, Formation, false, false),
        ]);
        hud.weapons = catapult().weapons;
        hud.heat = 58.0;
        for (name, placement, mode) in [
            ("active-hud.png", Placement::ACTIVE, Mode::Active),
            ("quiet-hud.png", Placement::QUIET, Mode::Quiet),
        ] {
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new((w, h), &mut atlas);
            let cockpit = Cockpit {
                placement,
                indicator: Some(mode),
                boot: None,
            };
            draw_placed(&mut canvas, &hud, 0, &Mechs::default(), cockpit);
            let instances = std::mem::take(&mut canvas.instances);
            let panels = std::mem::take(&mut canvas.panels);
            let mut frame = vec![[128u8, 132, 126, 255]; (w * h) as usize];
            crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
            let png = mercs_render::png::encode_rgba(w, h, &frame);
            std::fs::write(std::path::PathBuf::from(out.clone()).join(name), png).expect("a PNG");
        }
    }

    #[cfg(feature = "instruments")]
    /// **The review's detections**: the first two contacts detected a
    /// third of a second before `tick`, so their rings show.
    fn review_detected(tick: i32) -> [Option<i32>; mercs_render::hud::CONTACTS] {
        let mut detected = [None; mercs_render::hud::CONTACTS];
        detected[4] = Some(tick - 60);
        detected[5] = Some(tick - 120);
        detected
    }

    #[cfg(feature = "instruments")]
    /// **A ground for the pages' review**: two hills and a ridge, pyramids of
    /// the support's own polygons, 60, 35 and 20 metres high, about a
    /// player at the origin facing `+z`.
    fn review_ground() -> Ground {
        use mercs_sim::movement::Vector3;
        let v = |x: f32, y: f32, z: f32| Vector3 { x, y, z };
        let pyramid = |cx: f32, cz: f32, ex: f32, ez: f32, h: f32| {
            let top = v(cx, h, cz);
            let c = [
                v(cx - ex, 0.0, cz - ez),
                v(cx + ex, 0.0, cz - ez),
                v(cx + ex, 0.0, cz + ez),
                v(cx - ex, 0.0, cz + ez),
            ];
            (0..4)
                .map(move |k| [c[k], c[(k + 1) % 4], top])
                .collect::<Vec<_>>()
        };
        let mut polygons = pyramid(-60_000.0, 50_000.0, 45_000.0, 40_000.0, 6_000.0);
        polygons.extend(pyramid(70_000.0, -30_000.0, 30_000.0, 35_000.0, 3_500.0));
        polygons.extend(pyramid(20_000.0, 110_000.0, 90_000.0, 15_000.0, 2_000.0));
        let support = mercs_sim::support::SupportSurface::new(Vec::new(), polygons);
        let heights = crate::topography::Heights::from_support(&support).expect("a grid");
        Ground {
            heights: std::sync::Arc::new(heights),
            at: [0.0, 0.0],
            forward: [0.0, 1.0],
        }
    }

    /// **The dash centre's page in the Active cockpit**, the console's
    /// states drawn flat on the display's 512 by 384 by the CPU over black,
    /// in a grid. Written to `MERCS_INSTRUMENT_OUT` as `console-page.png`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_console_pages_review() {
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let (w, h) = (512u32, 384u32);
        // The console's states on a chassis with jets, and three more: the
        // jets recharging in the air, and the radar zoomed in and out.
        let mut states: Vec<(&str, HudState, i32)> = console_states()
            .into_iter()
            .map(|(name, mut hud, tick)| {
                hud.jump_fuel = Some(1.0);
                (name, hud, tick)
            })
            .collect();
        let fight = states[1].1;
        let mut jumping = fight;
        jumping.jump_fuel = Some(0.4);
        jumping.altitude_m = 23.6;
        let mut closer = fight;
        closer.radar_range /= 2.0;
        let mut farther = fight;
        farther.radar_range *= 2.0;
        let mut no_jets = fight;
        no_jets.jump_fuel = None;
        let mut sinks = fight;
        sinks.heat_sinks_lost = 2;
        sinks.jump_fuel = Some(0.7);
        states.extend([
            ("JUMPING: 23 M UP, JETS AT 40%", jumping, 50),
            ("ZOOMED IN: 500 M", closer, 50),
            ("ZOOMED OUT: 2000 M", farther, 50),
            ("NO JETS", no_jets, 50),
            ("TWO HEAT SINKS LOST, JETS RECHARGING", sinks, 50),
        ]);
        let (label, gap, across) = (34u32, 16u32, 4u32);
        let down = (states.len() as u32).div_ceil(across);
        let (sw, sh) = (across * (w + gap), down * (h + label + gap));
        let mut sheet = vec![[16u8, 22, 20, 255]; (sw * sh) as usize];
        let mut labels = GlyphAtlas::new();
        for (k, (name, hud, _)) in states.iter().copied().enumerate() {
            // Each state a little further on, so the sheet shows the pulse
            // at every stage of its crossing.
            let tick = 30 + (k as f32 * 0.55 * 181.0) as i32;
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new((w, h), &mut atlas);
            console_page(
                &mut canvas,
                &hud,
                tick,
                Some(&review_ground()),
                &review_detected(tick),
                1.0,
            );
            let instances = std::mem::take(&mut canvas.instances);
            let panels = std::mem::take(&mut canvas.panels);
            let mut frame = vec![[0u8, 0, 0, 255]; (w * h) as usize];
            crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
            let (ox, oy) = (
                (k as u32 % across) * (w + gap),
                (k as u32 / across) * (h + label + gap),
            );
            for y in 0..h {
                for x in 0..w {
                    sheet[((oy + label + y) * sw + ox + x) as usize] = frame[(y * w + x) as usize];
                }
            }
            let mut text = Canvas::new((sw, sh), &mut labels);
            text.text(
                [ox as f32 + 4.0, oy as f32 + 24.0],
                18.0,
                name,
                [220, 220, 220, 255],
                Align::Left,
            );
            let found = std::mem::take(&mut text.instances);
            let found_panels = std::mem::take(&mut text.panels);
            crate::instrument::rasterise(&found, &labels.texels, &found_panels, &mut sheet, sw);
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(
            std::path::PathBuf::from(out.clone()).join("console-page.png"),
            png,
        )
        .expect("a PNG");
        // **The radar's centre, the middle against lower**: calm, the fight
        // and the jump, each at the page's middle and at 0.62 of the way
        // down, side by side.
        let downs = [PAGE_CENTRE_DOWN, 0.62];
        let rows = [0usize, 1, 7];
        let (sw, sh) = (
            downs.len() as u32 * (w + gap),
            rows.len() as u32 * (h + label + gap),
        );
        let mut sheet = vec![[16u8, 22, 20, 255]; (sw * sh) as usize];
        let mut labels = GlyphAtlas::new();
        for (row, &k) in rows.iter().enumerate() {
            let (name, hud, tick) = states[k];
            for (col, &down) in downs.iter().enumerate() {
                let mut atlas = GlyphAtlas::new();
                let mut canvas = Canvas::new((w, h), &mut atlas);
                console_page_at(
                    &mut canvas,
                    &hud,
                    tick,
                    down,
                    Some(&review_ground()),
                    &review_detected(tick),
                    1.0,
                );
                let instances = std::mem::take(&mut canvas.instances);
                let panels = std::mem::take(&mut canvas.panels);
                let mut frame = vec![[0u8, 0, 0, 255]; (w * h) as usize];
                crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
                let (ox, oy) = (col as u32 * (w + gap), row as u32 * (h + label + gap));
                for y in 0..h {
                    for x in 0..w {
                        sheet[((oy + label + y) * sw + ox + x) as usize] =
                            frame[(y * w + x) as usize];
                    }
                }
                let mut text = Canvas::new((sw, sh), &mut labels);
                let caption = format!("{name}  ({:.0}% DOWN)", down * 100.0);
                text.text(
                    [ox as f32 + 4.0, oy as f32 + 24.0],
                    18.0,
                    &caption,
                    [220, 220, 220, 255],
                    Align::Left,
                );
                let found = std::mem::take(&mut text.instances);
                let found_panels = std::mem::take(&mut text.panels);
                crate::instrument::rasterise(&found, &labels.texels, &found_panels, &mut sheet, sw);
            }
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(
            std::path::PathBuf::from(out).join("console-centre-compare.png"),
            png,
        )
        .expect("a PNG");
    }

    /// **The bottom row's review**: the speed bar, radar and heat bar in the
    /// board's states, each on a 1920 by 1080 frame drawn by the CPU over a
    /// daylit grey and cut round the row, stacked. Written to
    /// `MERCS_INSTRUMENT_OUT` as `bottom-row.png`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_bottom_rows_review() {
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let (w, h) = (1920u32, 1080u32);
        let rows = console_states();
        let calm = rows[0].1;
        let (cx0, cy0, cw, ch) = (w / 2 - 330, h - 330, 660u32, 330u32);
        let label = 34u32;
        let (sw, sh) = (cw, (ch + label) * rows.len() as u32);
        let mut sheet = vec![[16u8, 22, 20, 255]; (sw * sh) as usize];
        let mut labels = GlyphAtlas::new();
        for (k, (name, hud, tick)) in rows.into_iter().enumerate() {
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new((w, h), &mut atlas);
            draw(&mut canvas, &hud, tick, &Mechs::default());
            let instances = std::mem::take(&mut canvas.instances);
            let panels = std::mem::take(&mut canvas.panels);
            let mut frame = vec![[128u8, 132, 126, 255]; (w * h) as usize];
            crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
            let oy = k as u32 * (ch + label);
            for y in 0..ch {
                for x in 0..cw {
                    sheet[((oy + label + y) * sw + x) as usize] =
                        frame[((cy0 + y) * w + cx0 + x) as usize];
                }
            }
            let mut text = Canvas::new((sw, sh), &mut labels);
            text.text(
                [10.0, oy as f32 + 24.0],
                18.0,
                name,
                [220, 220, 220, 255],
                Align::Left,
            );
            let found = std::mem::take(&mut text.instances);
            let found_panels = std::mem::take(&mut text.panels);
            crate::instrument::rasterise(&found, &labels.texels, &found_panels, &mut sheet, sw);
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(
            std::path::PathBuf::from(out.clone()).join("bottom-row.png"),
            png,
        )
        .expect("a PNG");
        // **The calm frame whole, over nothing**, premultiplied, to lay over
        // the reference and measure against it.
        let mut atlas = GlyphAtlas::new();
        let mut canvas = Canvas::new((w, h), &mut atlas);
        draw(&mut canvas, &calm, 0, &Mechs::default());
        let instances = std::mem::take(&mut canvas.instances);
        let panels = std::mem::take(&mut canvas.panels);
        let mut frame = vec![[0u8; 4]; (w * h) as usize];
        crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
        let png = mercs_render::png::encode_rgba(w, h, &frame);
        std::fs::write(std::path::PathBuf::from(out).join("calm-frame.png"), png).expect("a PNG");
    }

    /// **The table's ground does not follow the selection** (the owner,
    /// 2026-09-30): the same with the top weapon selected as with the
    /// bottom, at the bottom right and at the top right.
    #[test]
    fn the_tables_ground_does_not_follow_the_selection() {
        let grounds = |selected: usize, top_right: bool| {
            let mut hud = catapult();
            for (i, weapon) in hud.weapons.iter_mut().enumerate() {
                weapon.selected = i == selected;
            }
            let place = if top_right {
                Table::TopRight
            } else {
                Table::BottomRight
            };
            instances(|pen| weapons(pen, &hud, place))
                .into_iter()
                .filter(|i| i.kind == crate::instrument::RECT && i.colour == PANEL_GROUND)
                .map(|i| i.quad)
                .collect::<Vec<_>>()
        };
        let rows = table_rows(&catapult()).len();
        assert!(rows > 1);
        for top_right in [false, true] {
            let (first, last) = (grounds(0, top_right), grounds(rows - 1, top_right));
            assert_eq!(first.len(), 1, "one ground");
            assert_eq!(first, last, "the ground moved with the selection");
        }
    }

    /// A Catapult's six weapons as the HUD carries them: laid out by the
    /// recovered columns, so not in the chassis's order.
    fn catapult() -> HudState {
        use mercs_render::hud::{WEAPON_SLOTS, WeaponPhase, WeaponState};
        let mut hud = state(20.0);
        hud.weapons = [WeaponState::default(); WEAPON_SLOTS];
        let name = |text: &str| {
            let mut bytes = [0u8; mercs_render::hud::WEAPON_NAME];
            bytes[..text.len()].copy_from_slice(text.as_bytes());
            bytes
        };
        // Chassis slots 0 and 1 the launchers, 2 to 5 the lasers; placed in
        // the HUD's array out of that order, as the columns place them.
        for (element, slot) in [(0usize, 2u8), (1, 0), (2, 4), (7, 3), (8, 1), (9, 5)] {
            let launcher = slot < 2;
            hud.weapons[element] = WeaponState {
                present: true,
                ready: true,
                selected: slot == 0,
                rounds: launcher.then_some(16),
                name: name(if launcher { "LRM15" } else { "MLAS" }),
                group: if launcher { 0 } else { 1 },
                phase: WeaponPhase::Ready,
                slot,
                band_m: [0.0, if launcher { 630.0 } else { 270.0 }],
                ..WeaponState::default()
            };
        }
        hud
    }

    /// **A weapon's range is its row's colour, and red once nothing would be
    /// left of its shot** (`RULE` 160): yellow from its listed range to
    /// there, and to any distance where no rule has it fall off.
    #[test]
    fn a_range_is_red_where_nothing_is_left_of_the_shot() {
        let mut weapon = catapult().weapons[0];
        assert_eq!(weapon.band_m, [0.0, 270.0]);
        weapon.nothing_m = 507.0;
        for (distance, ink) in [(200.0, GREEN), (300.0, YELLOW), (506.0, YELLOW)] {
            assert_eq!(range_ink(&weapon, Some(distance), ink), ink);
        }
        assert_eq!(range_ink(&weapon, Some(507.0), YELLOW), RED);
        assert_eq!(range_ink(&weapon, None, GREEN), GREEN);
        weapon.nothing_m = 0.0;
        assert_eq!(range_ink(&weapon, Some(2_000.0), YELLOW), YELLOW);
    }

    /// **The table lists the weapons in the chassis's order**, whatever
    /// order the recovered columns hold them in.
    #[test]
    fn the_weapons_table_keeps_the_chassiss_order() {
        let hud = catapult();
        let slots: Vec<u8> = table_rows(&hud).iter().map(|w| w.slot).collect();
        assert_eq!(slots, [0, 1, 2, 3, 4, 5]);
    }

    /// **The status column**: a lost weapon reads LOST whatever its cycle, a
    /// dry one EMPTY, and the rest by their phase.
    #[test]
    fn the_status_reads_lost_then_empty_then_the_cycle() {
        use mercs_render::hud::{WeaponPhase, WeaponState};
        let weapon = |destroyed, rounds, phase| WeaponState {
            present: true,
            destroyed,
            rounds,
            phase,
            recycle_left_s: 1.5,
            recycle_spent: 0.25,
            ..WeaponState::default()
        };
        let recycling = WeaponPhase::Recycling;
        assert_eq!(status_of(&weapon(true, Some(3), recycling)), Status::Lost);
        assert_eq!(status_of(&weapon(false, Some(0), recycling)), Status::Empty);
        assert_eq!(
            status_of(&weapon(false, None, recycling)),
            Status::Recycling {
                left: 1.5,
                spent: 0.25
            }
        );
        assert_eq!(
            status_of(&weapon(false, None, WeaponPhase::Firing)),
            Status::Firing
        );
        assert_eq!(
            status_of(&weapon(false, Some(5), WeaponPhase::Ready)),
            Status::Ready
        );
    }

    /// **The weapons table's review**: the board's three states, calm (all
    /// ready, the first launcher selected), a fight (a target at 420 m, past
    /// the lasers' 270, two lasers recycling), and hot (a launcher lost, the
    /// other dry), each on a 1920 by 1080 frame over a daylit grey, cut round
    /// the table. Written to `MERCS_INSTRUMENT_OUT` as `weapons.png`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_weapons_tables_review() {
        use mercs_render::hud::WeaponPhase;
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let (w, h) = (1920u32, 1080u32);
        let calm = catapult();
        let mut fight = catapult();
        let mut target = mercs_render::hud_cases::cases(1920, 1080)
            .into_iter()
            .find_map(|case| case.state.target)
            .expect("a HUD case with a target");
        target.distance_units = 42_000.0;
        target.destroyed = false;
        fight.target = Some(target);
        let recycle = |hud: &mut HudState, slot: u8, left: f32, spent: f32| {
            let weapon = hud
                .weapons
                .iter_mut()
                .find(|w| w.slot == slot)
                .expect("the slot");
            weapon.phase = WeaponPhase::Recycling;
            weapon.recycle_left_s = left;
            weapon.recycle_spent = spent;
        };
        recycle(&mut fight, 2, 1.8, 0.4);
        recycle(&mut fight, 3, 2.9, 0.05);
        let mut hot = fight;
        for weapon in hot.weapons.iter_mut().filter(|w| w.present) {
            weapon.selected = weapon.slot == 2;
            match weapon.slot {
                0 => weapon.destroyed = true,
                1 => weapon.rounds = Some(0),
                _ => {}
            }
        }
        recycle(&mut hot, 2, 0.0, 0.0);
        hot.weapons
            .iter_mut()
            .find(|w| w.slot == 2)
            .expect("slot 2")
            .phase = WeaponPhase::Ready;
        let states = [
            ("CALM", calm),
            ("FIGHT: TARGET AT 420 M", fight),
            ("HOT: LRM LOST, LRM DRY", hot),
        ];
        let (cx0, cy0, cw, ch) = (w - 560, h - 240, 560u32, 240u32);
        let label = 30u32;
        let (sw, sh) = (cw, (ch + label) * states.len() as u32);
        let mut sheet = vec![[16u8, 22, 20, 255]; (sw * sh) as usize];
        let mut labels = GlyphAtlas::new();
        for (k, (name, hud)) in states.into_iter().enumerate() {
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new((w, h), &mut atlas);
            weapons(
                &mut Pen {
                    c: &mut canvas,
                    s: 1.0,
                },
                &hud,
                Table::BottomRight,
            );
            let instances = std::mem::take(&mut canvas.instances);
            let panels = std::mem::take(&mut canvas.panels);
            let mut frame = vec![[128u8, 132, 126, 255]; (w * h) as usize];
            crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
            let oy = k as u32 * (ch + label);
            for y in 0..ch {
                for x in 0..cw {
                    sheet[((oy + label + y) * sw + x) as usize] =
                        frame[((cy0 + y) * w + cx0 + x) as usize];
                }
            }
            let mut text = Canvas::new((sw, sh), &mut labels);
            text.text(
                [10.0, oy as f32 + 22.0],
                18.0,
                name,
                [220, 220, 220, 255],
                Align::Left,
            );
            let found = std::mem::take(&mut text.instances);
            let found_panels = std::mem::take(&mut text.panels);
            crate::instrument::rasterise(&found, &labels.texels, &found_panels, &mut sheet, sw);
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(std::path::PathBuf::from(out).join("weapons.png"), png).expect("a PNG");
    }

    /// A target `metres` off, on the frame right of the middle.
    fn target_at(metres: f32) -> mercs_render::hud::TargetState {
        let mut target = mercs_render::hud_cases::cases(1920, 1080)
            .into_iter()
            .find_map(|case| case.state.target)
            .expect("a HUD case with a target");
        target.distance_units = metres * mercs_sim::audio::UNITS_PER_METRE;
        target.destroyed = false;
        target.screen = Some(mercs_render::hud::TargetScreen::OnScreen {
            x: 1150,
            y: 500,
            half: 40,
        });
        target
    }

    /// **The identification mark** (ADR 0250): a held target that is a thing
    /// of an identification objective says NOT SCANNED in amber, then
    /// IDENTIFIED in green, each with its objective's count; its contact
    /// wears an amber ring, a dim one once identified; the objective's line in
    /// the F12 list and on the cockpit's mission page carries `2 OF 4` while
    /// it is open and its own word once settled; and a HUD state with no
    /// marks (the lever off, or no such objective) draws what it drew before.
    #[test]
    fn a_thing_to_identify_wears_its_state_and_the_count() {
        use mercs_render::hud::{IdentifyCount, ObjectiveStatus};
        let drawn = |hud: &HudState, element: &dyn Fn(&mut Pen<'_, '_>, &HudState)| {
            instances(|pen| element(pen, hud))
        };
        let words = |instances: &[crate::instrument::Instance], colour| {
            instances.iter().filter(|i| i.colour == colour).count()
        };
        let mut plain = with_objectives(
            catapult(),
            &[("Identify the DropShips", true, ObjectiveStatus::InProgress)],
        );
        plain.target = Some(target_at(180.0));
        plain.contacts = [None; mercs_render::hud::CONTACTS];
        plain.contacts[0] = Some(Contact {
            east: 4_000.0,
            north: 9_000.0,
            relation: Relation::Enemy,
            is_target: false,
            kind: TargetKind::Static,
            facing_degrees: None,
            id: 1026,
        });
        let marked = |identified: bool| {
            let count = IdentifyCount {
                done: u8::from(identified) + 1,
                total: 4,
            };
            let mark = IdentifyMark {
                id: 1026,
                identified,
                count,
            };
            let mut hud = plain;
            hud.objective_rows[0].as_mut().unwrap().identify = Some(count);
            hud.identify_marks[0] = Some(mark);
            hud.identify_held = Some(mark);
            hud
        };
        let box_of = |hud: &HudState| drawn(hud, &|pen, hud| target_box(pen, hud, None));
        let ring_of = |hud: &HudState| {
            drawn(hud, &|pen, hud| {
                let c = hud.contacts[0].as_ref().unwrap();
                contact_mark(pen, c, [200.0, 200.0], 7.0, None, identify_of(hud, c.id));
            })
        };
        let list_of = |hud: &HudState| drawn(hud, &|pen, hud| objectives(pen, hud, None));
        let (open, done) = (marked(false), marked(true));
        // The target's tag: amber words to identify, green words after.
        let (none, to_do, found) = (box_of(&plain), box_of(&open), box_of(&done));
        assert!(words(&to_do, AMBER) > words(&none, AMBER), "NOT SCANNED");
        assert_eq!(words(&found, AMBER), words(&none, AMBER), "no amber after");
        assert!(words(&found, GREEN) > words(&none, GREEN), "IDENTIFIED");
        // The contact's ring: amber to identify, dim after, none unmarked.
        let (bare, ring, dim) = (ring_of(&plain), ring_of(&open), ring_of(&done));
        assert!(words(&ring, AMBER) > words(&bare, AMBER));
        assert!(words(&dim, DIM) > words(&bare, DIM));
        assert_eq!(words(&dim, AMBER), words(&bare, AMBER));
        // The list's line carries the count while the objective is open, and
        // leaves it to its own word once it is settled.
        assert!(list_of(&open).len() > list_of(&plain).len(), "2 OF 4");
        let settle = |mut hud: HudState| {
            hud.objective_rows[0].as_mut().unwrap().status = ObjectiveStatus::Complete;
            hud
        };
        assert_eq!(list_of(&settle(open)).len(), list_of(&settle(plain)).len());
    }

    /// A nav point named `text`, `north` units ahead, selected or not.
    fn nav_at(north: f32, text: &str, is_target: bool) -> mercs_render::hud::NavMark {
        let mut name = [0u8; mercs_render::hud::TARGET_NAME];
        name[..text.len()].copy_from_slice(text.as_bytes());
        mercs_render::hud::NavMark {
            east: 0.0,
            north,
            name,
            reached: false,
            is_target,
        }
    }

    /// The segments among `instances` that run along an axis, as a box's
    /// sides and corner marks do; a diamond's sides never do.
    fn upright_segments(instances: &[crate::instrument::Instance]) -> usize {
        instances
            .iter()
            .filter(|i| i.kind == crate::instrument::SEGMENT && i.colour != RIM)
            .filter(|i| {
                let (dx, dy) = ((i.p[2] - i.p[0]).abs(), (i.p[3] - i.p[1]).abs());
                dx < 0.01 || dy < 0.01
            })
            .count()
    }

    fn inked(instances: &[crate::instrument::Instance], colour: Colour) -> usize {
        instances.iter().filter(|i| i.colour == colour).count()
    }

    /// **A held nav point is a yellow diamond, not a red box** (the tester's
    /// ask and the owner's word, 19 December): the game gives a nav point
    /// no side, so it reached the target's box as an enemy and drew four red
    /// corners, the same as a hostile Mech. On the frame and off it, a nav
    /// point is marked in the HUD's yellow, in diamonds and no upright
    /// stroke, with no red at all; an enemy Mech beside it keeps its red
    /// corners and its red chevron.
    #[test]
    fn nav_marks_a_held_nav_point_is_a_yellow_diamond_not_a_red_box() {
        use mercs_render::hud::TargetScreen;
        let mut nav = catapult();
        let mut target = target_at(780.0);
        target.kind = TargetKind::NavPoint;
        target.relation = Relation::Enemy;
        target.sections = None;
        // Not reached yet: for a nav point the identified bit is reached.
        target.identified = false;
        target.name[..9].copy_from_slice(b"Nav Alpha");
        target.name[9] = 0;
        nav.target = Some(target);
        nav.contacts = [None; mercs_render::hud::CONTACTS];
        nav.nav_points = [None; mercs_render::hud::NAV_POINTS];
        nav.nav_points[0] = Some(nav_at(78_000.0, "Nav Alpha", true));
        let on = instances(|pen| target_box(pen, &nav, None));
        assert_eq!(inked(&on, RED), 0, "no red on a nav point's box");
        assert!(inked(&on, YELLOW) > 0, "the nav point's box is yellow");
        assert_eq!(upright_segments(&on), 0, "a diamond, not a box's corners");
        let mut away = nav;
        if let Some(t) = away.target.as_mut() {
            t.screen = Some(TargetScreen::OffScreen { x: 1900, y: 300 });
        }
        let off = instances(|pen| target_marker(pen, &away));
        assert_eq!(inked(&off, RED), 0, "no red chevron for a nav point");
        assert!(inked(&off, YELLOW) > 0, "a yellow chevron toward it");
        // The control: an enemy Mech keeps its red box and red chevron.
        let mut enemy = catapult();
        enemy.target = Some(target_at(780.0));
        // Its contact, which the chevron takes its bearing from.
        enemy.contacts[0] = Some(Contact {
            east: 40_000.0,
            north: 60_000.0,
            relation: Relation::Enemy,
            is_target: true,
            kind: TargetKind::Actor,
            facing_degrees: None,
            id: 1,
        });
        let mech = instances(|pen| target_box(pen, &enemy, None));
        assert!(inked(&mech, RED) > 0, "an enemy's box stays red");
        assert!(
            upright_segments(&mech) > 0,
            "an enemy's box keeps its corners"
        );
        if let Some(t) = enemy.target.as_mut() {
            t.screen = Some(TargetScreen::OffScreen { x: 1900, y: 300 });
        }
        let off = instances(|pen| target_marker(pen, &enemy));
        assert!(inked(&off, RED) > 0, "an enemy's chevron stays red");
    }

    /// **A nav point's mark is a yellow diamond with its letter**, on the
    /// compass, the radar and the map, selected or not; the selected one is
    /// doubled, never bracketed by a box's corners, and dims once reached.
    #[test]
    fn nav_marks_are_yellow_diamonds_and_the_selected_one_is_doubled() {
        let mark = |is_target: bool| {
            let mark = nav_at(30_000.0, "Nav Bravo", is_target);
            instances(move |pen| nav_mark(pen, &mark, [400.0, 300.0], 8.0))
        };
        let (plain, held) = (mark(false), mark(true));
        assert!(inked(&plain, YELLOW) > 0, "a yellow diamond and letter");
        assert_eq!(inked(&plain, GREEN), 0, "no green nav mark");
        assert_eq!(upright_segments(&plain), 0, "a diamond");
        let strokes = |i: &[crate::instrument::Instance]| {
            i.iter()
                .filter(|i| i.kind == crate::instrument::SEGMENT && i.colour == YELLOW)
                .count()
        };
        assert_eq!(
            strokes(&held),
            2 * strokes(&plain),
            "the selected one doubled"
        );
        assert_eq!(upright_segments(&held), 0, "no box's corners about it");
        assert_eq!(inked(&held, RED), 0);
        let mut reached = nav_at(30_000.0, "Nav Bravo", false);
        reached.reached = true;
        let dim = instances(move |pen| nav_mark(pen, &reached, [400.0, 300.0], 8.0));
        assert_eq!(inked(&dim, YELLOW), 0, "a reached one dims");
        assert!(inked(&dim, NAV_REACHED) > 0, "in the yellow's dim");
    }

    /// **The full-screen map marks the HUD's nav points where the map
    /// stands them** (the owner, 20 December): the HUD's own list in its
    /// order, one inside the frame at the recovered map's place for it (its
    /// range across the frame's width, north up, the player at the middle),
    /// one past the frame pinned inside it along its bearing, each in the
    /// HUD's yellow diamond, the held one doubled and a reached one dimmed.
    #[test]
    fn the_maps_nav_points_are_the_huds_where_the_map_stands_them() {
        let mut hud = HudState {
            radar_mode: 4,
            radar_range: 100_000.0,
            ..HudState::default()
        };
        let mut alpha = nav_at(20_000.0, "Nav Alpha", false);
        alpha.east = 10_000.0;
        let far = nav_at(900_000.0, "Nav Bravo", true);
        let mut home = nav_at(-10_000.0, "Dropship", false);
        home.east = -30_000.0;
        home.reached = true;
        hud.nav_points = [None; mercs_render::hud::NAV_POINTS];
        hud.nav_points[0] = Some(alpha);
        hud.nav_points[1] = Some(far);
        hud.nav_points[3] = Some(home);
        let places = map_nav_places(&hud, (1920, 1080));
        let listed: Vec<_> = hud.nav_points.iter().flatten().copied().collect();
        let marked: Vec<_> = places.iter().map(|(mark, ..)| *mark).collect();
        assert_eq!(marked, listed, "the HUD's list, in its order");
        // 1,920 pixels for 100,000 units: 0.0192 a unit, from (960, 540).
        let near =
            |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01;
        assert!(near(places[0].1, [1152.0, 156.0]), "{:?}", places[0]);
        assert!(!places[0].2);
        assert!(near(places[1].1, [960.0, MAP_NAV_PIN]), "{:?}", places[1]);
        assert!(places[1].2, "pinned inside the frame's top");
        assert!(near(places[2].1, [384.0, 732.0]), "{:?}", places[2]);
        let drawn = {
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new((1920, 1080), &mut atlas);
            map_nav_points(&mut canvas, &hud);
            std::mem::take(&mut canvas.instances)
        };
        let strokes = |colour: Colour| {
            drawn
                .iter()
                .filter(|i| i.kind == crate::instrument::SEGMENT && i.colour == colour)
                .count()
        };
        // Alpha's diamond, Bravo's two, the Dropship's dimmed one.
        assert_eq!(strokes(YELLOW), 3 * 4, "two diamonds and a doubled one");
        assert_eq!(strokes(NAV_REACHED), 4, "the reached one dimmed");
        assert_eq!(upright_segments(&drawn), 0, "diamonds, not boxes");
        assert_eq!(inked(&drawn, RED) + inked(&drawn, GREEN), 0);
        // None at all with no nav point.
        hud.nav_points = [None; mercs_render::hud::NAV_POINTS];
        assert!(map_nav_places(&hud, (1920, 1080)).is_empty());
    }

    /// **The map's nav points are the HUD's, on three scenes** with
    /// different counts of them (the owner, 20 December): each scene built
    /// as a flight is, its first nav point held, the map's marks
    /// ([`map_nav_places`] over the map's own HUD state) are the HUD's list
    /// over its radar, name for name, reached and held alike, each as far
    /// off; and the map composed as a flight composes it under the Enhanced
    /// HUD has the HUD's yellow at every mark not yet reached, where the
    /// same map under Classic has next to none (the control).
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_maps_nav_points_are_the_huds_on_three_scenes() {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(&path).expect("MW2.PRJ");
        let size = (1280u32, 720u32);
        let s = size.1 as f32 / 1080.0;
        let mut counts = Vec::new();
        for scene in MAP_NAV_SCENES {
            let sound = crate::audio::SoundHost::null(&bytes);
            let crate::MissionBuild { mut client, .. } =
                crate::build_mission(&bytes, &path, &[(*scene).to_owned()], None, None, sound)
                    .unwrap_or_else(|| panic!("{scene} builds"));
            assert!(client.hud_art.is_some(), "{scene}: the HUD's art");
            let (handle, ..) = crate::selftest_nav_point(&client.sim.runtime, 0)
                .unwrap_or_else(|| panic!("{scene}: a nav point"));
            client.sim.runtime.pilots[0].lock = Some(handle);
            let key = |m: &mercs_render::hud::NavMark| {
                (
                    text_of(&m.name),
                    m.reached,
                    m.is_target,
                    m.east.hypot(m.north),
                )
            };
            client.radar_mode = 1;
            let radar = client.hud_original();
            let listed: Vec<_> = radar.nav_points.iter().flatten().map(key).collect();
            client.radar_mode = 4;
            let map = client.hud_original();
            assert_eq!(map.radar_mode, 4);
            let places = map_nav_places(&map, size);
            let marked: Vec<_> = places.iter().map(|(m, ..)| key(m)).collect();
            assert_eq!(marked.len(), listed.len(), "{scene}: as many");
            for (m, l) in marked.iter().zip(&listed) {
                assert_eq!((&m.0, m.1, m.2), (&l.0, l.1, l.2), "{scene}");
                assert!((m.3 - l.3).abs() < 1.0, "{scene}: {m:?} against {l:?}");
            }
            assert_eq!(
                listed.iter().filter(|l| l.2).count(),
                1,
                "{scene}: the held one"
            );
            let compose = |client: &crate::Client, enhanced: bool| {
                set_enabled(enhanced);
                let mut frame = mercs_render::raster::Framebuffer::new(size.0, size.1);
                frame.clear(client.background);
                let mut device =
                    mercs_render::software::SoftwareDevice::new(&mut frame, &client.world.images);
                crate::compose_map(&mut device, size, client, &mut crate::Laps::new(None), None);
                drop(device);
                frame
            };
            let enhanced = compose(&client, true);
            let classic = compose(&client, false);
            // The HUD's yellow, as the rasteriser blends its rimmed strokes.
            let reach = ((MAP_NAV_SIZE + NAV_HELD_GAP) * s + 2.0).ceil() as i32;
            let yellow_about = |frame: &mercs_render::raster::Framebuffer, at: [f32; 2]| {
                let mut n = 0;
                for y in at[1] as i32 - reach..=at[1] as i32 + reach {
                    for x in at[0] as i32 - reach..=at[0] as i32 + reach {
                        if x < 0 || y < 0 || x >= size.0 as i32 || y >= size.1 as i32 {
                            continue;
                        }
                        let p = frame.colour[(y as u32 * size.0 + x as u32) as usize];
                        let near = |a: u8, b: u8| a.abs_diff(b) <= 24;
                        if near(p[0], YELLOW[0]) && near(p[1], YELLOW[1]) && p[2] <= 90 {
                            n += 1;
                        }
                    }
                }
                n
            };
            for (mark, at, pinned) in &places {
                let (on, off) = (yellow_about(&enhanced, *at), yellow_about(&classic, *at));
                println!(
                    "{scene}: {} at ({:.0}, {:.0}){}{}, {} m off: {on} yellow pixels under Enhanced, {off} under Classic",
                    text_of(&mark.name),
                    at[0],
                    at[1],
                    if *pinned { " pinned" } else { "" },
                    if mark.is_target { " held" } else { "" },
                    (mark.east.hypot(mark.north) / 100.0).round()
                );
                if !mark.reached {
                    assert!(on >= 12, "{scene}: {mark:?} drawn at {at:?}");
                    assert!(off < on / 2, "{scene}: the control at {at:?}");
                }
            }
            counts.push(places.len());
        }
        println!("nav points on the map: {MAP_NAV_SCENES:?} {counts:?}");
        let mut distinct = counts.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), counts.len(), "three counts: {counts:?}");
    }

    /// The scenes [`the_maps_nav_points_are_the_huds_on_three_scenes`] flies.
    const MAP_NAV_SCENES: &[&str] = &["sig2scn1", "bet1scn1", "rev1scn1"];

    fn recycling(hud: &mut HudState, slot: u8, left: f32, spent: f32) {
        let weapon = hud
            .weapons
            .iter_mut()
            .find(|w| w.slot == slot)
            .expect("the slot");
        weapon.phase = mercs_render::hud::WeaponPhase::Recycling;
        weapon.recycle_left_s = left;
        weapon.recycle_spent = spent;
    }

    /// **A weapon in several groups, or in none** (tester feedback item 29,
    /// `RULE` 142): with the sets told, the first launcher in groups 1 and 3
    /// is a member of both lines and the second, in none, of neither; with
    /// none told, each weapon is in its one group, as before.
    #[test]
    fn the_groups_read_each_weapon_s_set_under_rule_142() {
        let mut hud = catapult();
        let before = groups_of(&hud);
        let mut sets = [0u8; mercs_render::hud::WEAPON_SLOTS];
        for weapon in hud.weapons.iter().filter(|w| w.present) {
            sets[usize::from(weapon.slot)] = 1 << weapon.group.min(GROUPS - 1);
        }
        hud.weapon_groups = Some(sets);
        assert_eq!(
            groups_of(&hud),
            before,
            "each weapon's one group: as before"
        );
        sets[0] = 0b101;
        sets[1] = 0;
        hud.weapon_groups = Some(sets);
        hud.group_cell = Some((0, 2));
        let lines = groups_of(&hud);
        let line = |group: u8| lines.iter().find(|l| l.group == group).expect("the line");
        assert_eq!(line(1).name, "LRM 15", "group 1: the first launcher alone");
        assert_eq!(line(3).name, "LRM 15", "group 3: the same launcher");
        let first = hud
            .weapons
            .iter()
            .find(|w| w.present && w.slot == 0)
            .unwrap();
        let second = hud
            .weapons
            .iter()
            .find(|w| w.present && w.slot == 1)
            .unwrap();
        assert!(in_group(&hud, first, 0) && in_group(&hud, first, 2));
        assert!((0..5).all(|g| !in_group(&hud, second, g)), "in none");
    }

    /// **The groups' lines**: the launchers ready, two of the four lasers
    /// recycling and all four past their band at 420 m; then both launchers
    /// out, one lost and one dry, and the lasers all recycling.
    #[test]
    fn the_groups_read_by_their_live_weapons() {
        let mut hud = catapult();
        hud.target = Some(target_at(420.0));
        recycling(&mut hud, 2, 1.8, 0.4);
        recycling(&mut hud, 3, 2.9, 0.05);
        let lines = groups_of(&hud);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].group, lines[0].status.as_str()), (1, "RDY"));
        assert_eq!(lines[0].name, "LRM 15 \u{d7}2");
        assert_eq!(lines[0].name_colour, GREEN);
        assert_eq!((lines[1].group, lines[1].status.as_str()), (2, "RDY 2/4"));
        assert_eq!(lines[1].name_colour, YELLOW);
        for weapon in hud.weapons.iter_mut().filter(|w| w.present) {
            match weapon.slot {
                0 => weapon.destroyed = true,
                1 => weapon.rounds = Some(0),
                _ => {}
            }
        }
        recycling(&mut hud, 4, 0.7, 0.8);
        recycling(&mut hud, 5, 3.3, 0.0);
        let lines = groups_of(&hud);
        assert_eq!(
            (lines[0].status.as_str(), lines[0].name_colour),
            ("EMPTY", RED)
        );
        assert_eq!(
            (lines[1].status.as_str(), lines[1].status_colour),
            ("0.7", AMBER)
        );
    }

    /// **The centre's review**: the board's states, calm with no target, a
    /// target in a laser's band, a lock at 60% of its dwell, the lock made,
    /// the lock-on flourish closing, and hot with the shutdown counting down
    /// and the launchers out; each on a 1920 by 1080 frame over a daylit
    /// grey, cut round the centre. Written to `MERCS_INSTRUMENT_OUT` as
    /// `centre.png`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_centres_review() {
        use mercs_render::hud::{LockOn, LockOnRing, ReticleKind};
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let (w, h) = (1920u32, 1080u32);
        let mut calm = catapult();
        calm.speed_kph = 45;
        calm.heat = 20.0;
        calm.heat_rate = -0.01;
        calm.reticle = Some((960, 540));
        calm.reticle_kind = ReticleKind::Plain;
        calm.target = None;
        let mut in_range = calm;
        in_range.target = Some(target_at(240.0));
        in_range.reticle_kind = ReticleKind::Target;
        let mut locking = calm;
        locking.target = Some(target_at(420.0));
        locking.reticle_kind = ReticleKind::PartialLock;
        locking.lock_progress = 0.6;
        recycling(&mut locking, 2, 1.8, 0.4);
        recycling(&mut locking, 3, 2.9, 0.05);
        let mut locked = locking;
        locked.reticle_kind = ReticleKind::GroupLock;
        locked.lock_progress = 1.0;
        let mut closing = locked;
        closing.lock_on = LockOn {
            rings: [
                Some(LockOnRing {
                    centre: (1150, 500),
                    half: (160, 120),
                    angle: 30.0,
                }),
                Some(LockOnRing {
                    centre: (1120, 510),
                    half: (240, 180),
                    angle: 15.0,
                }),
                Some(LockOnRing {
                    centre: (1080, 520),
                    half: (330, 250),
                    angle: 60.0,
                }),
            ],
        };
        let mut hot = locked;
        hot.heat = 88.0;
        hot.heat_rate = 0.02;
        hot.heat_warning = HeatWarning::Imminent;
        hot.shutdown_in_s = Some(3.6);
        hot.speed_kph = 30;
        for weapon in hot.weapons.iter_mut().filter(|w| w.present) {
            match weapon.slot {
                0 => weapon.destroyed = true,
                1 => weapon.rounds = Some(0),
                _ => {}
            }
        }
        let states = [
            ("CALM, NO TARGET", calm),
            ("A LASER IN RANGE AT 240 M", in_range),
            ("LOCKING, 60% OF THE DWELL", locking),
            ("MISSILE LOCK", locked),
            ("THE LOCK-ON FLOURISH CLOSING", closing),
            ("HOT: SHUTDOWN IN 3.6, THE LAUNCHERS OUT", hot),
        ];
        let (cx0, cy0, cw, ch) = (470u32, 262u32, 940u32, 500u32);
        let label = 30u32;
        let (sw, sh) = (cw * 2, (ch + label) * 3);
        let mut sheet = vec![[16u8, 22, 20, 255]; (sw * sh) as usize];
        let mut labels = GlyphAtlas::new();
        for (k, (name, hud)) in states.into_iter().enumerate() {
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new((w, h), &mut atlas);
            centre(
                &mut Pen {
                    c: &mut canvas,
                    s: 1.0,
                },
                &hud,
                true,
                None,
            );
            let instances = std::mem::take(&mut canvas.instances);
            let panels = std::mem::take(&mut canvas.panels);
            let mut frame = vec![[128u8, 132, 126, 255]; (w * h) as usize];
            crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
            let (ox, oy) = ((k as u32 % 2) * cw, (k as u32 / 2) * (ch + label));
            for y in 0..ch {
                for x in 0..cw {
                    sheet[((oy + label + y) * sw + ox + x) as usize] =
                        frame[((cy0 + y) * w + cx0 + x) as usize];
                }
            }
            let mut text = Canvas::new((sw, sh), &mut labels);
            text.text(
                [ox as f32 + 10.0, oy as f32 + 22.0],
                18.0,
                name,
                [220, 220, 220, 255],
                Align::Left,
            );
            let found = std::mem::take(&mut text.instances);
            let found_panels = std::mem::take(&mut text.panels);
            crate::instrument::rasterise(&found, &labels.texels, &found_panels, &mut sheet, sw);
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(std::path::PathBuf::from(out).join("centre.png"), png).expect("a PNG");
    }

    /// A point `metres` off at `bearing` degrees clockwise from the legs'
    /// ahead, in the legs' frame (`east`, `north`, world units).
    fn legs_point(bearing: f32, metres: f32) -> (f32, f32) {
        let units = metres * mercs_sim::audio::UNITS_PER_METRE;
        let (sin, cos) = bearing.to_radians().sin_cos();
        (sin * units, cos * units)
    }

    /// **The warnings round the crosshair turn with the torso**: a lock
    /// dead ahead of the legs reads dead ahead with the torso square, and
    /// off to the side by the twist with it turned.
    #[test]
    fn the_warnings_turn_with_the_torso() {
        let mut hud = catapult();
        let (east, north) = legs_point(0.0, 300.0);
        assert!(torso_bearing(&hud, east, north).abs() < 1e-3);
        hud.torso_twist_degrees = 30.0;
        let turned = torso_bearing(&hud, east, north);
        assert!((turned.abs() - 30.0).abs() < 1e-3, "{turned}");
        let (east, north) = legs_point(90.0, 300.0);
        hud.torso_twist_degrees = 0.0;
        assert!((torso_bearing(&hud, east, north) - 90.0).abs() < 1e-3);
    }

    /// **The start-up's review** (E9): the HUD at the board's six moments
    /// of a 6.0 s cold start (under the fade, "Reactor", "Sensors", "and
    /// Weapons", the hold, just after running), in Active over Quiet, each a
    /// 1920 by 1080 frame over a daylit grey at half size. Written to
    /// `MERCS_INSTRUMENT_OUT` as `start-up.png`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_start_up_review() {
        use mercs_render::hud::ReticleKind;
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let (w, h) = (1920u32, 1080u32);
        let mut hud = catapult();
        hud.speed_kph = 0;
        hud.heat = 0.0;
        hud.reticle = Some((960, 540));
        hud.reticle_kind = ReticleKind::Plain;
        hud.target = None;
        let moments = [0.45f32, 1.3, 2.05, 3.35, 5.5, 6.1];
        let (cw, ch, label) = (w / 2, h / 2, 30u32);
        let (sw, sh) = (cw * 6, (ch + label) * 2);
        let mut sheet = vec![[16u8, 22, 20, 255]; (sw * sh) as usize];
        let mut labels = GlyphAtlas::new();
        for (row, mode) in [Mode::Active, Mode::Quiet].into_iter().enumerate() {
            for (k, t) in moments.into_iter().enumerate() {
                let mut atlas = GlyphAtlas::new();
                let mut canvas = Canvas::new((w, h), &mut atlas);
                let cockpit = Cockpit {
                    placement: Placement::of(mode, true),
                    indicator: None,
                    boot: Some(crate::boot::start_up(
                        t,
                        6.0,
                        mode == Mode::Quiet,
                        false,
                        false,
                    )),
                };
                draw_placed(
                    &mut canvas,
                    &hud,
                    (t * 181.0) as i32,
                    &Mechs::default(),
                    cockpit,
                );
                let instances = std::mem::take(&mut canvas.instances);
                let panels = std::mem::take(&mut canvas.panels);
                let mut frame = vec![[128u8, 132, 126, 255]; (w * h) as usize];
                crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
                let (ox, oy) = (k as u32 * cw, row as u32 * (ch + label));
                for y in 0..ch {
                    for x in 0..cw {
                        sheet[((oy + label + y) * sw + ox + x) as usize] =
                            frame[((y * 2) * w + x * 2) as usize];
                    }
                }
                let mut text = Canvas::new((sw, sh), &mut labels);
                text.text(
                    [ox as f32 + 10.0, oy as f32 + 22.0],
                    18.0,
                    &format!("{} · {t:.2} S", mode.word()),
                    [220, 220, 220, 255],
                    Align::Left,
                );
                let found = std::mem::take(&mut text.instances);
                let found_panels = std::mem::take(&mut text.panels);
                crate::instrument::rasterise(&found, &labels.texels, &found_panels, &mut sheet, sw);
            }
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(std::path::PathBuf::from(out).join("start-up.png"), png).expect("a PNG");
    }

    /// **The warnings' review** (E7): a missile ahead to the left, three at
    /// three ranges (the triangle growing as each closes), a lock from the
    /// right rear, both with MISSILE and LOCKED ON boxed, the target off
    /// the screen behind to the left with its chevron, and the
    /// same with the torso turned 40 degrees right; each on a 1920 by 1080
    /// frame over a daylit grey, cut round the centre. Written to
    /// `MERCS_INSTRUMENT_OUT` as `warnings.png`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_warnings_review() {
        use mercs_render::hud::{Contact, INCOMING, Incoming, ReticleKind, TargetScreen};
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let (w, h) = (1920u32, 1080u32);
        let missile = |bearing: f32, metres: f32| {
            let (east, north) = legs_point(bearing, metres);
            Incoming {
                east,
                north,
                distance: metres * mercs_sim::audio::UNITS_PER_METRE,
            }
        };
        let mut calm = catapult();
        calm.speed_kph = 45;
        calm.heat = 20.0;
        calm.reticle = Some((960, 540));
        calm.reticle_kind = ReticleKind::Plain;
        calm.target = None;
        let mut one = calm;
        one.incoming[0] = Some(missile(-40.0, 400.0));
        let mut three = calm;
        three.incoming = [None; INCOMING];
        three.incoming[0] = Some(missile(20.0, 60.0));
        three.incoming[1] = Some(missile(75.0, 250.0));
        three.incoming[2] = Some(missile(-110.0, 460.0));
        let mut locked = calm;
        let (east, north) = legs_point(140.0, 520.0);
        locked.locked_on = Some([east, north]);
        let mut both = locked;
        both.incoming[0] = Some(missile(135.0, 180.0));
        let mut behind = calm;
        let (east, north) = legs_point(-150.0, 420.0);
        let mut target = target_at(420.0);
        target.screen = Some(TargetScreen::OffScreen { x: 0, y: 540 });
        behind.target = Some(target);
        behind.contacts[0] = Some(Contact {
            east,
            north,
            relation: target.relation,
            is_target: true,
            kind: target.kind,
            facing_degrees: Some(0.0),
            id: 1,
        });
        let mut twisted = both;
        twisted.target = behind.target;
        twisted.contacts = behind.contacts;
        twisted.torso_twist_degrees = -40.0;
        let states = [
            ("A MISSILE AT 400 M, AHEAD LEFT", one),
            ("THREE MISSILES AT 60, 250 AND 460 M", three),
            ("LOCKED ON FROM THE RIGHT REAR", locked),
            ("BOTH: MISSILE (BLINKING) OVER LOCKED ON", both),
            ("THE TARGET OFF SCREEN, BEHIND LEFT, 420 M", behind),
            ("BOTH AND THE TARGET, THE TORSO TWISTED 40", twisted),
        ];
        let (cx0, cy0, cw, ch) = (620u32, 240u32, 680u32, 600u32);
        let label = 30u32;
        let (sw, sh) = (cw * 3, (ch + label) * 2);
        let mut sheet = vec![[16u8, 22, 20, 255]; (sw * sh) as usize];
        let mut labels = GlyphAtlas::new();
        for (k, (name, hud)) in states.into_iter().enumerate() {
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new((w, h), &mut atlas);
            let mut pen = Pen {
                c: &mut canvas,
                s: 1.0,
            };
            centre(&mut pen, &hud, true, None);
            target_marker(&mut pen, &hud);
            warnings(&mut pen, &hud, true);
            let instances = std::mem::take(&mut canvas.instances);
            let panels = std::mem::take(&mut canvas.panels);
            let mut frame = vec![[128u8, 132, 126, 255]; (w * h) as usize];
            crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
            let (ox, oy) = ((k as u32 % 3) * cw, (k as u32 / 3) * (ch + label));
            for y in 0..ch {
                for x in 0..cw {
                    sheet[((oy + label + y) * sw + ox + x) as usize] =
                        frame[((cy0 + y) * w + cx0 + x) as usize];
                }
            }
            let mut text = Canvas::new((sw, sh), &mut labels);
            text.text(
                [ox as f32 + 10.0, oy as f32 + 22.0],
                18.0,
                name,
                [220, 220, 220, 255],
                Align::Left,
            );
            let found = std::mem::take(&mut text.instances);
            let found_panels = std::mem::take(&mut text.panels);
            crate::instrument::rasterise(&found, &labels.texels, &found_panels, &mut sheet, sw);
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(std::path::PathBuf::from(out).join("warnings.png"), png).expect("a PNG");
    }

    /// **A mixed group names each kind in it**, as every archive Mech's one
    /// group is: the Catapult's six weapons in group 1.
    #[test]
    fn a_mixed_group_names_each_kind() {
        let mut hud = catapult();
        for weapon in hud.weapons.iter_mut() {
            weapon.group = 0;
        }
        let lines = groups_of(&hud);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].name, "LRM 15 \u{d7}2 + M LASER \u{d7}4");
    }

    /// **Words fitted to a room** fit it: as they are, shrunk, or cut with
    /// an ellipsis at the least size.
    #[test]
    fn fitted_words_fit_their_room() {
        let mut atlas = GlyphAtlas::new();
        let mut canvas = Canvas::new((1920, 1080), &mut atlas);
        let pen = Pen {
            c: &mut canvas,
            s: 1.0,
        };
        for words in [
            "CN9-A",
            "TIMBER WOLF",
            "Destroy every enemy unit guarding the convoy depot",
        ] {
            let (fit, size) = fitted(&pen, words, 20.0, 14.0, 64.0);
            assert!((14.0..=20.0).contains(&size), "{words}: {size}");
            assert!(pen.c.atlas.width(size, &fit) <= 64.0, "{words}: {fit}");
        }
        assert_eq!(fitted(&pen, "CN9-A", 20.0, 14.0, 64.0).0, "CN9-A");
    }

    /// A lance and objectives in the board's states.
    fn with_lance(
        states: &[(&str, &str, f32, mercs_render::hud::LanceOrder, bool, bool)],
    ) -> HudState {
        use mercs_render::hud::{LANCE_NAME, LANCEMATES, Lancemate};
        let mut hud = catapult();
        hud.lance = [None; LANCEMATES];
        let bytes = |text: &str| {
            let mut out = [0u8; LANCE_NAME];
            for (into, byte) in out.iter_mut().zip(text.bytes()) {
                *into = byte;
            }
            out
        };
        for (k, (chassis, pilot, health, order, eaw, destroyed)) in states.iter().enumerate() {
            hud.lance[k] = Some(Lancemate {
                point: k as u8 + 2,
                chassis: bytes(chassis),
                pilot: bytes(pilot),
                health: *health,
                order: *order,
                engage_at_will: *eaw,
                destroyed: *destroyed,
            });
        }
        hud
    }

    fn with_objectives(
        mut hud: HudState,
        rows: &[(&str, bool, mercs_render::hud::ObjectiveStatus)],
    ) -> HudState {
        use mercs_render::hud::{OBJECTIVE_LINE, OBJECTIVE_ROWS, Objective};
        hud.objective_rows = [None; OBJECTIVE_ROWS];
        for (k, (text, primary, status)) in rows.iter().enumerate() {
            let mut line = [0u8; OBJECTIVE_LINE];
            line[..text.len()].copy_from_slice(text.as_bytes());
            hud.objective_rows[k] = Some(Objective {
                text: line,
                primary: *primary,
                status: *status,
                identify: None,
            });
        }
        hud
    }

    /// **The lance and objectives' review**: the board's calm, fight and hot
    /// states, and one with a lancemate destroyed and a mission against the
    /// clock; each on a 1920 by 1080 frame over a daylit grey, cut round the
    /// top left. Written to `MERCS_INSTRUMENT_OUT` as `lance.png`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_lances_review() {
        use mercs_render::hud::LanceOrder::{Attack, Defend, Disengage, Formation};
        use mercs_render::hud::ObjectiveStatus::{
            Complete, Failed, InProgress, NotStarted, OutOfTime,
        };
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let (w, h) = (1920u32, 1080u32);
        let mut calm = with_lance(&[
            ("Centurion", "Vasquez", 1.0, Formation, false, false),
            ("JagerMech", "Okafor", 1.0, Formation, false, false),
            ("Firestarter", "Lindqvist", 0.96, Formation, false, false),
        ]);
        calm = with_objectives(
            calm,
            &[
                ("Reach nav Alpha", true, InProgress),
                ("Destroy the convoy depot", true, NotStarted),
                ("Recover the salvage", false, NotStarted),
            ],
        );
        calm.mission_seconds = 204;
        let mut fight = with_lance(&[
            ("Centurion", "Vasquez", 0.92, Attack, false, false),
            ("JagerMech", "Okafor", 0.8, Attack, true, false),
            ("Firestarter", "Lindqvist", 0.96, Formation, false, false),
        ]);
        fight = with_objectives(
            fight,
            &[
                ("Reach nav Alpha", true, Complete),
                ("Destroy the convoy depot", true, InProgress),
                ("Recover the salvage", false, NotStarted),
            ],
        );
        fight.mission_seconds = 431;
        let mut hot = with_lance(&[
            ("Centurion", "Vasquez", 0.45, Defend, false, false),
            ("JagerMech", "Okafor", 0.22, Disengage, false, false),
            ("Firestarter", "Lindqvist", 0.88, Formation, false, false),
        ]);
        hot = with_objectives(
            hot,
            &[
                ("Reach nav Alpha", true, Complete),
                ("Destroy the convoy depot", true, InProgress),
                ("Recover the salvage", false, OutOfTime),
                ("Keep the convoy intact", false, Failed),
            ],
        );
        hot.mission_seconds = 612;
        let mut lost = with_lance(&[
            ("Centurion", "Vasquez", 0.92, Attack, true, false),
            ("JagerMech", "Okafor", 0.64, Defend, false, false),
            ("Firestarter", "Lindqvist", 0.0, Formation, false, true),
            (
                "Hunchback",
                "Abernathy-Kowalczyk",
                0.7,
                Formation,
                false,
                false,
            ),
        ]);
        lost = with_objectives(
            lost,
            &[
                (
                    "Destroy every enemy unit guarding the convoy depot at nav Bravo",
                    true,
                    InProgress,
                ),
                ("Protect the dropship until it lifts off", false, NotStarted),
            ],
        );
        lost.mission_seconds = 95;
        lost.deadline_seconds = Some(600);
        let states = [
            ("CALM", calm),
            ("A FIGHT", fight),
            ("HOT", hot),
            ("A LANCEMATE LOST, FOUR POINTS, A DEADLINE", lost),
        ];
        let (cx0, cy0, cw, ch) = (0u32, 0u32, 500u32, 330u32);
        let label = 30u32;
        let (sw, sh) = (cw * 2, (ch + label) * 2);
        let mut sheet = vec![[16u8, 22, 20, 255]; (sw * sh) as usize];
        let mut labels = GlyphAtlas::new();
        for (k, (name, hud)) in states.into_iter().enumerate() {
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new((w, h), &mut atlas);
            let mut pen = Pen {
                c: &mut canvas,
                s: 1.0,
            };
            let mut hud = hud;
            hud.objectives = Some(Default::default());
            left_block(&mut pen, &hud, &Mechs::default());
            let instances = std::mem::take(&mut canvas.instances);
            let panels = std::mem::take(&mut canvas.panels);
            let mut frame = vec![[128u8, 132, 126, 255]; (w * h) as usize];
            crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
            let (ox, oy) = ((k as u32 % 2) * cw, (k as u32 / 2) * (ch + label));
            for y in 0..ch {
                for x in 0..cw {
                    sheet[((oy + label + y) * sw + ox + x) as usize] =
                        frame[((cy0 + y) * w + cx0 + x) as usize];
                }
            }
            let mut text = Canvas::new((sw, sh), &mut labels);
            text.text(
                [ox as f32 + 10.0, oy as f32 + 22.0],
                18.0,
                name,
                [220, 220, 220, 255],
                Align::Left,
            );
            let found = std::mem::take(&mut text.instances);
            let found_panels = std::mem::take(&mut text.panels);
            crate::instrument::rasterise(&found, &labels.texels, &found_panels, &mut sheet, sw);
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(std::path::PathBuf::from(out).join("lance.png"), png).expect("a PNG");
    }

    /// **The compass's bearings**: facing north, a contact on the pilot's
    /// right reads 90 and one behind 180; turned to face west (a heading of
    /// 90, which rises to the pilot's left), one dead ahead reads 270.
    #[test]
    fn the_compass_reads_bearings() {
        let mut hud = state(0.0);
        hud.radar_mode = 1;
        hud.heading_degrees = 0.0;
        assert!((bearing_of(&hud, 1.0, 0.0) - 90.0).abs() < 1e-3);
        assert!(
            (wrap(bearing_of(&hud, 0.0, -1.0)) - 180.0).abs() < 1e-3
                || (wrap(bearing_of(&hud, 0.0, -1.0)) + 180.0).abs() < 1e-3
        );
        hud.heading_degrees = 90.0;
        assert!((bearing_of(&hud, 0.0, 1.0).rem_euclid(360.0) - 270.0).abs() < 1e-3);
        assert_eq!(wrap(350.0), -10.0);
        assert_eq!(wrap(-190.0), 170.0);
    }

    /// **The compass's review**: the board's two states, calm (the torso
    /// and legs on 312, nav Alpha ahead at 320, lancemates behind) and a
    /// fight (the torso twisted 16 right of the legs, a target bracketed at
    /// 340, nav Bravo reached), each on a 1920 by 1080 frame over a daylit
    /// grey, cut round the top centre. Written to `MERCS_INSTRUMENT_OUT` as
    /// `compass.png`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_compasss_review() {
        use mercs_render::hud::{NAV_POINTS, NavMark, TARGET_NAME};
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let (w, h) = (1920u32, 1080u32);
        // A point at `bearing` and `metres`, in the legs' frame for legs on
        // `legs`.
        let place = |legs: f32, bearing: f32, metres: f32| {
            let off = (bearing - legs).to_radians();
            let d = metres * mercs_sim::audio::UNITS_PER_METRE;
            (off.sin() * d, off.cos() * d)
        };
        let name = |text: &str| {
            let mut out = [0u8; TARGET_NAME];
            out[..text.len()].copy_from_slice(text.as_bytes());
            out
        };
        let contact = |(east, north): (f32, f32), relation, target| {
            Some(Contact {
                east,
                north,
                relation,
                is_target: target,
                kind: TargetKind::Actor,
                facing_degrees: Some(0.0),
                id: 0,
            })
        };
        let mut calm = state(0.0);
        calm.radar_mode = 1;
        calm.heading_degrees = -312.0;
        calm.torso_twist_degrees = 0.0;
        calm.pitch_degrees = 0.0;
        calm.contacts = [None; mercs_render::hud::CONTACTS];
        calm.nav_points = [None; NAV_POINTS];
        for (k, bearing) in [124.0f32, 140.0, 132.0].into_iter().enumerate() {
            calm.contacts[k] = contact(place(312.0, bearing, 150.0), Relation::Friendly, false);
        }
        let (east, north) = place(312.0, 320.0, 780.0);
        calm.nav_points[0] = Some(NavMark {
            east,
            north,
            name: name("Nav Alpha"),
            reached: false,
            is_target: false,
        });
        let mut fight = calm;
        fight.heading_degrees = -318.0;
        fight.torso_twist_degrees = -16.0;
        fight.pitch_degrees = 2.0;
        fight.contacts = [None; mercs_render::hud::CONTACTS];
        fight.contacts[0] = contact(place(318.0, 340.0, 420.0), Relation::Enemy, true);
        fight.contacts[1] = contact(place(318.0, 284.0, 720.0), Relation::Enemy, false);
        fight.contacts[2] = contact(place(318.0, 330.0, 180.0), Relation::Friendly, false);
        fight.nav_points[0].as_mut().expect("nav Alpha").reached = true;
        let (east, north) = place(318.0, 258.0, 1400.0);
        fight.nav_points[1] = Some(NavMark {
            east,
            north,
            name: name("Nav Bravo"),
            reached: false,
            is_target: false,
        });
        // The reference's own: the torso on 317, a friend at 292, the enemy
        // target at 312 (measured off it, `compass_ref.py`).
        let mut reference = calm;
        reference.heading_degrees = -317.6;
        reference.torso_twist_degrees = 0.0;
        reference.contacts = [None; mercs_render::hud::CONTACTS];
        reference.nav_points = [None; NAV_POINTS];
        reference.contacts[0] = contact(place(317.0, 292.4, 300.0), Relation::Friendly, false);
        reference.contacts[1] = contact(place(317.0, 312.1, 420.0), Relation::Enemy, true);
        let states = [
            (
                "THE REFERENCE'S: 317, A FRIEND AT 292, THE TARGET AT 312",
                reference,
            ),
            ("CALM: 312, NAV ALPHA AHEAD, NAV ALPHA AT 320", calm),
            (
                "FIGHT: TORSO 16 RIGHT OF THE LEGS, TARGET AT 340, ALPHA REACHED",
                fight,
            ),
        ];
        let (cx0, cy0, cw, ch) = (w / 2 - 420, 0u32, 840u32, 150u32);
        let label = 30u32;
        let (sw, sh) = (cw, (ch + label) * states.len() as u32);
        let mut sheet = vec![[16u8, 22, 20, 255]; (sw * sh) as usize];
        let mut labels = GlyphAtlas::new();
        for (k, (title, hud)) in states.into_iter().enumerate() {
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new((w, h), &mut atlas);
            compass(
                &mut Pen {
                    c: &mut canvas,
                    s: 1.0,
                },
                &hud,
            );
            let instances = std::mem::take(&mut canvas.instances);
            let panels = std::mem::take(&mut canvas.panels);
            let mut frame = vec![[128u8, 132, 126, 255]; (w * h) as usize];
            crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
            let oy = k as u32 * (ch + label);
            for y in 0..ch {
                for x in 0..cw {
                    sheet[((oy + label + y) * sw + x) as usize] =
                        frame[((cy0 + y) * w + cx0 + x) as usize];
                }
            }
            let mut text = Canvas::new((sw, sh), &mut labels);
            text.text(
                [10.0, oy as f32 + 22.0],
                18.0,
                title,
                [220, 220, 220, 255],
                Align::Left,
            );
            let found = std::mem::take(&mut text.instances);
            let found_panels = std::mem::take(&mut text.panels);
            crate::instrument::rasterise(&found, &labels.texels, &found_panels, &mut sheet, sw);
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(
            std::path::PathBuf::from(out.clone()).join("compass.png"),
            png,
        )
        .expect("a PNG");
        // The reference's state whole, over nothing, to lay over it.
        let mut atlas = GlyphAtlas::new();
        let mut canvas = Canvas::new((w, h), &mut atlas);
        compass(
            &mut Pen {
                c: &mut canvas,
                s: 1.0,
            },
            &reference,
        );
        let instances = std::mem::take(&mut canvas.instances);
        let panels = std::mem::take(&mut canvas.panels);
        let mut frame = vec![[0u8; 4]; (w * h) as usize];
        crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
        let png = mercs_render::png::encode_rgba(w, h, &frame);
        std::fs::write(std::path::PathBuf::from(out).join("compass-frame.png"), png)
            .expect("a PNG");
    }

    /// **The side panels in the reference's own situation**, for laying over
    /// it: its six weapons (a selected medium laser, a lost one, an AC/5
    /// recycling, an LRM 5, two SRM 2s) and its lance (the player's
    /// Shadow Hawk, three lancemates) and objectives, on a 1920 by 1080
    /// frame over nothing, premultiplied. Written to `MERCS_INSTRUMENT_OUT`
    /// as `sides-frame.png`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_side_panels_reference_review() {
        use mercs_render::hud::LanceOrder::{Attack, Formation};
        use mercs_render::hud::ObjectiveStatus::InProgress;
        use mercs_render::hud::{WEAPON_SLOTS, WeaponPhase, WeaponState};
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let (w, h) = (1920u32, 1080u32);
        let mut hud = with_lance(&[
            ("CN9-A", "Waldron", 0.55, Attack, false, false),
            ("JM6-S", "Freeman", 0.95, Formation, false, false),
            ("FSH-9", "Coyote", 0.9, Formation, false, false),
        ]);
        hud = with_objectives(
            hud,
            &[
                ("Give 'em hell", true, InProgress),
                ("Pick up groceries", false, InProgress),
            ],
        );
        for (into, byte) in hud.player_chassis.iter_mut().zip("SHD-2D".bytes()) {
            *into = byte;
        }
        let name = |text: &str| {
            let mut bytes = [0u8; mercs_render::hud::WEAPON_NAME];
            bytes[..text.len()].copy_from_slice(text.as_bytes());
            bytes
        };
        hud.weapons = [WeaponState::default(); WEAPON_SLOTS];
        let loadout = [
            ("MLAS", None, 270.0, WeaponPhase::Ready, true, false, 1u8),
            ("MLAS", None, 270.0, WeaponPhase::Ready, false, true, 2),
            (
                "AC5",
                Some(80),
                620.0,
                WeaponPhase::Recycling,
                false,
                false,
                0,
            ),
            (
                "LRM5",
                Some(440),
                900.0,
                WeaponPhase::Ready,
                false,
                false,
                3,
            ),
            (
                "SRM2",
                Some(640),
                270.0,
                WeaponPhase::Ready,
                false,
                false,
                2,
            ),
            (
                "SRM2",
                Some(640),
                270.0,
                WeaponPhase::Ready,
                false,
                false,
                2,
            ),
        ];
        for (slot, (weapon, rounds, range, phase, selected, destroyed, group)) in
            loadout.into_iter().enumerate()
        {
            hud.weapons[slot] = WeaponState {
                present: true,
                ready: phase == WeaponPhase::Ready,
                selected,
                rounds,
                name: name(weapon),
                group,
                phase,
                slot: slot as u8,
                band_m: [0.0, range],
                nothing_m: 0.0,
                recycle_left_s: 0.7,
                recycle_spent: 0.75,
                destroyed,
            };
        }
        hud.target = None;
        let mut atlas = GlyphAtlas::new();
        let mut canvas = Canvas::new((w, h), &mut atlas);
        let mut pen = Pen {
            c: &mut canvas,
            s: 1.0,
        };
        weapons(&mut pen, &hud, Table::BottomRight);
        hud.objectives = Some(Default::default());
        left_block(&mut pen, &hud, &Mechs::default());
        let instances = std::mem::take(&mut canvas.instances);
        let panels = std::mem::take(&mut canvas.panels);
        let mut frame = vec![[0u8; 4]; (w * h) as usize];
        crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
        let png = mercs_render::png::encode_rgba(w, h, &frame);
        std::fs::write(std::path::PathBuf::from(out).join("sides-frame.png"), png).expect("a PNG");
    }

    /// **The band a loadout fights at weighs its damage and its tons**:
    /// the Catapult's launchers make it long, as the owner reads it.
    #[test]
    fn the_range_band_follows_the_damage() {
        use RangeBand::{Close, Long, Mid};
        assert_eq!(range_band(&[]), None);
        // The game's brackets: an LRM 15's 14, a medium laser's 6, an
        // AC/5's 12, an SRM 2's 6; the anti-missile system has none.
        assert_eq!(band_of(14, 630), Some(Long));
        assert_eq!(band_of(6, 270), Some(Close));
        assert_eq!(band_of(12, 540), Some(Mid));
        assert_eq!(band_of(-1, -1), None);
        // The Catapult: two LRM 15s (15 each, 7 tons), four medium lasers
        // (5 each, a ton).
        let lrm = (Long, 15.0, 7.0);
        let laser = (Close, 5.0, 1.0);
        assert_eq!(
            range_band(&[lrm, lrm, laser, laser, laser, laser]),
            Some(Long)
        );
        // The reference's Shadow Hawk: two medium lasers, an AC/5, an LRM 5
        // and two SRM 2s, its lasers and missiles the most.
        let hawk = [
            (Close, 5.0, 1.0),
            (Close, 5.0, 1.0),
            (Mid, 5.0, 8.0),
            (Long, 5.0, 2.0),
            (Close, 4.0, 1.0),
            (Close, 4.0, 1.0),
        ];
        assert_eq!(range_band(&hawk), Some(Close));
    }

    /// **The target's weapons fold to fit**: alike ones counted, then the
    /// rest as a count.
    #[test]
    fn the_targets_weapons_fold_to_their_rows() {
        let list = |names: &[&str]| -> Vec<(String, bool)> {
            names.iter().map(|n| ((*n).to_owned(), false)).collect()
        };
        let six = list(&["M LASER", "M LASER", "AC/5", "LRM 5", "SRM 2", "SRM 2"]);
        assert_eq!(weapon_rows(&six, 8), six);
        let ten = list(&[
            "ER L LASER",
            "ER L LASER",
            "ER M LASER",
            "ER M LASER",
            "LRM 20",
            "LRM 20",
            "SRM 6",
            "SRM 6",
            "MG",
            "MG",
        ]);
        let folded = weapon_rows(&ten, 8);
        assert_eq!(folded.len(), 5);
        assert_eq!(folded[0].0, "ER L LASER ×2");
        let many: Vec<_> = (0..12).map(|k| (format!("W{k}"), false)).collect();
        let cut = weapon_rows(&many, 8);
        assert_eq!(cut.len(), 8);
        assert_eq!(cut[7].0, "+5 MORE");
    }

    #[cfg(feature = "instruments")]
    /// A chassis's silhouettes from the archive `MERCS_PRJ` names, where it
    /// names one.
    fn archive_silhouette(bytes: Option<&[u8]>, chassis: &str) -> Option<Silhouette> {
        let model = mercs_assets::chassis_model::geometry(bytes?, chassis, 1);
        crate::mech_silhouette::of(&model, crate::mech_silhouette::key_of(chassis))
    }

    #[cfg(feature = "instruments")]
    fn archive() -> Option<Vec<u8>> {
        std::fs::read(std::env::var_os("MERCS_PRJ")?).ok()
    }

    /// Sections of `n` shares of armour, front and rear alike.
    fn sections_at(shares: [f32; SECTIONS]) -> [SectionState; SECTIONS] {
        shares.map(|share| SectionState {
            armour: share,
            internal: 1.0,
            front_armour: share * 30.0,
            front_built: 30.0,
            rear_armour: share * 10.0,
            rear_built: 10.0,
            destroyed: false,
            damage_level: 0,
        })
    }

    /// **Every spawnable chassis's silhouettes**, front and rear, on a
    /// sheet, intact, from the archive `MERCS_PRJ` names. Written to
    /// `MERCS_INSTRUMENT_OUT` as `silhouettes.png`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "needs an original MW2.PRJ and writes the review's picture"]
    fn the_silhouettes_review() {
        let (Some(out), Some(bytes)) = (std::env::var_os("MERCS_INSTRUMENT_OUT"), archive()) else {
            return;
        };
        let chassis: std::collections::BTreeSet<String> =
            mercs_assets::mission_runtime::spawnable_mechs(&bytes)
                .into_iter()
                .map(|m| m.chassis)
                .collect();
        let (cw, ch, across) = (250u32, 200u32, 8u32);
        let rows = (chassis.len() as u32).div_ceil(across);
        let (w, h) = (cw * across, ch * rows);
        let mut sheet = vec![[10u8, 16, 12, 255]; (w * h) as usize];
        let intact = sections_at([1.0; SECTIONS]);
        for (k, name) in chassis.iter().enumerate() {
            let (ox, oy) = (
                (k as u32 % across * cw) as f32,
                (k as u32 / across * ch) as f32,
            );
            // An atlas a chassis: the corpus's masks overfill one.
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new((w, h), &mut atlas);
            let mut pen = Pen {
                c: &mut canvas,
                s: 1.0,
            };
            if let Some(shape) = archive_silhouette(Some(&bytes), name) {
                // Each fitted into a box 116 by 166, flat, texel for pixel.
                let q = (116.0 / shape.size[0]).min(166.0 / shape.size[1]);
                let built = shape.at(q);
                // Which sections each view shows, H LT CT RT LA RA LL RL.
                let shown = |view: usize| -> String {
                    built.views[view]
                        .fill
                        .iter()
                        .map(|f| if f.is_some() { '#' } else { '.' })
                        .collect()
                };
                println!(
                    "silhouette {name:10} front {} rear {}",
                    shown(FRONT),
                    shown(REAR)
                );
                for (view, left) in [(FRONT, 8.0), (REAR, 126.0)] {
                    let corner = [ox + left, oy + 26.0];
                    silhouette(
                        &mut pen,
                        &Panel::FLAT,
                        &shape,
                        &built,
                        view,
                        q,
                        corner,
                        &intact,
                    );
                }
            }
            pen.c.flat();
            pen.c.text(
                [ox + 8.0, oy + 18.0],
                16.0,
                name,
                [220, 220, 220, 255],
                Align::Left,
            );
            let instances = std::mem::take(&mut canvas.instances);
            let panels = std::mem::take(&mut canvas.panels);
            crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut sheet, w);
        }
        let png = mercs_render::png::encode_rgba(w, h, &sheet);
        std::fs::write(std::path::PathBuf::from(out).join("silhouettes.png"), png).expect("a PNG");
    }

    /// A target: an enemy Mech at 420 metres with `sections`.
    fn mech_target(sections: [SectionState; SECTIONS]) -> mercs_render::hud::TargetState {
        let mut target = target_at(420.0);
        target.relation = Relation::Enemy;
        target.kind = TargetKind::Actor;
        target.sections = Some(sections);
        target
    }

    /// **The quiet pages' review**: LOG with lines fresh and old and none,
    /// MISSION with every status, a deadline and nav points, HEAT AND
    /// WEAPONS cool, hot and cooling, and shutting down; dimmed as the Quiet
    /// cockpit has them, and one of each at full, as an Active display
    /// stepped to it shows it. Written to `MERCS_INSTRUMENT_OUT` as
    /// `quiet-pages.png`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_quiet_pages_review() {
        use crate::combat_log::{Entry, Kind};
        use mercs_render::hud::NavMark;
        use mercs_render::hud::ObjectiveStatus::{
            Complete, Failed, InProgress, NotStarted, OutOfTime,
        };
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let (w, h) = (512u32, 384u32);
        let tick = 181 * 1132;
        let at = |seconds: i32| tick - seconds * 181;
        let entry = |ago: i32, words: &str, kind| Entry {
            tick: at(ago),
            words: words.to_owned(),
            kind,
        };
        let log = vec![
            entry(1, "DESTROYED \u{b7} SHD-2D", Kind::Kill),
            entry(4, "LRM 15 OUT OF AMMO", Kind::Warning),
            entry(7, "RA ARMOUR DOWN TO 60 %", Kind::Warning),
            entry(12, "CRITICAL \u{b7} M LASER LOST", Kind::Loss),
            entry(12, "LA DESTROYED", Kind::Loss),
            entry(26, "DESTROYED \u{b7} VEDETTE", Kind::Kill),
            entry(61, "LANCEMATE LOST \u{b7} CN9-A", Kind::Loss),
        ];
        let mut mission = with_objectives(
            catapult(),
            &[
                ("Reach nav Alpha", true, Complete),
                ("Destroy the convoy depot", true, InProgress),
                ("Recover the salvage", false, Failed),
                ("Keep the convoy intact", false, OutOfTime),
                ("Scout the ridge", false, NotStarted),
            ],
        );
        mission.mission_seconds = 1132;
        mission.deadline_seconds = Some(1500);
        mission.speed_kph = 45;
        let name = |text: &str| {
            let mut bytes = [0u8; mercs_render::hud::TARGET_NAME];
            bytes[..text.len()].copy_from_slice(text.as_bytes());
            bytes
        };
        let mark = |east: f32, north: f32, text: &str, reached: bool| NavMark {
            east,
            north,
            name: name(text),
            reached,
            is_target: false,
        };
        mission.nav_points[0] = Some(mark(-20_000.0, 30_000.0, "Nav Alpha", true));
        mission.nav_points[1] = Some(mark(60_000.0, 180_000.0, "Nav Bravo", false));
        mission.nav_points[2] = Some(mark(-150_000.0, 260_000.0, "Dropship", false));
        let mut cool = catapult();
        cool.heat = 20.0;
        cool.heat_rate = -1.2 / TICKS_PER_SECOND;
        let mut cooling = catapult();
        cooling.heat = 72.0;
        cooling.heat_rate = -2.1 / TICKS_PER_SECOND;
        if let Some(laser) = cooling
            .weapons
            .iter_mut()
            .find(|w| w.present && w.slot == 3)
        {
            laser.destroyed = true;
        }
        let mut hot = catapult();
        hot.heat = 88.0;
        hot.heat_rate = 2.4 / TICKS_PER_SECOND;
        hot.heat_warning = HeatWarning::Imminent;
        hot.shutdown_in_s = Some(3.6);
        let figures: Vec<_> = (0..6u8)
            .map(|slot| WeaponFigures {
                slot,
                heat: if slot < 2 { 5.0 } else { 3.0 },
                damage: if slot < 2 { 15.0 } else { 5.0 },
                cycle_s: if slot < 2 { 4.0 } else { 1.5 },
                arm: None,
            })
            .collect();
        enum Page {
            Log(Vec<Entry>),
            Mission,
            Heat,
        }
        let pages: Vec<(&str, Page, HudState, bool)> = vec![
            ("LOG, QUIET", Page::Log(log.clone()), catapult(), true),
            ("MISSION, QUIET", Page::Mission, mission, true),
            ("HEAT AND WEAPONS, QUIET, COOL", Page::Heat, cool, true),
            ("LOG, NO ENTRIES", Page::Log(Vec::new()), catapult(), true),
            (
                "HEAT, COOLING ABOVE 65, A LASER LOST",
                Page::Heat,
                cooling,
                true,
            ),
            ("HEAT, SHUTDOWN DUE", Page::Heat, hot, true),
            ("LOG, ACTIVE (FULL)", Page::Log(log), catapult(), false),
            ("MISSION, ACTIVE (FULL)", Page::Mission, mission, false),
            ("HEAT, ACTIVE (FULL)", Page::Heat, cooling, false),
        ];
        let (label, gap, across) = (34u32, 16u32, 3u32);
        let down = (pages.len() as u32).div_ceil(across);
        let (sw, sh) = (across * (w + gap), down * (h + label + gap));
        let mut sheet = vec![[16u8, 22, 20, 255]; (sw * sh) as usize];
        let mut labels = GlyphAtlas::new();
        for (k, (title, page, hud, dim)) in pages.into_iter().enumerate() {
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new((w, h), &mut atlas);
            match &page {
                Page::Log(log) => log_page(&mut canvas, &hud, log, tick, dim),
                Page::Mission => mission_page(&mut canvas, &hud, dim),
                Page::Heat => heat_page(&mut canvas, &hud, &figures, tick, dim),
            }
            page_marks(&mut canvas, k % 3, 3, dim);
            let instances = std::mem::take(&mut canvas.instances);
            let panels = std::mem::take(&mut canvas.panels);
            let mut frame = vec![[0u8, 0, 0, 255]; (w * h) as usize];
            crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
            let (ox, oy) = (
                (k as u32 % across) * (w + gap),
                (k as u32 / across) * (h + label + gap),
            );
            for y in 0..h {
                for x in 0..w {
                    sheet[((oy + label + y) * sw + ox + x) as usize] = frame[(y * w + x) as usize];
                }
            }
            let mut text = Canvas::new((sw, sh), &mut labels);
            text.text(
                [ox as f32 + 4.0, oy as f32 + 24.0],
                18.0,
                title,
                [220, 220, 220, 255],
                Align::Left,
            );
            let found = std::mem::take(&mut text.instances);
            let found_panels = std::mem::take(&mut text.panels);
            crate::instrument::rasterise(&found, &labels.texels, &found_panels, &mut sheet, sw);
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(std::path::PathBuf::from(out).join("quiet-pages.png"), png).expect("a PNG");
    }

    /// **The dash's side pages in the Active cockpit**: the target scanned,
    /// not scanned and none, and the own Mech intact and damaged, each on
    /// the display's 512 by 384 over black, in a grid. Written to
    /// `MERCS_INSTRUMENT_OUT` as `side-pages.png`; the silhouettes are the
    /// archive's where `MERCS_PRJ` names one.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_side_pages_review() {
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let bytes = archive();
        let shape = archive_silhouette(bytes.as_deref(), "catapult");
        let (w, h) = (512u32, 384u32);
        let card = |weapons: &[(&str, bool)]| Card {
            silhouette: shape.as_ref(),
            posed: None,
            name: "CATAPULT".to_owned(),
            designation: Some("CPLT-C1".to_owned()),
            tons: Some(65),
            range: Some(RangeBand::Long),
            faction: None,
            rank: None,
            weapons: weapons.iter().map(|(n, l)| ((*n).to_owned(), *l)).collect(),
        };
        let weapons = [
            ("LRM 15", false),
            ("LRM 15", false),
            ("M LASER", false),
            ("M LASER", true),
            ("M LASER", false),
            ("M LASER", false),
        ];
        let mut damaged = sections_at([1.0, 0.45, 0.8, 0.15, 1.0, 1.0, 0.5, 1.0]);
        damaged[2].rear_armour = 1.0;
        damaged[5].destroyed = true;
        let intact = sections_at([1.0; SECTIONS]);
        let mut scanned = catapult();
        let mut target = mech_target(damaged);
        target.identified = true;
        scanned.target = Some(target);
        let mut unscanned = scanned;
        let mut target = mech_target(intact);
        target.identified = false;
        unscanned.target = Some(target);
        let mut none = scanned;
        none.target = None;
        let mut own_whole = catapult();
        own_whole.sections = intact;
        let mut own_hurt = catapult();
        own_hurt.sections = damaged;
        let target_card = card(&weapons);
        let own_card = card(&[]);
        type Page<'a> = (&'a str, HudState, bool);
        let pages: [Page<'_>; 5] = [
            ("TARGET, SCANNED, DAMAGED", scanned, true),
            ("TARGET, NOT SCANNED", unscanned, true),
            ("NO TARGET", none, true),
            ("DAMAGE, INTACT", own_whole, false),
            ("DAMAGE, AN ARM LOST", own_hurt, false),
        ];
        let (label, gap, across) = (34u32, 16u32, 3u32);
        let down = (pages.len() as u32).div_ceil(across);
        let (sw, sh) = (across * (w + gap), down * (h + label + gap));
        let mut sheet = vec![[16u8, 22, 20, 255]; (sw * sh) as usize];
        let mut labels = GlyphAtlas::new();
        for (k, (name, hud, is_target)) in pages.into_iter().enumerate() {
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new((w, h), &mut atlas);
            if is_target {
                target_page(&mut canvas, &hud, Some(&target_card), false);
            } else {
                damage_page(&mut canvas, &hud, Some(&own_card), false);
            }
            let instances = std::mem::take(&mut canvas.instances);
            let panels = std::mem::take(&mut canvas.panels);
            let mut frame = vec![[0u8, 0, 0, 255]; (w * h) as usize];
            crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
            let (ox, oy) = (
                (k as u32 % across) * (w + gap),
                (k as u32 / across) * (h + label + gap),
            );
            for y in 0..h {
                for x in 0..w {
                    sheet[((oy + label + y) * sw + ox + x) as usize] = frame[(y * w + x) as usize];
                }
            }
            let mut text = Canvas::new((sw, sh), &mut labels);
            text.text(
                [ox as f32 + 4.0, oy as f32 + 24.0],
                18.0,
                name,
                [220, 220, 220, 255],
                Align::Left,
            );
            let found = std::mem::take(&mut text.instances);
            let found_panels = std::mem::take(&mut text.panels);
            crate::instrument::rasterise(&found, &labels.texels, &found_panels, &mut sheet, sw);
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(std::path::PathBuf::from(out).join("side-pages.png"), png).expect("a PNG");
    }

    /// **Cold heat does not fall**: at nothing, the sinks' pull reads
    /// steady (no triangle, no rate), and a rise from nothing still rises.
    #[test]
    fn cold_heat_does_not_fall() {
        let mut hud = catapult();
        hud.heat = 0.0;
        hud.heat_rate = -0.01;
        assert_eq!(heat_trend(&hud), None);
        assert_eq!(heat_rate(&hud), 0.0);
        hud.heat_rate = 0.02;
        assert_eq!(heat_trend(&hud), Some(0.0));
        hud.heat = 30.0;
        hud.heat_rate = -0.01;
        assert_eq!(heat_trend(&hud), Some(180.0));
    }

    /// An inspection of a target named `name` that found `contents`.
    fn inspected(name: &str, contents: &str, out_of_range: bool) -> mercs_render::hud::Inspection {
        let bytes = |text: &str| {
            let mut out = [0u8; mercs_render::hud::TARGET_NAME];
            for (into, byte) in out.iter_mut().zip(text.bytes()) {
                *into = byte;
            }
            out
        };
        mercs_render::hud::Inspection {
            name: bytes(name),
            contents: bytes(contents),
            out_of_range,
        }
    }

    /// **The scratchpad reads the game's inspection**: NOT SCANNED before
    /// one, OUT OF RANGE while a miss shows, the pilot and its rank or the
    /// contents once identified (the game's CONTENTS UNKNOWN where none were authored), an
    /// identified target's contents over a later miss, and a nav point's
    /// REACHED by its flag.
    #[test]
    fn the_scratchpad_reads_the_inspection() {
        let words = |target: &mercs_render::hud::TargetState,
                     inspection: Option<mercs_render::hud::Inspection>| {
            let (words, colour, warning, _) =
                pad_verdict(target, inspection.as_ref(), Some(Rank::Veteran));
            (words, colour, warning)
        };
        let mut mech = mech_target(sections_at([1.0; SECTIONS]));
        mech.identified = false;
        assert_eq!(words(&mech, None), ("NOT SCANNED".to_owned(), AMBER, true));
        let miss = inspected("Shadow Hawk", "Kel Marsh", true);
        assert_eq!(
            words(&mech, Some(miss)),
            ("OUT OF RANGE".to_owned(), RED, true)
        );
        mech.identified = true;
        assert_eq!(
            words(&mech, Some(miss)),
            ("PILOT  KEL MARSH  ·  VETERAN".to_owned(), GREEN, false)
        );
        let mut depot = mech_target(sections_at([1.0; SECTIONS]));
        depot.kind = TargetKind::Static;
        depot.identified = true;
        let found = inspected("Depot 2", "Medical Supplies", false);
        assert_eq!(
            words(&depot, Some(found)),
            ("MEDICAL SUPPLIES".to_owned(), GREEN, false)
        );
        let empty = inspected("Depot 2", "", false);
        assert_eq!(words(&depot, Some(empty)).0, "CONTENTS UNKNOWN");
        let mut nav = depot;
        nav.kind = TargetKind::NavPoint;
        assert_eq!(words(&nav, None).0, "REACHED");
        nav.identified = false;
        assert_eq!(words(&nav, None).0, "NAV POINT");
    }

    /// **The small displays' review**: the centre stack (calm, a fight with
    /// one engaging at will, hurt, a lancemate lost with a fourth, alone),
    /// the scratchpad (out of range, not scanned, a Mech's pilot, a
    /// structure's contents, a nav point, none) and the two gauges (the
    /// heat cool, hot, shutting down and overridden; the speed ahead, in
    /// reverse and stopped), each at its display's size over black, full as
    /// the Active cockpit has them and a row of each dimmed as the Quiet
    /// cockpit does. Written to `MERCS_INSTRUMENT_OUT` as `small-pages.png`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_small_pages_review() {
        use mercs_render::hud::LanceOrder::{Attack, Defend, Disengage, Formation};
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let tick = 181 * 600;
        let calm = with_lance(&[
            ("Centurion", "Vasquez", 1.0, Formation, false, false),
            ("JagerMech", "Okafor", 1.0, Formation, false, false),
            ("Firestarter", "Lindqvist", 0.96, Formation, false, false),
        ]);
        let fight = with_lance(&[
            ("Centurion", "Vasquez", 0.92, Attack, false, false),
            ("JagerMech", "Okafor", 0.8, Attack, true, false),
            ("Firestarter", "Lindqvist", 0.96, Formation, false, false),
        ]);
        let hurt = with_lance(&[
            ("Centurion", "Vasquez", 0.45, Defend, false, false),
            ("JagerMech", "Okafor", 0.22, Disengage, false, false),
            ("Firestarter", "Lindqvist", 0.88, Formation, false, false),
        ]);
        let lost = with_lance(&[
            ("Centurion", "Vasquez", 0.92, Attack, true, false),
            ("JagerMech", "Okafor", 0.64, Defend, false, false),
            ("Firestarter", "Lindqvist", 0.0, Formation, false, true),
            (
                "Hunchback",
                "Abernathy-Kowalczyk",
                0.7,
                Formation,
                false,
                false,
            ),
        ]);
        let alone = with_lance(&[]);
        let labels = Mechs {
            lance: vec![
                (2, "CN9-A".to_owned()),
                (3, "JM6-S".to_owned()),
                (4, "FS9-H".to_owned()),
                (5, "HBK-4G".to_owned()),
            ],
            ..Mechs::default()
        };
        let card = Card {
            silhouette: None,
            posed: None,
            name: "SHADOW HAWK".to_owned(),
            designation: Some("SHD-2D".to_owned()),
            tons: Some(55),
            range: Some(RangeBand::Mid),
            faction: None,
            rank: None,
            weapons: Vec::new(),
        };
        let with_target = |identified: bool, metres: f32, inspection| {
            let mut hud = catapult();
            let mut target = mech_target(sections_at([1.0; SECTIONS]));
            target.identified = identified;
            target.distance_units = metres * mercs_sim::audio::UNITS_PER_METRE;
            hud.target = Some(target);
            hud.inspection = Some(inspection);
            hud
        };
        let far = with_target(false, 1240.0, inspected("Shadow Hawk", "", true));
        let unscanned = with_target(false, 420.0, inspected("Shadow Hawk", "", false));
        let piloted = with_target(true, 420.0, inspected("Shadow Hawk", "Kel Marsh", false));
        let mut depot = with_target(true, 180.0, inspected("Depot 2", "Supplies", false));
        if let Some(target) = depot.target.as_mut() {
            target.kind = TargetKind::Static;
            target.relation = Relation::Neutral;
            target.sections = None;
        }
        let mut nav = with_target(false, 780.0, inspected("Nav Alpha", "", false));
        if let Some(target) = nav.target.as_mut() {
            target.kind = TargetKind::NavPoint;
            target.sections = None;
        }
        let mut none = catapult();
        none.target = None;
        let heat = |heat: f32, per_second: f32, warning, left: Option<f32>| {
            let mut hud = catapult();
            hud.heat = heat;
            hud.heat_rate = per_second / TICKS_PER_SECOND;
            hud.heat_warning = warning;
            hud.shutdown_in_s = left;
            hud
        };
        let cool = heat(34.0, -1.2, HeatWarning::None, None);
        let warm = heat(58.0, 1.0, HeatWarning::None, None);
        let due = heat(88.0, 2.4, HeatWarning::Imminent, Some(3.6));
        let overridden = heat(92.0, 0.0, HeatWarning::Overridden, None);
        let speed = |kph: i32, throttle: f32| {
            let mut hud = catapult();
            hud.speed_kph = kph;
            hud.reverse = kph < 0;
            hud.throttle = throttle;
            hud
        };
        let ahead = speed(45, 0.7);
        let backing = speed(-14, -0.6);
        let stopped = speed(0, 0.0);
        type Draw<'a> = Box<dyn Fn(&mut Canvas<'_>) + 'a>;
        let stack = |hud: HudState, dim: bool| -> Draw<'_> {
            let labels = &labels;
            Box::new(move |c| stack_page(c, &hud, labels, dim))
        };
        let pad = |hud: HudState, mech: bool, dim: bool| -> Draw<'_> {
            let card = &card;
            Box::new(move |c| scratchpad_page(c, &hud, mech.then_some(card), dim))
        };
        let heat_gauge = |hud: HudState, dim: bool| -> Draw<'_> {
            Box::new(move |c| heat_gauge_page(c, &hud, tick, dim))
        };
        let speed_gauge = |hud: HudState, dim: bool| -> Draw<'_> {
            Box::new(move |c| speed_gauge_page(c, &hud, dim))
        };
        type Row<'a> = ((u32, u32), Vec<(&'a str, Draw<'a>)>);
        let rows: Vec<Row<'_>> = vec![
            (
                (360, 180),
                vec![
                    ("STACK, CALM", stack(calm, false)),
                    ("STACK, FIGHT, EAW", stack(fight, false)),
                    ("STACK, HURT", stack(hurt, false)),
                    ("STACK, ONE LOST, FOUR", stack(lost, false)),
                ],
            ),
            (
                (360, 180),
                vec![
                    ("STACK, CALM, QUIET", stack(calm, true)),
                    ("STACK, HURT, QUIET", stack(hurt, true)),
                    ("STACK, ONE LOST, QUIET", stack(lost, true)),
                    ("STACK, ALONE", stack(alone, false)),
                ],
            ),
            (
                (360, 110),
                vec![
                    ("PAD, OUT OF RANGE", pad(far, true, false)),
                    ("PAD, NOT SCANNED", pad(unscanned, true, false)),
                    ("PAD, SCANNED MECH", pad(piloted, true, false)),
                    ("PAD, STRUCTURE", pad(depot, false, false)),
                ],
            ),
            (
                (360, 110),
                vec![
                    ("PAD, NAV POINT", pad(nav, false, false)),
                    ("PAD, NO TARGET", pad(none, false, false)),
                    ("PAD, NOT SCANNED, QUIET", pad(unscanned, true, true)),
                    ("PAD, SCANNED MECH, QUIET", pad(piloted, true, true)),
                ],
            ),
            (
                (360, 240),
                vec![
                    ("HEAT, WARM, RISING", heat_gauge(warm, false)),
                    ("HEAT, SHUTDOWN DUE", heat_gauge(due, false)),
                    ("HEAT, OVERRIDE", heat_gauge(overridden, false)),
                    ("HEAT, COOL, QUIET", heat_gauge(cool, true)),
                ],
            ),
            (
                (360, 240),
                vec![
                    ("SPEED, AHEAD", speed_gauge(ahead, false)),
                    ("SPEED, REVERSE", speed_gauge(backing, false)),
                    ("SPEED, STOPPED", speed_gauge(stopped, false)),
                    ("SPEED, AHEAD, QUIET", speed_gauge(ahead, true)),
                ],
            ),
        ];
        let (label, gap) = (34u32, 16u32);
        let across = rows.iter().map(|(_, pages)| pages.len()).max().unwrap_or(1) as u32;
        let widest = rows.iter().map(|((w, _), _)| *w).max().unwrap_or(0);
        let sw = across * (widest + gap);
        let sh: u32 = rows.iter().map(|((_, h), _)| h + label + gap).sum();
        let mut sheet = vec![[16u8, 22, 20, 255]; (sw * sh) as usize];
        let mut titles = GlyphAtlas::new();
        let mut oy = 0u32;
        for ((w, h), pages) in &rows {
            for (k, (title, draw)) in pages.iter().enumerate() {
                let mut atlas = GlyphAtlas::new();
                let mut canvas = Canvas::new((*w, *h), &mut atlas);
                draw(&mut canvas);
                let instances = std::mem::take(&mut canvas.instances);
                let panels = std::mem::take(&mut canvas.panels);
                let mut frame = vec![[0u8, 0, 0, 255]; (w * h) as usize];
                crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, *w);
                let ox = k as u32 * (widest + gap);
                for y in 0..*h {
                    for x in 0..*w {
                        sheet[((oy + label + y) * sw + ox + x) as usize] =
                            frame[(y * w + x) as usize];
                    }
                }
                let mut text = Canvas::new((sw, sh), &mut titles);
                text.text(
                    [ox as f32 + 4.0, oy as f32 + 24.0],
                    18.0,
                    title,
                    [220, 220, 220, 255],
                    Align::Left,
                );
                let found = std::mem::take(&mut text.instances);
                let found_panels = std::mem::take(&mut text.panels);
                crate::instrument::rasterise(&found, &titles.texels, &found_panels, &mut sheet, sw);
            }
            oy += h + label + gap;
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(std::path::PathBuf::from(out).join("small-pages.png"), png).expect("a PNG");
    }

    /// **The own Mech and target panels' review**: the Catapult's own
    /// panel and a target's, intact, damaged (a torso's armour in the amber
    /// band, its rear in the red, an arm lost), and a Timber Wolf's ten
    /// weapons folded; each on a 1920 by 1080 frame over a daylit grey, the
    /// two corners cut out side by side. And the reference's situation (a
    /// Catapult, an enemy Catapult with the reference's six weapons, one
    /// lost) whole over nothing, premultiplied, to lay over it. Written to
    /// `MERCS_INSTRUMENT_OUT` as `mech-panels.png` and `mech-frame.png`;
    /// the silhouettes are the archive's where `MERCS_PRJ` names one.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_mech_panels_review() {
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let bytes = archive();
        let catapult_shape = archive_silhouette(bytes.as_deref(), "catapult");
        let wolf_shape = archive_silhouette(bytes.as_deref(), "timbrwlf");
        let (w, h) = (1920u32, 1080u32);
        let weapons = |names: &[(&str, bool)]| -> Vec<(String, bool)> {
            names.iter().map(|(n, l)| ((*n).to_owned(), *l)).collect()
        };
        let reference_weapons = weapons(&[
            ("M LASER", false),
            ("M LASER", true),
            ("AC/5", false),
            ("LRM 5", false),
            ("SRM 2", false),
            ("SRM 2", false),
        ]);
        fn own(shape: Option<&Silhouette>) -> Card<'_> {
            Card {
                silhouette: shape,
                posed: None,
                name: "CATAPULT".to_owned(),
                designation: Some("CPLT-C1".to_owned()),
                tons: Some(65),
                range: Some(RangeBand::Long),
                faction: None,
                rank: None,
                weapons: Vec::new(),
            }
        }
        let mut damaged = sections_at([1.0, 0.45, 0.8, 0.15, 1.0, 1.0, 0.5, 1.0]);
        damaged[2].rear_armour = 1.0;
        damaged[5].destroyed = true;
        let intact = sections_at([1.0; SECTIONS]);
        // A state: its title, and the own Mech's and the target's sections
        // and cards.
        type Sections = [SectionState; SECTIONS];
        let states: Vec<(&str, Sections, Card<'_>, Sections, Card<'_>)> = vec![
            (
                "INTACT",
                intact,
                own(catapult_shape.as_ref()),
                intact,
                Card {
                    silhouette: catapult_shape.as_ref(),
                    posed: None,
                    name: "CATAPULT".to_owned(),
                    designation: Some("CPLT-C1".to_owned()),
                    tons: Some(65),
                    range: None,
                    faction: None,
                    rank: None,
                    weapons: reference_weapons.clone(),
                },
            ),
            (
                "DAMAGED: LT YELLOW, RT RED, CT REAR RED, LEFT LEG YELLOW, RIGHT ARM LOST",
                damaged,
                own(catapult_shape.as_ref()),
                damaged,
                Card {
                    silhouette: catapult_shape.as_ref(),
                    posed: None,
                    name: "CATAPULT".to_owned(),
                    designation: Some("CPLT-C1".to_owned()),
                    tons: Some(65),
                    range: None,
                    faction: None,
                    rank: None,
                    weapons: weapons(&[
                        ("LRM 15", false),
                        ("LRM 15", false),
                        ("M LASER", false),
                        ("M LASER", false),
                        ("M LASER", true),
                        ("M LASER", true),
                    ]),
                },
            ),
            (
                "A TIMBER WOLF'S TEN WEAPONS, FOLDED",
                intact,
                own(catapult_shape.as_ref()),
                intact,
                Card {
                    silhouette: wolf_shape.as_ref(),
                    posed: None,
                    name: "TIMBER WOLF".to_owned(),
                    designation: Some("PRIME".to_owned()),
                    tons: Some(75),
                    range: None,
                    faction: None,
                    rank: None,
                    weapons: weapons(&[
                        ("ER L LASER", false),
                        ("ER L LASER", false),
                        ("ER M LASER", false),
                        ("ER M LASER", false),
                        ("M PULSE", false),
                        ("MG", false),
                        ("MG", false),
                        ("LRM 20", false),
                        ("LRM 20", false),
                        ("SRM 6", false),
                    ]),
                },
            ),
        ];
        // The corners: the own panel's and the target's.
        let (own_box, target_box) = (
            [20u32, 790u32, 440u32, 290u32],
            [1470u32, 20u32, 440u32, 250u32],
        );
        let label = 30u32;
        let (sw, sh) = (
            own_box[2] + target_box[2] + 10,
            (own_box[3] + label) * states.len() as u32,
        );
        let mut sheet = vec![[16u8, 22, 20, 255]; (sw * sh) as usize];
        let mut labels = GlyphAtlas::new();
        let render = |own_sections: [SectionState; SECTIONS],
                      own_card: &Card<'_>,
                      target_sections: [SectionState; SECTIONS],
                      target_card: &Card<'_>,
                      ground: [u8; 4]| {
            let mut hud = catapult();
            hud.sections = own_sections;
            hud.target = Some(mech_target(target_sections));
            let mut atlas = GlyphAtlas::new();
            let mut canvas = Canvas::new((w, h), &mut atlas);
            let mut pen = Pen {
                c: &mut canvas,
                s: 1.0,
            };
            own_mech(&mut pen, &hud, own_card);
            target_mech(&mut pen, &hud, target_card);
            let instances = std::mem::take(&mut canvas.instances);
            let panels = std::mem::take(&mut canvas.panels);
            let mut frame = vec![ground; (w * h) as usize];
            crate::instrument::rasterise(&instances, &atlas.texels, &panels, &mut frame, w);
            frame
        };
        for (k, (title, own_sections, own_card, target_sections, target_card)) in
            states.iter().enumerate()
        {
            let frame = render(
                *own_sections,
                own_card,
                *target_sections,
                target_card,
                [128, 132, 126, 255],
            );
            let oy = k as u32 * (own_box[3] + label);
            for (bx, (x0, y0, cw, ch)) in [
                (0u32, (own_box[0], own_box[1], own_box[2], own_box[3])),
                (
                    own_box[2] + 10,
                    (target_box[0], target_box[1], target_box[2], target_box[3]),
                ),
            ] {
                for y in 0..ch {
                    for x in 0..cw {
                        sheet[((oy + label + y) * sw + bx + x) as usize] =
                            frame[((y0 + y) * w + x0 + x) as usize];
                    }
                }
            }
            let mut text = Canvas::new((sw, sh), &mut labels);
            text.text(
                [10.0, oy as f32 + 22.0],
                18.0,
                title,
                [220, 220, 220, 255],
                Align::Left,
            );
            let found = std::mem::take(&mut text.instances);
            let found_panels = std::mem::take(&mut text.panels);
            crate::instrument::rasterise(&found, &labels.texels, &found_panels, &mut sheet, sw);
        }
        let png = mercs_render::png::encode_rgba(sw, sh, &sheet);
        std::fs::write(
            std::path::PathBuf::from(out.clone()).join("mech-panels.png"),
            png,
        )
        .expect("a PNG");
        let (_, own_sections, own_card, target_sections, target_card) = &states[0];
        let frame = render(
            *own_sections,
            own_card,
            *target_sections,
            target_card,
            [0, 0, 0, 0],
        );
        let png = mercs_render::png::encode_rgba(w, h, &frame);
        std::fs::write(std::path::PathBuf::from(out).join("mech-frame.png"), png).expect("a PNG");
    }

    /// **The atlas holds the whole HUD**: every element and both Mech
    /// panels, drawn frame after frame on one atlas as the client does, the
    /// compass turning a full circle (its numbers at every fraction of a
    /// pixel), never fills and starts over, which would draw a frame from
    /// texels already replaced; and fills less than half of it, the rest
    /// the cockpit's screens'.
    #[test]
    fn the_atlas_holds_the_whole_hud() {
        use mercs_render::hud::LanceOrder::Formation;
        let shape = crate::mech_silhouette::build(
            &[
                ([[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 4.0, 0.0]], 2),
                ([[1.2, 1.0, 0.0], [2.0, 1.0, 0.0], [1.6, 3.0, 0.0]], 4),
                ([[-2.0, 1.0, 0.0], [-1.2, 1.0, 0.0], [-1.6, 3.0, 0.0]], 5),
            ],
            9,
        )
        .expect("a silhouette");
        let card = || Card {
            silhouette: Some(&shape),
            posed: None,
            name: "CATAPULT".to_owned(),
            designation: Some("CPLT-C1".to_owned()),
            tons: Some(65),
            range: Some(RangeBand::Long),
            faction: None,
            rank: None,
            weapons: vec![("LRM 15".to_owned(), false), ("M LASER".to_owned(), true)],
        };
        let mechs = Mechs {
            own: Some(card()),
            target: Some(card()),
            lance: Vec::new(),
            ground: None,
            own_weapons: Vec::new(),
        };
        let mut hud = with_lance(&[("JM6-S", "Freeman", 0.95, Formation, false, false)]);
        hud.weapons = catapult().weapons;
        hud.target = Some(mech_target(sections_at([0.7; SECTIONS])));
        hud.objectives = Some(Default::default());
        let mut atlas = GlyphAtlas::new();
        for tick in 0..240 {
            hud.heading_degrees = tick as f32 * 1.5;
            let mut canvas = Canvas::new((1920, 1080), &mut atlas);
            draw(&mut canvas, &hud, tick, &mechs);
        }
        assert_eq!(atlas.restarts, 0);
        // And leaves the cockpit's screens, which share it, half of it.
        println!(
            "the HUD fills {:.0}% of the glyph atlas",
            atlas.filled() * 100.0
        );
        assert!(atlas.filled() < 0.5, "{}", atlas.filled());
    }

    // ------------------------------------------------- a net game's lines

    /// **A HUD with every element up** for the net lines' tests: a lance
    /// with objectives, the Catapult's weapons, a target, a missile coming
    /// and an AI's lock (MISSILE and LOCKED ON stacked), the heat past
    /// shutdown's warning; the target's box off the frame's elements (it is
    /// a mark on the world, not an element). Its kills line `kills`.
    fn net_review_hud(kills: Option<i32>) -> HudState {
        use mercs_render::hud::{Incoming, LanceOrder::Formation};
        let mut hud = with_lance(&[
            ("Centurion", "Vasquez", 0.92, Formation, false, false),
            ("JagerMech", "Okafor", 0.8, Formation, true, false),
            ("Firestarter", "Lindqvist", 0.96, Formation, false, false),
        ]);
        hud.weapons = catapult().weapons;
        hud.heat = 88.0;
        hud.heat_warning = HeatWarning::Imminent;
        hud.shutdown_in_s = Some(2.5);
        let mut target = mech_target(sections_at([0.7; SECTIONS]));
        target.screen = None;
        hud.target = Some(target);
        hud.objectives = Some(Default::default());
        let (east, north) = legs_point(-40.0, 400.0);
        hud.incoming[0] = Some(Incoming {
            east,
            north,
            distance: 400.0 * mercs_sim::audio::UNITS_PER_METRE,
        });
        hud.locked_on = Some(legs_point(30.0, 600.0).into());
        hud.kills = kills;
        hud
    }

    /// The bar's two lines on `hud`.
    fn with_bar(mut hud: HudState, top: Option<&str>, bottom: Option<&str>) -> HudState {
        for (slot, line) in [top, bottom].into_iter().enumerate() {
            if let Some(line) = line {
                hud.messages.set(slot, line);
            }
        }
        hud
    }

    /// The longest result a match can end on: sixteen pilots.
    const SIXTEEN: &str = "You win with 3. Bot1 2, Bot2 2, Bot3 1, Bot4 1, Bot5 0, Bot6 0, \
        Bot7 0, Bot8 0, Bot9 0, Bot10 0, Bot11 0, Bot12 0, Bot13 0, Bot14 0, Bot15 0.";

    /// A card for both Mech panels.
    fn net_review_card(shape: &Silhouette) -> Card<'_> {
        Card {
            silhouette: Some(shape),
            posed: None,
            name: "CATAPULT".to_owned(),
            designation: Some("CPLT-C1".to_owned()),
            tons: Some(65),
            range: Some(RangeBand::Long),
            faction: None,
            rank: None,
            weapons: vec![("LRM 15".to_owned(), false), ("M LASER".to_owned(), true)],
        }
    }

    fn net_review_shape() -> Silhouette {
        crate::mech_silhouette::build(
            &[
                ([[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 4.0, 0.0]], 2),
                ([[1.2, 1.0, 0.0], [2.0, 1.0, 0.0], [1.6, 3.0, 0.0]], 4),
                ([[-2.0, 1.0, 0.0], [-1.2, 1.0, 0.0], [-1.6, 3.0, 0.0]], 5),
            ],
            9,
        )
        .expect("a silhouette")
    }

    /// What the net lines alone draw at `place` on a frame of `size`.
    fn net_lines_alone(
        size: (u32, u32),
        hud: &HudState,
        place: net_lines::Place,
        atlas: &mut GlyphAtlas,
    ) -> Vec<[f32; 4]> {
        let mut canvas = Canvas::new(size, atlas);
        let mut pen = Pen {
            c: &mut canvas,
            s: size.1 as f32 / 1080.0,
        };
        net_lines::draw(&mut pen, hud, place);
        canvas.instances.iter().map(|i| i.quad).collect()
    }

    fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
    }

    /// **A net game's lines collide with no element** (ADR 0134): at every
    /// frame size the client offers, in both cockpit modes with the mode's
    /// indicator up, both Mech cards, the lance list and its objectives,
    /// the weapons table, MISSILE and LOCKED ON stacked and SHUTDOWN, no
    /// instance the lines draw (the kills, the match's end over a
    /// sixteen-pilot result) meets an instance of the HUD's; and they stay
    /// inside the frame. The
    /// control: the recovered bar's top row, where the lines were, meets
    /// the compass at every size.
    #[test]
    fn a_net_games_lines_collide_with_no_element() {
        let shape = net_review_shape();
        let mechs = Mechs {
            own: Some(net_review_card(&shape)),
            target: Some(net_review_card(&shape)),
            lance: Vec::new(),
            ground: None,
            own_weapons: Vec::new(),
        };
        let lines = with_bar(
            net_review_hud(Some(12)),
            Some("The match is over: the host ended it."),
            Some(SIXTEEN),
        );
        let mut atlas = GlyphAtlas::new();
        for (w, h) in crate::graphics_settings::RESOLUTIONS {
            for (placement, mode) in [
                (Placement::ACTIVE, Mode::Active),
                (Placement::QUIET, Mode::Quiet),
            ] {
                // Both phases of the blink, MISSILE and SHUTDOWN on and off.
                for tick in [0, 45] {
                    let mut canvas = Canvas::new((w, h), &mut atlas);
                    let cockpit = Cockpit {
                        placement,
                        indicator: Some(mode),
                        boot: None,
                    };
                    draw_placed(&mut canvas, &net_review_hud(None), tick, &mechs, cockpit);
                    let elements: Vec<[f32; 4]> = canvas.instances.iter().map(|i| i.quad).collect();
                    drop(canvas);
                    assert!(elements.len() > 200, "{w}x{h}: {} drawn", elements.len());
                    // The control: the bar's top row was over the compass.
                    let bar = [0.0, 0.0, w as f32, 30.0 * h as f32 / 1080.0];
                    assert!(
                        elements.iter().any(|e| overlaps(*e, bar)),
                        "{w}x{h}: the control met nothing"
                    );
                    {
                        let place = net_lines::Place::UnderCompass;
                        let drawn = net_lines_alone((w, h), &lines, place, &mut atlas);
                        assert!(drawn.len() > 20, "{w}x{h} {place:?}: {} drawn", drawn.len());
                        for d in &drawn {
                            assert!(
                                d[0] >= 0.0 && d[2] <= w as f32 && d[1] >= 0.0 && d[3] <= h as f32,
                                "{w}x{h} {place:?}: {d:?} off the frame"
                            );
                            if let Some(e) = elements.iter().find(|e| overlaps(**e, *d)) {
                                panic!(
                                    "{w}x{h} {mode:?} tick {tick} {place:?}: the lines' {d:?} meets {e:?}"
                                );
                            }
                        }
                        for r in net_lines::widest_rects((w, h), place) {
                            if let Some(e) = elements.iter().find(|e| overlaps(**e, r)) {
                                panic!(
                                    "{w}x{h} {mode:?} tick {tick} {place:?}: the widest line {r:?} meets {e:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    /// **Only a net game draws them, and only where they are placed**: no
    /// kills line (single player) draws nothing, lines or not; the bar's
    /// place draws nothing; a net game with no line up draws its kills.
    #[test]
    fn the_net_lines_are_a_net_games_alone() {
        let mut atlas = GlyphAtlas::new();
        let size = (1920, 1080);
        let single = with_bar(net_review_hud(None), Some("Powering up..."), Some("Target"));
        for place in [net_lines::Place::UnderCompass, net_lines::Place::Bar] {
            assert!(net_lines_alone(size, &single, place, &mut atlas).is_empty());
        }
        let net = with_bar(
            net_review_hud(Some(1)),
            Some("'Bot1' exited the game."),
            None,
        );
        assert!(net_lines_alone(size, &net, net_lines::Place::Bar, &mut atlas).is_empty());
        let kills_only = net_lines_alone(
            size,
            &net_review_hud(Some(1)),
            net_lines::Place::UnderCompass,
            &mut atlas,
        );
        let with_line = net_lines_alone(size, &net, net_lines::Place::UnderCompass, &mut atlas);
        assert!(!kills_only.is_empty());
        assert!(with_line.len() > kills_only.len());
        // The kills' row ends over the first line's.
        let foot = kills_only.iter().map(|q| q[3]).fold(0.0, f32::max);
        assert!(foot <= 180.0, "{foot}");
        // His Mech down: the lines stay, the kills go, as element 29 does.
        let dead = HudState {
            lifecycle: mercs_render::hud::Lifecycle::Dead,
            ..net
        };
        let down = net_lines_alone(size, &dead, net_lines::Place::UnderCompass, &mut atlas);
        assert_eq!(down.len(), with_line.len() - kills_only.len());
        assert!(down.iter().all(|q| q[1] > 180.0), "{down:?}");
    }

    /// **The recovered HUD leaves them to the Enhanced** (ADR 0134): under
    /// the Enhanced HUD its bar and kills line are emptied, unless the bar
    /// keeps them (`MERCS_NET_LINES=bar`); under the recovered HUD nothing
    /// changes.
    #[test]
    fn the_recovered_hud_leaves_the_net_lines_to_the_enhanced() {
        use net_lines::{Place, recovered};
        let mut hud = with_bar(
            net_review_hud(Some(2)),
            Some("The match is over."),
            Some("You win."),
        );
        hud.enhanced = true;
        let left = recovered(&hud, Place::UnderCompass);
        assert_eq!(left.kills, None);
        assert!((0..2).all(|slot| left.messages.line(slot).is_none()));
        let kept = recovered(&hud, Place::Bar);
        assert_eq!(kept.kills, Some(2));
        assert!(kept.messages.line(1).is_some());
        hud.enhanced = false;
        let classic = recovered(&hud, Place::UnderCompass);
        assert_eq!(classic.kills, Some(2));
        assert!(classic.messages.line(0).is_some() && classic.messages.line(1).is_some());
        assert_eq!(Place::of(None), Place::UnderCompass);
        assert_eq!(Place::of(Some(" Bar ")), Place::Bar);
        assert_eq!(Place::of(Some("bar")), Place::Bar);
        assert_eq!(Place::of(Some("anything")), Place::UnderCompass);
    }

    /// **In a headset they ride the compass's plane** (N20's groups): the
    /// lines are the canvas's first instances and a compass group holds
    /// them, beside the compass's own; without a kills line no such group.
    #[test]
    fn in_a_headset_the_net_lines_ride_the_compass() {
        let mut atlas = GlyphAtlas::new();
        let cockpit = Cockpit {
            placement: Placement::ACTIVE,
            indicator: None,
            boot: None,
        };
        let net = with_bar(
            net_review_hud(Some(1)),
            Some("'Bot1' exited the game."),
            None,
        );
        let mut canvas = Canvas::new(crate::vr_hud::CANVAS, &mut atlas);
        let groups = draw_vr_grouped(&mut canvas, &net, 0, &Mechs::default(), cockpit, true);
        let compass: Vec<_> = groups
            .iter()
            .filter(|g| g.element == Element::Compass)
            .collect();
        assert_eq!(compass.len(), 2, "{groups:?}");
        assert_eq!(compass[0].start, 0);
        assert!(compass[0].end > 4);
        drop(canvas);
        let mut canvas = Canvas::new(crate::vr_hud::CANVAS, &mut atlas);
        let groups = draw_vr_grouped(
            &mut canvas,
            &net_review_hud(None),
            0,
            &Mechs::default(),
            cockpit,
            true,
        );
        assert_eq!(
            groups
                .iter()
                .filter(|g| g.element == Element::Compass)
                .count(),
            1
        );
    }

    /// **The net lines' review**: the HUD in both cockpit modes at three
    /// frame sizes over a daylit grey, a mid-game notice, the kills alone,
    /// and the match's end. Written to `MERCS_INSTRUMENT_OUT` as
    /// `net-lines-<w>x<h>-<mode>.png`, a strip of the three moments each.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes the review's picture; set MERCS_INSTRUMENT_OUT"]
    fn the_net_lines_review() {
        let Some(out) = std::env::var_os("MERCS_INSTRUMENT_OUT") else {
            return;
        };
        let shape = net_review_shape();
        let mechs = Mechs {
            own: Some(net_review_card(&shape)),
            target: Some(net_review_card(&shape)),
            lance: Vec::new(),
            ground: None,
            own_weapons: Vec::new(),
        };
        let mut calm = net_review_hud(Some(0));
        calm.heat = 40.0;
        calm.heat_warning = HeatWarning::None;
        calm.shutdown_in_s = None;
        calm.incoming = [None; mercs_render::hud::INCOMING];
        calm.locked_on = None;
        let moments = [
            with_bar(calm, Some("'Bot1' exited the game."), None),
            HudState {
                kills: Some(1),
                ..calm
            },
            with_bar(
                HudState {
                    kills: Some(1),
                    ..calm
                },
                Some("The match is over: the host ended it."),
                Some("You win with 1. Bot1 0, Bot2 0, Bot3 0."),
            ),
        ];
        for (w, h) in [(1920u32, 1080u32), (1280, 800), (960, 600)] {
            for (placement, name) in [(Placement::ACTIVE, "active"), (Placement::QUIET, "quiet")] {
                {
                    let place = net_lines::Place::UnderCompass;
                    let mut sheet = vec![[0u8, 0, 0, 255]; (w * h * 3) as usize];
                    for (k, hud) in moments.iter().enumerate() {
                        let mut atlas = GlyphAtlas::new();
                        let mut canvas = Canvas::new((w, h), &mut atlas);
                        let cockpit = Cockpit {
                            placement,
                            indicator: None,
                            boot: None,
                        };
                        let elements = HudState {
                            kills: None,
                            ..*hud
                        };
                        draw_placed(&mut canvas, &elements, 0, &mechs, cockpit);
                        let mut pen = Pen {
                            c: &mut canvas,
                            s: h as f32 / 1080.0,
                        };
                        net_lines::draw(&mut pen, hud, place);
                        let instances = std::mem::take(&mut canvas.instances);
                        let panels = std::mem::take(&mut canvas.panels);
                        let mut frame = vec![[128u8, 132, 126, 255]; (w * h) as usize];
                        crate::instrument::rasterise(
                            &instances,
                            &atlas.texels,
                            &panels,
                            &mut frame,
                            w,
                        );
                        let at = (k as u32 * h * w) as usize;
                        sheet[at..at + (w * h) as usize].copy_from_slice(&frame);
                    }
                    let png = mercs_render::png::encode_rgba(w, h * 3, &sheet);
                    let file = format!("net-lines-{w}x{h}-{name}.png");
                    std::fs::write(std::path::PathBuf::from(out.clone()).join(file), png)
                        .expect("a PNG");
                }
            }
        }
    }
}
