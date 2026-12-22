//! **The displays over a Clan cockpit's window** (`SCREEN_over_left`,
//! `SCREEN_over_centre`, `SCREEN_over_right`; the Warhawk's, the owner,
//! 2026-12-22: "I would like to have a few displays present in the section
//! above", and of the kit's three designs, 2026-12-23: "Go with the
//! keystone, build the working pages"). The band below shows the Mech, the
//! map and the target; these show what no page of it does: **each arm's
//! weapons recharging, on that arm's own side**, and between them **what
//! stands all round the Mech**, seen from above, its torso over its legs,
//! with the heat and what the next salvo adds to it.
//!
//! The figure in the middle is the pilot's own Mech from above (the owner:
//! "can we have the white mech silhouette in the centre of the keystone
//! display look like a warhawk from above?"), cut from its model
//! (`mech_silhouette::Silhouette::plan_at`; the remade one where he flies
//! it), so another chassis given this display shows its own.
//!
//! The kit's other two designs (`cockpit_kit.OVERHEAD`: `hoods`, `ribbon`)
//! have no pages yet, and a package naming one is refused
//! (`remake_cockpit::ClanOverhead`).

use super::{
    AMBER, BACK, BLUE, DIM, FAINT, GREEN, INK, LINE, LOOK, Part, Pen, RED, WHITE, YELLOW, blink_of,
    heat_colour, heat_critical, heat_share, pen, q, shade,
};
use crate::cockpit_instruments::{Readings, weapon_label};
use crate::enhanced_hud::{Arm, Mechs, WeaponFigures, in_group, target_metres};
use crate::instrument::{Align, Canvas, Panel};
use crate::mech_silhouette::{LEGS, PLAN_REACH, Silhouette};
use mercs_render::hud::{HudState, Relation, TargetKind, WeaponPhase, WeaponState};

/// **The pages' own units**, 20 to the kit's one, as the brow's
/// (`BROW_SCOPE`): a wing of the keystone, 17.6 by 6.4.
pub const ARM_PAGE: [f32; 2] = [352.0, 128.0];
/// Its middle, 24.8 by 12.3.
pub const SCOPE_PAGE: [f32; 2] = [496.0, 246.0];
/// The most weapons a wing lists; the rest are counted.
const ROWS: usize = 4;

/// A size whose capitals stand `cap` of the page's units high: the kit's
/// faces were drawn by their capitals.
fn capitals(p: &Pen<'_, '_>, cap: f32) -> f32 {
    cap * 100.0 / p.c.atlas.cap_height(100.0)
}

// ---------------------------------------------------------------- an arm

/// **What a weapon is doing**, as its bar shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Charge {
    Ready,
    Firing,
    /// The share of its recycle run ([`q`]'s steps), and tenths of a second
    /// still to run.
    Filling(i32, i32),
    Empty,
    Lost,
}

fn charge_of(w: &WeaponState) -> Charge {
    if w.destroyed {
        Charge::Lost
    } else if w.rounds == Some(0) {
        Charge::Empty
    } else {
        match w.phase {
            WeaponPhase::Firing => Charge::Firing,
            WeaponPhase::Recycling => Charge::Filling(
                q(w.recycle_spent.clamp(0.0, 1.0)),
                (w.recycle_left_s.max(0.0) * 10.0).ceil() as i32,
            ),
            _ => Charge::Ready,
        }
    }
}

/// **A wing's view**: an arm's weapons in the order the Mech carries them,
/// which is the order they take its barrels in (`remake::barrel_of`): the
/// Warhawk's first the upper, outer one.
#[derive(Debug, Clone, PartialEq)]
pub struct ArmView {
    left: bool,
    dim: bool,
    rows: Vec<(String, Charge, Option<i32>)>,
    more: usize,
    /// The target's range over the arm's reach, metres, and whether any of
    /// the arm's live weapons is offered it there.
    range: Option<(i32, bool)>,
    reach: Option<i32>,
}

#[must_use]
pub fn arm_view(part: Part, r: &Readings, mechs: &Mechs<'_>) -> ArmView {
    let left = part != Part::Right;
    let arm = if left { Arm::Left } else { Arm::Right };
    let mut weapons: Vec<&WeaponState> = r
        .hud
        .weapons
        .iter()
        .filter(|w| {
            w.present
                && mechs
                    .own_weapons
                    .iter()
                    .any(|f| f.slot == w.slot && f.arm == Some(arm))
        })
        .collect();
    weapons.sort_by_key(|w| w.slot);
    let live = || {
        weapons
            .iter()
            .filter(|w| !w.destroyed && w.rounds != Some(0))
    };
    let reach = live().map(|w| w.band_m[1]).reduce(f32::max);
    ArmView {
        left,
        dim: r.dim,
        rows: weapons
            .iter()
            .take(ROWS)
            .map(|w| (weapon_label(&w.name), charge_of(w), w.rounds))
            .collect(),
        more: weapons.len().saturating_sub(ROWS),
        range: target_metres(&r.hud).map(|d| {
            (
                d.round() as i32,
                live().any(|w| d >= w.band_m[0] && d <= w.band_m[1]),
            )
        }),
        reach: reach.map(|m| m.round() as i32),
    }
}

/// **An arm's page**: its name by the middle, its weapons' (where they are
/// all one kind) outward of it, a bar each under them, stepped outward as
/// the Warhawk's upper barrel stands outside its lower, and at the foot the
/// target's range over the arm's reach. The glass cuts the page's outer top
/// corner (66 in and down).
pub fn arm(c: &mut Canvas<'_>, v: &ArmView) {
    let [w, h] = ARM_PAGE;
    let mut p = pen(c, w, v.dim);
    grid(&mut p, w, h);
    p.corners([6.0, 6.0, w - 6.0, h - 6.0], 14.0, 1.8);
    // Drawn for the left arm; the right's is its mirror.
    let x = |x: f32| if v.left { x } else { w - x };
    let (inward, outward) = if v.left {
        (Align::Right, Align::Left)
    } else {
        (Align::Left, Align::Right)
    };
    let (inner, outer) = (w - 16.0, 16.0);
    let title = capitals(&p, 17.0);
    let name = if v.left { "LEFT ARM" } else { "RIGHT ARM" };
    p.text([x(inner), 29.0], title, name, INK, inward);
    let foot = [x(inner), h - 9.0];
    let small = capitals(&p, 14.5);
    if v.rows.is_empty() {
        p.text([x(outer + 8.0), 74.0], small, "NO WEAPONS", DIM, outward);
        return;
    }
    let one_kind = v.rows.iter().all(|row| row.0 == v.rows[0].0) && v.more == 0;
    if one_kind {
        let room = inner - (outer + 56.0) - p.width(title, name) - 12.0;
        let size = capitals(&p, 16.0);
        p.fitted(
            [x(outer + 56.0), 29.0],
            size,
            &v.rows[0].0,
            room,
            WHITE,
            outward,
        );
    }
    let rows = v.rows.len() as f32;
    let (top, bottom, gap) = (37.0, 100.0, 4.0);
    // Two rows as the kit drew them, 26 high; fewer do not grow past that.
    let high = ((bottom - top - gap * (rows - 1.0)) / rows).min(26.0);
    let wide = inner - outer - 30.0;
    for (k, (weapon, charge, rounds)) in v.rows.iter().enumerate() {
        let step = if v.rows.len() > 1 {
            30.0 * k as f32 / (rows - 1.0)
        } else {
            0.0
        };
        let (a, b) = (x(outer + step), x(outer + step + wide));
        let y = top + k as f32 * (high + gap);
        let r = [a.min(b), y, a.max(b), y + high];
        let (colour, share, word) = match *charge {
            Charge::Ready => (BLUE, 1.0, "READY".to_owned()),
            Charge::Firing => (WHITE, 1.0, "FIRING".to_owned()),
            Charge::Filling(spent, tenths) => (
                AMBER,
                spent as f32 / 200.0,
                format!("{}.{} S", tenths / 10, tenths % 10),
            ),
            Charge::Empty => (RED, 0.0, "EMPTY".to_owned()),
            Charge::Lost => (RED, 0.0, "LOST".to_owned()),
        };
        p.fill(r, 3.0, FAINT);
        let inside = [r[0] + 3.0, r[1] + 3.0, r[2] - 3.0, r[3] - 3.0];
        p.fill(
            [
                inside[0],
                inside[1],
                inside[0] + (inside[2] - inside[0]) * share,
                inside[3],
            ],
            2.0,
            shade(colour, 0.5),
        );
        let edge = if share >= 1.0 { 1.0 } else { 0.7 };
        p.frame(r, 2.0, 3.0, shade(colour, edge));
        let words = match (one_kind, rounds) {
            (true, None) => word,
            (true, Some(n)) => format!("{word}  {n}"),
            (false, None) => format!("{weapon}  {word}"),
            (false, Some(n)) => format!("{weapon}  {word}  {n}"),
        };
        let cap = (high * 0.6).min(15.0);
        let size = capitals(&p, cap);
        p.fitted(
            [(r[0] + r[2]) / 2.0, y + (high + cap) / 2.0],
            size,
            &words,
            wide - 16.0,
            if matches!(charge, Charge::Lost | Charge::Empty) {
                RED
            } else {
                WHITE
            },
            Align::Centre,
        );
    }
    let (words, colour) = match (v.range, v.reach) {
        (_, None) => ("NO LIVE WEAPON".to_owned(), RED),
        (Some((d, within)), Some(reach)) => (
            format!("TGT  {d} / {reach} M"),
            if within { GREEN } else { AMBER },
        ),
        (None, Some(reach)) => (format!("REACH  {reach} M"), shade(INK, 0.7)),
    };
    p.text(foot, small, &words, colour, inward);
    if v.more > 0 {
        let more = format!("+{} MORE", v.more);
        p.text([x(outer + 8.0), h - 9.0], small, &more, INK, outward);
    }
}

fn grid(p: &mut Pen<'_, '_>, w: f32, h: f32) {
    let mut x = 30.0;
    while x < w {
        p.line([x, 0.0], [x, h], 0.6, FAINT);
        x += 30.0;
    }
    let mut y = 30.0;
    while y < h {
        p.line([0.0, y], [w, y], 0.6, FAINT);
        y += 30.0;
    }
}

// ------------------------------------------------------------- all round

/// **What the next pull of the trigger adds to the heat**: the volleys of
/// the selected weapon's group that are ready now, or in chain fire
/// (`RULE` 135) the one weapon whose turn it is. The group is the one the
/// HUD's lines mark: the grid cursor's under `RULE` 142, else the selected
/// weapon's.
fn salvo_heat(hud: &HudState, figures: &[WeaponFigures]) -> f32 {
    let selected = hud.weapons.iter().find(|w| w.present && w.selected);
    let Some(group) = hud
        .group_cell
        .map(|(_, group)| group)
        .or_else(|| selected.map(|w| w.group))
    else {
        return 0.0;
    };
    let heat = |w: &WeaponState| {
        figures
            .iter()
            .find(|f| f.slot == w.slot)
            .map_or(0.0, |f| f.heat)
    };
    let ready = |w: &&WeaponState| {
        w.present && !w.destroyed && w.rounds != Some(0) && w.ready && in_group(hud, w, group)
    };
    let chain = hud
        .group_fire_by_group
        .is_some_and(|modes| !modes[usize::from(group).min(modes.len() - 1)]);
    if chain {
        return selected
            .filter(ready)
            .or_else(|| hud.weapons.iter().filter(ready).min_by_key(|w| w.slot))
            .map_or(0.0, heat);
    }
    hud.weapons.iter().filter(ready).map(heat).sum()
}

/// A contact on the scope: its place from the middle, page units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Contact {
    at: [i32; 2],
    relation: Relation,
    target: bool,
    /// A Mech or a vehicle, not a structure.
    moves: bool,
}

/// **The middle's view**: the torso's turn off the legs, what stands round
/// the Mech within the radar's reach, the bearings missiles come on, and
/// the heat, all by the torso, which faces up the page.
#[derive(Debug, Clone, PartialEq)]
pub struct ScopeView {
    dim: bool,
    twist: i32,
    contacts: Vec<Contact>,
    /// Each missile's bearing off the torso, degrees to its right.
    missiles: Vec<i32>,
    heat: i32,
    salvo: i32,
    critical: bool,
    blink: bool,
    /// The own Mech's outline it shows ([`Silhouette::key`]).
    figure: Option<u64>,
}

#[must_use]
pub fn scope_view(r: &Readings, mechs: &Mechs<'_>) -> ScopeView {
    let hud = &r.hud;
    let turned = crate::enhanced_hud::torso_frame(hud);
    let reach = (hud.radar_range / 2.0).max(1.0);
    let critical = heat_critical(hud.heat);
    let missiles: Vec<i32> = hud
        .incoming
        .iter()
        .flatten()
        .map(|m| (m.east.atan2(m.north).to_degrees() + hud.torso_twist_degrees).round() as i32)
        .collect();
    ScopeView {
        dim: r.dim,
        twist: hud.torso_twist_degrees.round() as i32,
        contacts: turned
            .contacts
            .iter()
            .flatten()
            .map(|c| (c, c.east.hypot(c.north)))
            .filter(|(_, range)| *range <= reach)
            .map(|(c, range)| Contact {
                at: {
                    let out = (CLEAR + (RING - CLEAR) * range / reach) / range.max(1.0);
                    [
                        (c.east * out).round() as i32,
                        (-c.north * out).round() as i32,
                    ]
                },
                relation: c.relation,
                target: c.is_target,
                moves: c.kind == TargetKind::Actor,
            })
            .collect(),
        blink: (critical || !missiles.is_empty()) && blink_of(r),
        missiles,
        heat: hud.heat.max(0.0).round() as i32,
        salvo: salvo_heat(hud, &mechs.own_weapons).round() as i32,
        critical,
        figure: own_outline(mechs).map(|s| s.key),
    }
}

/// The own Mech's outlines, where its model gave any.
#[must_use]
pub fn own_outline<'m>(mechs: &Mechs<'m>) -> Option<&'m Silhouette> {
    mechs.own.as_ref().and_then(|card| card.silhouette)
}

/// The ring's radius (the radar's reach), its middle, and how far from it
/// the figure's furthest point stands.
const RING: f32 = 108.0;
const MIDDLE: [f32; 2] = [SCOPE_PAGE[0] / 2.0, 126.0];
const FIGURE: f32 = 62.0;
/// **Where the scope's ranges begin**: just clear of the figure, so what
/// stands close is beside the Mech and not drawn over it (a target at 100 m
/// stood on its back in the first build). Bearings are true; a range runs
/// from here at nothing to the ring at the radar's reach.
const CLEAR: f32 = 68.0;
/// The inner ring, half the radar's reach.
const INNER: f32 = (CLEAR + RING) / 2.0;
/// The heat's arc up the ring's left, radians clockwise of up: its foot,
/// how far it runs to a heat of 100, and its radius.
const ARC_FOOT: f32 = -148.0 / 180.0 * std::f32::consts::PI;
const ARC_RUN: f32 = 116.0 / 180.0 * std::f32::consts::PI;
const ARC: f32 = RING + 20.0;

/// **The middle's page**: the ring with the window's own view marked on it,
/// the Mech from above in the middle, the contacts round it, a red arc on
/// the rim where missiles come from; up the left the heat, the salvo's
/// after it, and marks where the game reacts (40, 65 and 80,
/// `HEAT_THRESHOLDS`); at the top right the torso's turn.
pub fn scope(c: &mut Canvas<'_>, v: &ScopeView, outline: Option<&Silhouette>) {
    let [w, h] = SCOPE_PAGE;
    let mut p = pen(c, w, v.dim);
    grid(&mut p, w, h);
    p.poly(&[[20.0, 6.0], [6.0, 6.0], [6.0, 20.0]], 1.8, LINE, false);
    p.poly(
        &[[w - 20.0, 6.0], [w - 6.0, 6.0], [w - 6.0, 20.0]],
        1.8,
        LINE,
        false,
    );
    let [mx, my] = MIDDLE;
    let tau = std::f32::consts::TAU;
    let on = |bearing: f32, radius: f32| {
        let a = bearing.to_radians();
        [mx + radius * a.sin(), my - radius * a.cos()]
    };
    p.arc(MIDDLE, RING, 1.6, 0.0, tau, LINE);
    p.arc(MIDDLE, INNER, 1.6, 0.0, tau, shade(LINE, 0.55));
    for k in 0..12 {
        let bearing = k as f32 * 30.0;
        p.line(on(bearing, RING - 9.0), on(bearing, RING), 1.6, LINE);
    }
    for side in [-45.0, 45.0] {
        p.line(on(side, INNER), on(side, RING), 1.8, shade(LINE, 0.8));
    }
    figure(&mut p, v.twist as f32, outline);
    for contact in &v.contacts {
        let (x, y) = (mx + contact.at[0] as f32, my + contact.at[1] as f32);
        let colour = match contact.relation {
            Relation::Enemy => RED,
            Relation::Friendly => BLUE,
            Relation::Neutral => INK,
        };
        if contact.moves {
            p.poly(
                &[[x, y - 9.0], [x - 8.0, y + 7.0], [x + 8.0, y + 7.0]],
                2.6,
                colour,
                true,
            );
        } else {
            p.frame(
                [x - 4.0, y - 4.0, x + 4.0, y + 4.0],
                1.8,
                0.0,
                shade(colour, 0.7),
            );
        }
        if contact.target {
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                p.poly(
                    &[
                        [x + 7.0 * sx, y + 15.0 * sy],
                        [x + 15.0 * sx, y + 15.0 * sy],
                        [x + 15.0 * sx, y + 7.0 * sy],
                    ],
                    2.4,
                    AMBER,
                    false,
                );
            }
        }
    }
    let warning = if v.blink { RED } else { shade(RED, 0.55) };
    for bearing in &v.missiles {
        let half = 14.0f32.to_radians();
        let a = (*bearing as f32).to_radians();
        p.arc(MIDDLE, RING, 8.4, a - half, 2.0 * half, warning);
    }
    // The heat.
    let share = heat_share(v.heat as f32);
    let after = v.heat + v.salvo;
    let run = |from: f32, to: f32| (ARC_FOOT + ARC_RUN * from, ARC_RUN * (to - from));
    let (start, sweep) = run(0.0, 1.0);
    p.arc(MIDDLE, ARC, 14.0, start, sweep, DIM);
    let reached = heat_share(after as f32);
    let landing = if heat_critical(after as f32) {
        RED
    } else {
        match heat_colour(reached, LOOK) {
            BLUE => INK,
            hotter => hotter,
        }
    };
    if reached > share {
        let (start, sweep) = run(share, reached);
        p.arc(MIDDLE, ARC, 11.0, start, sweep, shade(landing, 0.45));
    }
    let now = if v.critical {
        RED
    } else {
        heat_colour(share, LOOK)
    };
    if share > 0.0 && (!v.critical || v.blink) {
        let (start, sweep) = run(0.0, share);
        p.arc(MIDDLE, ARC, 11.0, start, sweep, now);
    }
    for (threshold, colour) in mercs_render::hud::HEAT_THRESHOLDS
        .iter()
        .zip([INK, YELLOW, RED])
    {
        let a = (ARC_FOOT + ARC_RUN * heat_share(*threshold)).to_degrees();
        p.line(on(a, ARC - 11.0), on(a, ARC + 11.0), 3.0, colour);
    }
    let (label, value) = (capitals(&p, 15.0), capitals(&p, 21.0));
    p.text([16.0, 29.0], label, "HEAT", INK, Align::Left);
    let ink = if v.critical { RED } else { WHITE };
    p.text([16.0, 58.0], value, &v.heat.to_string(), ink, Align::Left);
    if v.salvo > 0 {
        let size = capitals(&p, 19.0);
        let words = format!("+{}", v.salvo);
        p.text([16.0, 86.0], size, &words, landing, Align::Left);
    }
    p.text([w - 16.0, 29.0], label, "TORSO", INK, Align::Right);
    let turn = match v.twist {
        0 => "0".to_owned(),
        t if t > 0 => format!("L {t}"),
        t => format!("R {}", -t),
    };
    p.text([w - 16.0, 58.0], value, &turn, WHITE, Align::Right);
}

/// **The own Mech from above**, its torso and arms up the page in white and
/// its legs under them in blue, turned as far as the torso is off them (to
/// the right of a torso turned left), an arrow the way they face. A Mech
/// whose model gave no outline shows a plain one.
fn figure(p: &mut Pen<'_, '_>, twist: f32, outline: Option<&Silhouette>) {
    let [mx, my] = MIDDLE;
    let (sin, cos) = twist.to_radians().sin_cos();
    let turned = |x: f32, y: f32| [mx + x * cos - y * sin, my + x * sin + y * cos];
    // The way the legs face, past the figure.
    let (from, to) = (FIGURE * 0.78, FIGURE * 1.12);
    p.line(turned(0.0, -from), turned(0.0, -to), 2.2, INK);
    p.triangle(
        turned(0.0, -to - 8.0),
        turned(-6.0, -to + 3.0),
        turned(6.0, -to + 3.0),
        INK,
    );
    let Some(outline) = outline else {
        for side in [-1.0f32, 1.0] {
            p.line(
                turned(11.0 * side, 18.0),
                turned(11.0 * side, -18.0),
                8.0,
                LINE,
            );
            p.line(
                [mx + 22.0 * side, my + 8.0],
                [mx + 22.0 * side, my - 24.0],
                6.0,
                WHITE,
            );
        }
        p.fill([mx - 17.0, my - 9.0, mx + 17.0, my + 9.0], 4.0, WHITE);
        return;
    };
    // The masks, a texel a pixel of the page's canvas.
    let built = outline.plan_at(FIGURE / PLAN_REACH * p.u);
    let scale = FIGURE / PLAN_REACH * p.u * built.texel;
    let centre = p.at(MIDDLE);
    let key = |kind: u64, section: usize| {
        outline
            .key
            .wrapping_mul(1_000_003)
            .wrapping_add(u64::from(built.density) * 256)
            .wrapping_add(128 + kind * 16 + section as u64)
    };
    let origin = built.origin;
    let (legs_ink, torso_ink, rim_ink) = (p.ink(LINE), p.ink(WHITE), p.ink(BACK));
    p.c.enter(Panel::from_forward([
        cos * scale,
        -sin * scale,
        centre[0],
        sin * scale,
        cos * scale,
        centre[1],
        0.0,
        0.0,
        1.0,
    ]));
    for section in LEGS {
        if let Some(mask) = &built.legs.fill[section] {
            let at = [mask.at[0] as f32 - origin[0], mask.at[1] as f32 - origin[1]];
            p.c.image_scaled(at, key(1, section), mask.size, &mask.texels, 1.0, legs_ink);
        }
    }
    p.c.flat();
    let place = |at: [i32; 2]| {
        [
            centre[0] + (at[0] as f32 - origin[0]) * scale,
            centre[1] + (at[1] as f32 - origin[1]) * scale,
        ]
    };
    if let Some(rim) = &built.torso.rim {
        p.c.image_scaled(
            place(rim.at),
            key(0, 0),
            rim.size,
            &rim.texels,
            scale,
            rim_ink,
        );
    }
    for (section, mask) in built.torso.fill.iter().enumerate() {
        if let Some(mask) = mask {
            p.c.image_scaled(
                place(mask.at),
                key(1, section),
                mask.size,
                &mask.texels,
                scale,
                torso_ink,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instrument::GlyphAtlas;
    use mercs_render::hud::{TARGET_NAME, TargetState};

    /// The Prime's arms: ER PPCs in slots 0 to 3, two an arm, and a laser in
    /// its body, all in the first group and ready.
    fn prime() -> (Readings, Mechs<'static>) {
        let mut hud = HudState::default();
        let mut own_weapons = Vec::new();
        for slot in 0..5u8 {
            let w = &mut hud.weapons[usize::from(slot)];
            w.present = true;
            w.ready = true;
            w.slot = slot;
            w.selected = slot == 0;
            w.phase = WeaponPhase::Ready;
            w.band_m = [0.0, if slot < 4 { 690.0 } else { 180.0 }];
            let name: &[u8] = if slot < 4 { b"cerPPC" } else { b"cERSLAS" };
            w.name[..name.len()].copy_from_slice(name);
            own_weapons.push(WeaponFigures {
                slot,
                heat: if slot < 4 { 7.5 } else { 2.0 },
                damage: 15.0,
                cycle_s: 2.6,
                arm: match slot {
                    0 | 1 => Some(Arm::Left),
                    2 | 3 => Some(Arm::Right),
                    _ => None,
                },
            });
        }
        let mechs = Mechs {
            own_weapons,
            ..Mechs::default()
        };
        (crate::cockpit_instruments::test_readings(hud), mechs)
    }

    fn target_at(metres: f32) -> TargetState {
        TargetState {
            relation: Relation::Enemy,
            kind: TargetKind::Actor,
            name: [b'T'; TARGET_NAME],
            distance_units: metres * mercs_sim::audio::UNITS_PER_METRE,
            screen: None,
            sections: None,
            destroyed: false,
            identified: false,
        }
    }

    /// **Each wing shows its own arm's weapons**, in the order they take its
    /// barrels, and no other arm's nor the body's; one firing or recharging
    /// on one side leaves the other's page as it was.
    #[test]
    fn each_wing_shows_its_own_arm() {
        let (mut r, mechs) = prime();
        let (left, right) = (
            arm_view(Part::Left, &r, &mechs),
            arm_view(Part::Right, &r, &mechs),
        );
        assert_eq!((left.rows.len(), right.rows.len()), (2, 2));
        assert!(left.rows.iter().all(|row| row.0 == "ER PPC"));
        assert!(left.rows.iter().all(|row| row.1 == Charge::Ready));
        r.hud.weapons[1].phase = WeaponPhase::Recycling;
        r.hud.weapons[1].recycle_spent = 0.45;
        r.hud.weapons[1].recycle_left_s = 1.4;
        r.hud.weapons[0].destroyed = true;
        let hurt = arm_view(Part::Left, &r, &mechs);
        assert_eq!(hurt.rows[0].1, Charge::Lost);
        assert_eq!(hurt.rows[1].1, Charge::Filling(90, 14));
        assert_eq!(arm_view(Part::Right, &r, &mechs), right);
    }

    /// **The foot reads the target against the arm's reach**: within it,
    /// past it, with no target the reach alone, and with every weapon of
    /// the arm gone no reach.
    #[test]
    fn a_wings_foot_reads_the_target_against_the_reach() {
        let (mut r, mechs) = prime();
        assert_eq!(arm_view(Part::Left, &r, &mechs).range, None);
        r.hud.target = Some(target_at(412.0));
        let v = arm_view(Part::Left, &r, &mechs);
        assert_eq!((v.range, v.reach), (Some((412, true)), Some(690)));
        r.hud.target = Some(target_at(720.0));
        assert_eq!(arm_view(Part::Left, &r, &mechs).range, Some((720, false)));
        r.hud.weapons[0].destroyed = true;
        r.hud.weapons[1].destroyed = true;
        assert_eq!(arm_view(Part::Left, &r, &mechs).reach, None);
    }

    /// **The salvo is what the trigger would fire now**: the group's ready
    /// weapons together, one of them in chain fire, and none of another
    /// group's.
    #[test]
    fn the_salvo_is_what_the_trigger_would_fire() {
        let (mut r, mechs) = prime();
        assert_eq!(scope_view(&r, &mechs).salvo, 32);
        r.hud.weapons[3].ready = false;
        r.hud.weapons[4].group = 1;
        assert!((salvo_heat(&r.hud, &mechs.own_weapons) - 22.5).abs() < 1e-3);
        r.hud.group_fire_by_group = Some([false; 5]);
        assert!((salvo_heat(&r.hud, &mechs.own_weapons) - 7.5).abs() < 1e-3);
        r.hud.weapons[0].ready = false;
        assert!(
            (salvo_heat(&r.hud, &mechs.own_weapons) - 7.5).abs() < 1e-3,
            "the next one ready"
        );
        for w in &mut r.hud.weapons {
            w.selected = false;
        }
        assert_eq!(salvo_heat(&r.hud, &mechs.own_weapons), 0.0);
    }

    /// **The scope stands on the torso**: with the torso turned 90 to the
    /// left, what the legs have straight ahead is on the page's right, and
    /// a missile from there comes on that bearing; what is past the radar's
    /// reach is not drawn.
    #[test]
    fn the_scope_stands_on_the_torso() {
        let (mut r, mechs) = prime();
        r.hud.radar_range = 200_000.0;
        r.hud.torso_twist_degrees = 90.0;
        let contact = |north: f32| mercs_render::hud::Contact {
            east: 0.0,
            north,
            relation: Relation::Enemy,
            is_target: false,
            kind: TargetKind::Actor,
            facing_degrees: None,
            id: 1,
        };
        r.hud.contacts[0] = Some(contact(50_000.0));
        r.hud.contacts[1] = Some(contact(150_000.0));
        r.hud.incoming[0] = Some(mercs_render::hud::Incoming {
            east: 0.0,
            north: 30_000.0,
            distance: 30_000.0,
        });
        let v = scope_view(&r, &mechs);
        assert_eq!(v.contacts.len(), 1);
        assert_eq!(
            v.contacts[0].at,
            [88, 0],
            "half the reach, on the inner ring"
        );
        assert_eq!(v.missiles, [90]);
        // One close by stands clear of the figure, on its own bearing.
        r.hud.contacts[0] = Some(contact(1_000.0));
        let [x, y] = scope_view(&r, &mechs).contacts[0].at;
        assert!(x as f32 >= FIGURE && y == 0, "{x} {y}");
        assert_eq!(v.twist, 90);
    }

    /// **Every state draws**: the pages with nothing on them, an arm of one
    /// weapon and one of more than a page's rows, and the figure cut from a
    /// model and the plain one.
    #[test]
    fn every_state_of_the_pages_draws() {
        let count = |size: [f32; 2], draw: &dyn Fn(&mut Canvas<'_>)| {
            let mut atlas = GlyphAtlas::new();
            let size = (size[0] as u32 * 2, size[1] as u32 * 2);
            let mut canvas = Canvas::new(size, &mut atlas);
            draw(&mut canvas);
            canvas.instances.len()
        };
        let (r, mut mechs) = prime();
        let both = count(ARM_PAGE, &|c| arm(c, &arm_view(Part::Left, &r, &mechs)));
        for figure in &mut mechs.own_weapons {
            figure.arm = Some(Arm::Left);
        }
        let all = arm_view(Part::Left, &r, &mechs);
        assert_eq!((all.rows.len(), all.more), (4, 1));
        assert!(count(ARM_PAGE, &|c| arm(c, &all)) > both);
        let bare = arm_view(Part::Right, &r, &mechs);
        assert!(bare.rows.is_empty());
        assert!(count(ARM_PAGE, &|c| arm(c, &bare)) < both);
        let cut = crate::mech_silhouette::tests::walker();
        let v = scope_view(&r, &mechs);
        assert!(count(SCOPE_PAGE, &|c| scope(c, &v, Some(&cut))) > 0);
        assert!(count(SCOPE_PAGE, &|c| scope(c, &v, None)) > 0);
    }
}
