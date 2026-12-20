// **The title's MULTIPLAYER page, drawn** (ADR 0141), to Layout B's `Net`
// board (items 09 and 31) over the client's state for it (`crate::net_shell`).
//
// The original's NetMech shell began with a callsign and a transport, then
// the game list with each game's player count, and its Mech selection came
// later in the ready room (`docs/behavior/netmech.md`, *Session flow*).
// This page is that flow's first screen: the Mech preferred at the left, as
// the Instant Action page shows one (`design_bay::mech_block`), and at the
// right the callsign, the four lists of games (ADR 0158: the LAN's, the
// internet's, the favourites and the recent servers, every row with a
// star), a direct connect by address and the password.
//
// **What you asked for and what the server accepts are always shown apart**
// (the board's rule). The right column becomes a panel for each of the
// join's states the client has: a custom design the server refused (stock
// only, or against the Mechlab's rules; protocol 30), a
// seat offered for review (the Mech asked for, or another), and a join that
// failed, with item 22's troubleshooter in it. The board's lobby with every
// pilot's readiness, a choice among free seats and a reconnect to a held
// seat need the server and are not drawn.

use super::design_bay;
use super::ia_page;
use super::layout_b::{self as lb, B, Face, Look, Tag, tone};
use super::title_screen::Part;
use super::*;

use crate::net_browser::{Listed, REGIONS, RULES, Saved, step};
use crate::net_shell::{CoopPick, List, Offered, Page, Pick};

/// **What a stock-only server says to a design** (`mercs-server` without
/// `--custom-designs`, protocol 30): the refusal's particulars, word for
/// word, which the panel tells apart from a design the lab's rules refuse.
pub(crate) const STOCK_ONLY: &str = "This server flies stock configurations only.";

/// The server's own words for a refused design: the refusal's particulars,
/// as `net_play::refusal_notice` puts them between brackets.
fn refused_design(page: &Page) -> Option<String> {
    let notice = page.refusal.as_ref()?;
    let refused = notice.diagnosis.as_ref().is_some_and(|d| {
        d.reason == crate::net_diagnosis::Reason::Refused(mercs_net::msg::RefuseReason::Design)
    });
    refused.then(|| {
        notice
            .lines
            .iter()
            .find_map(|l| l.strip_prefix('(').and_then(|l| l.strip_suffix(')')))
            .unwrap_or_default()
            .to_owned()
    })
}

/// Whether the game picked bars Clan Mechs and technology, as its LAN
/// reply says (ADR 0296); a game the master lists says nothing of it, and
/// its join answers.
fn bars_clan(page: &Page) -> bool {
    match &page.selected {
        Some(Pick::Lan(at)) => page
            .servers
            .iter()
            .any(|s| s.game_addr == *at && s.info.no_clan),
        Some(Pick::Saved(saved)) => page.live_lan(saved).is_some_and(|lan| lan.info.no_clan),
        _ => false,
    }
}

/// **The Mech selector for the multiplayer slot**, the page's Mechs in its
/// list; on a game that bars Clan Mechs and technology (its LAN reply, or
/// `refused`: its refusal just said so) the Clan's are shown unavailable
/// (ADR 0296).
pub(crate) fn open_selector(page: &Page, code: &str, source: &Archive, refused: bool) {
    design_bay::open(
        design_bay::NETWORK,
        code,
        page.mechs.iter().map(|m| m.configuration.clone()),
        source,
    );
    if refused || bars_clan(page) {
        design_bay::bar_clan(source);
    }
}

/// One part of a co-op lobby held (ADR 0222 §11): the page is the lobby's,
/// in the title's own pane.
pub(super) fn coop_lobby(ui: &mut Ui, part: Part) {
    match part {
        Part::Body => super::coop_lobby_page::body(ui),
        Part::Footer => super::coop_lobby_page::footer(ui),
    }
}

/// **The page**, across the whole screen. Answers whether BACK was pressed
/// with nothing of the page's own to close first.
pub(super) fn multiplayer(ui: &mut Ui, archive: Option<&Archive>) -> bool {
    crate::net_shell::with(|page| board(ui, page, archive))
}

fn return_to_addons(ui: &mut Ui, b: B, at: egui::Rect, id: egui::Id) {
    if std::env::var_os("MERCS_SUPERVISED").is_some()
        && lb::button(
            ui,
            b,
            at,
            id,
            "CLOSE GAME AND OPEN ADDONS",
            Look::Outline,
            true,
        )
        .clicked()
    {
        crate::launcher_api::RETURN_TO_ADDONS.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// What the right column is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// The games and the fields.
    Browse,
    /// The server refused the design JOIN carried (protocol 30).
    DesignRefused,
    /// A seat held for review: another Mech than the one asked for.
    SeatOther,
    /// A seat held for review: the Mech asked for.
    SeatAsked,
    /// The last join failed.
    Failed,
}

#[allow(clippy::too_many_lines)]
fn board(ui: &mut Ui, page: &mut Page, archive: Option<&Archive>) -> bool {
    let b = B::of(ui.ctx());
    let screen = ui.max_rect();
    let f = ia_page::frame(ui, b, screen);
    let painter = ui.painter().clone();
    let id = ui.id().with("multiplayer");
    let code = page
        .asked_mech()
        .map_or("", |m| &m.configuration)
        .to_owned();
    // A choice made in the selector, or a copy applied in the lab.
    if let Some(choice) = design_bay::take(design_bay::NETWORK)
        && let Some(i) = page
            .mechs
            .iter()
            .position(|m| m.configuration.eq_ignore_ascii_case(&choice))
    {
        page.mech = i;
        page.refusal = None;
    }
    if design_bay::screen() == design_bay::Screen::Lab {
        return false;
    }
    let picking = design_bay::screen() == design_bay::Screen::Selector;
    let refused = refused_design(page);
    let state = match &page.offer {
        Some(offer) if offer.changed() => State::SeatOther,
        Some(_) => State::SeatAsked,
        None if refused.is_some() => State::DesignRefused,
        None if page.refusal.is_some() => State::Failed,
        None => State::Browse,
    };
    let joining = page.joining();

    ia_page::chrome(
        &painter,
        b,
        &f,
        "MULTIPLAYER",
        "VERSUS \u{00b7} CO-OP CAREERS KEEP THEIR OWN LOBBY, MECHS AND MONEY",
    );
    // The state, at the heading's right.
    let (phase, kind) = match (state, &joining) {
        (_, Some(_)) => ("CONNECTING", Tag::Amber),
        (State::SeatOther, _) => ("JOINING \u{00b7} WAITING FOR YOU", Tag::Amber),
        (State::DesignRefused, _)
            if refused
                .as_deref()
                .is_some_and(|why| why.starts_with(mercs_server::design::NO_CLAN)) =>
        {
            ("NO CLAN TECHNOLOGY", Tag::Red)
        }
        (State::DesignRefused, _) => ("DESIGN REFUSED", Tag::Red),
        (State::SeatAsked, _) => ("SEAT ACCEPTED", Tag::Green),
        (State::Failed, _) => ("JOIN FAILED", Tag::Red),
        (State::Browse, _) => ("NOT CONNECTED", Tag::Line),
    };
    let phase_w = lb::tag_width(&painter, b, phase, kind, 10.0, 8.0);
    lb::tag(
        &painter,
        b,
        egui::pos2(f.inner.right() - phase_w, f.inner.top() + b.pick(14.0, 2.0)),
        phase,
        kind,
        10.0,
        (4.0, 8.0),
    );

    let side_w = b.pick(380.0, 452.0);
    let picker_w = b.pick(372.0, 452.0);
    let left = egui::Rect::from_min_max(
        f.main.min,
        egui::pos2(f.main.right() - side_w - b.px(18.0), f.main.bottom()),
    );
    let side = egui::Rect::from_min_max(
        egui::pos2(f.main.right() - side_w, f.main.top()),
        f.main.max,
    );
    let btn_h = b.pick(32.0, 48.0);

    // The right column first: its controls are made before the buttons under
    // the preview, so the pad's first step and the keys' Tab start on the
    // games and reach each one's star.
    let mut join = false;
    if !picking {
        match state {
            State::Browse => browse(ui, b, side, page, id),
            State::Failed => failed(ui, b, side, page, id),
            State::DesignRefused => {
                let why = refused.clone().unwrap_or_default();
                let stock_only = why == STOCK_ONLY;
                // **Clan technology barred** (ADR 0296): a stock Mech or a
                // design, refused in the server's sentence.
                let clan = why.starts_with(mercs_server::design::NO_CLAN);
                let custom = design_bay::custom_seat();
                let design = archive.map_or_else(
                    || "This design".to_owned(),
                    |a| design_bay::design(design_bay::NETWORK, &code).label(a),
                );
                let base = archive.map_or_else(
                    || code.to_uppercase(),
                    |a| design_bay::stock_label(&code, a),
                );
                // Its base flies only where the base itself is not barred.
                let fly_base = !clan
                    || (custom
                        && archive.is_some_and(|a| {
                            mercs_server::design::stock_clan_refusal(a, &code).is_none()
                        }));
                let server = page.target().map_or_else(String::new, |t| t.said());
                let mut buttons = Vec::new();
                if fly_base {
                    buttons.push((
                        format!("FLY ITS BASE \u{00b7} {}", base.to_uppercase()),
                        "FLY ITS BASE",
                        true,
                    ));
                }
                buttons.push(("CHOOSE ANOTHER MECH".to_owned(), "ANOTHER MECH", !fly_base));
                buttons.push(("BACK TO THE GAMES".to_owned(), "BACK", false));
                let panel = Seat {
                    heading: format!(
                        "SEAT \u{00b7} {} \u{00b7} {}",
                        server.to_uppercase(),
                        if clan {
                            "NO CLAN TECHNOLOGY"
                        } else if stock_only {
                            "STOCK DESIGNS ONLY"
                        } else {
                            "DESIGN REFUSED"
                        }
                    ),
                    edge: tone::red(0.6),
                    asked: (
                        design.clone(),
                        if custom || !clan {
                            "a custom design, sent with the join".to_owned()
                        } else {
                            "the stock Mech asked for".to_owned()
                        },
                    ),
                    got: (
                        "NOT ACCEPTED".to_owned(),
                        if clan {
                            "this server bars Clan Mechs and technology".to_owned()
                        } else if stock_only {
                            "this server flies stock designs".to_owned()
                        } else {
                            "against the Mechlab's rules".to_owned()
                        },
                    ),
                    got_ink: tone::RED_INK,
                    got_edge: tone::red(0.6),
                    message: if clan {
                        format!(
                            "{why} Nothing was changed for you: choose an Inner Sphere Mech that mounts no Clan weapon."
                        )
                    } else if stock_only {
                        format!(
                            "{design} is a custom design, and this server seats only stock configurations. Nothing was changed for you: choose what to fly."
                        )
                    } else {
                        format!(
                            "The server judged {design} under the Mechlab's rules and refused it: {why} Nothing was changed for you: choose what to fly."
                        )
                    },
                    buttons,
                    foot: if clan {
                        "The server judged the Mech the join asked for and answered."
                    } else {
                        "The join carried the design; the server judged it and answered."
                    },
                };
                // Without FLY ITS BASE the panel's first button is the
                // second action.
                match seat_panel(ui, b, side, id, &panel).map(|i| i + usize::from(!fly_base)) {
                    Some(0) => {
                        design_bay::forget(design_bay::NETWORK);
                        page.dismiss_refusal();
                        join = true;
                    }
                    Some(1) => {
                        page.dismiss_refusal();
                        if let Some(source) = archive {
                            open_selector(page, &code, source, clan);
                        }
                    }
                    Some(_) => page.dismiss_refusal(),
                    None => {}
                }
            }
            State::SeatOther | State::SeatAsked => {
                let Some(offer) = &page.offer else {
                    return false;
                };
                let name = |code: &str| {
                    archive
                        .map_or_else(|| code.to_uppercase(), |a| design_bay::stock_label(code, a))
                };
                let facts = |code: &str| {
                    archive.map_or_else(String::new, |a| design_bay::stock_facts(code, a))
                };
                let (asked, offered) = (name(&offer.requested), name(&offer.offered));
                let server = offer.server.to_uppercase();
                let panel = if state == State::SeatOther {
                    Seat {
                        heading: format!(
                            "SEAT \u{00b7} {server} \u{00b7} {}",
                            offer.map().to_uppercase()
                        ),
                        edge: colour(palette::AMBER),
                        asked: (
                            if offer.requested.is_empty() {
                                "The server's choice".to_owned()
                            } else {
                                asked.clone()
                            },
                            facts(&offer.requested),
                        ),
                        got: (
                            offered.clone(),
                            format!("{} \u{00b7} its free seat", facts(&offer.offered)),
                        ),
                        got_ink: colour(palette::AMBER_BRIGHT),
                        got_edge: colour(palette::AMBER),
                        message: if offer.requested.is_empty() {
                            format!(
                                "The server has seated you in its {offered}. Nothing launches until you accept it."
                            )
                        } else {
                            format!(
                                "The server has seated you in its {offered} instead of your {asked}. Nothing launches until you accept it."
                            )
                        },
                        buttons: vec![
                            (
                                format!("ACCEPT THE {}", offered.to_uppercase()),
                                "ACCEPT",
                                true,
                            ),
                            ("CHOOSE ANOTHER MECH".to_owned(), "ANOTHER MECH", false),
                            ("LEAVE THE SERVER".to_owned(), "LEAVE", false),
                        ],
                        foot: "The server assigns its seats before anyone joins; a seat's Mech is fixed.",
                    }
                } else {
                    Seat {
                        heading: format!(
                            "SEAT \u{00b7} {server} \u{00b7} {}",
                            offer.map().to_uppercase()
                        ),
                        edge: tone::GREEN,
                        asked: (asked, facts(&offer.requested)),
                        got: (
                            offered.clone(),
                            format!("{} \u{00b7} accepted", facts(&offer.offered)),
                        ),
                        got_ink: tone::GREEN_INK,
                        got_edge: tone::GREEN,
                        message: format!(
                            "Your seat flies the {offered}, as you asked. READY takes you into the match."
                        ),
                        buttons: vec![
                            ("READY".to_owned(), "READY", true),
                            ("LEAVE THE SERVER".to_owned(), "LEAVE", false),
                        ],
                        foot: "The server holds this seat for you until you are ready or leave.",
                    }
                };
                let other = state == State::SeatOther;
                match seat_panel(ui, b, side, id, &panel) {
                    Some(0) => page.accept_seat(),
                    Some(1) if other => {
                        page.decline_seat();
                        if let Some(source) = archive {
                            open_selector(page, &code, source, false);
                        }
                    }
                    Some(_) => {
                        page.decline_seat();
                    }
                    None => {}
                }
            }
        }
    }

    // The left: the Mech preferred, or the seat the server gave.
    let seat_code = page.offer.as_ref().map(|o| o.offered.clone());
    let note_h = if b.touch { 0.0 } else { b.px(16.0) };
    let block = egui::Rect::from_min_max(
        left.min,
        egui::pos2(left.right(), left.bottom() - btn_h - b.px(6.0) - note_h),
    );
    match archive {
        Some(archive) => {
            let (shown, chips): (design_bay::Shown, Vec<(&str, Tag)>) = match (&seat_code, state) {
                (Some(seat), State::SeatAsked) => (
                    design_bay::stock_shown(seat),
                    vec![
                        ("YOUR SEAT", Tag::Solid),
                        ("ACCEPTED BY THE SERVER", Tag::Green),
                    ],
                ),
                _ => {
                    let shown = design_bay::shown(design_bay::NETWORK, &code, archive);
                    let second = if shown.previewing {
                        ("PREVIEWING \u{00b7} NOT CHOSEN YET", Tag::Dashed)
                    } else {
                        ("LOCAL \u{00b7} NOT YET SENT", Tag::Dashed)
                    };
                    (shown, vec![("YOUR PREFERENCE", Tag::Solid), second])
                }
            };
            let clear = f.panel.right() - picker_w - b.pick(22.0, 14.0) - b.px(12.0) - left.left();
            // The weapons over the preview's left edge, as Instant Action
            // lists them (the owner, 19 December: "Lets have the
            // multiplayer mech preview frame do this as well"); the Net
            // board drew none. On touch, its one summary line.
            design_bay::mech_block(
                ui,
                b,
                block,
                archive,
                &shown,
                &chips,
                true,
                clear.max(b.px(120.0)),
                btn_h + b.px(6.0),
            );
        }
        // No archive (a test's page): the name alone.
        None => {
            lb::tag(
                &painter,
                b,
                block.min,
                "YOUR PREFERENCE",
                Tag::Solid,
                10.0,
                (3.0, 7.0),
            );
            let name = page
                .asked_mech()
                .map_or("THE SERVER'S CHOICE".to_owned(), |m| m.label.to_uppercase());
            lb::left(
                &painter,
                block.left(),
                block.top() + b.px(22.0 + 15.0),
                lb::text(
                    &painter,
                    b,
                    &name,
                    Face::C7,
                    if b.touch { 24.0 } else { 30.0 },
                    0.03,
                    Some(block.width()),
                ),
                colour(palette::TEXT_TITLE),
            );
        }
    }
    // Under the preview: previous, CHANGE MECH, next, EDIT A COPY IN MECHLAB.
    let by = left.bottom() - btn_h - note_h;
    let arrow_w = b.pick(28.0, 48.0);
    let mut x = left.left();
    let mut place = |w: f32| {
        let r = egui::Rect::from_min_size(egui::pos2(x, by), egui::vec2(w, btn_h));
        x += w + b.px(8.0);
        r
    };
    let prev = place(arrow_w);
    let change = place(lb::button_width(
        &painter,
        b,
        "CHANGE MECH",
        Look::Amber,
        if b.touch { 18.0 } else { 14.0 },
    ));
    let next = place(arrow_w);
    let edit = place(lb::button_width(
        &painter,
        b,
        "EDIT A COPY IN MECHLAB",
        Look::Outline,
        if b.touch { 16.0 } else { 14.0 },
    ));
    // The Mech stands partly behind this row: a dark glass under each
    // button keeps its words readable over it.
    for under in [prev, change, next, edit] {
        painter.rect_filled(under, 0.0, tone::black(0.6));
    }
    let free = page.offer.is_none() && joining.is_none();
    let mut by_step = 0;
    if ia_page::arrow(ui, b, prev, id.with("previous"), false).clicked() {
        by_step = -1;
    }
    if lb::button(
        ui,
        b,
        change,
        id.with("change"),
        "CHANGE MECH",
        Look::Amber,
        archive.is_some() && free,
    )
    .clicked()
        && !picking
        && let Some(source) = archive
    {
        open_selector(page, &code, source, false);
    }
    if ia_page::arrow(ui, b, next, id.with("next"), true).clicked() {
        by_step = 1;
    }
    if by_step != 0 && free {
        if picking {
            design_bay::step_highlight(by_step);
        } else if !page.mechs.is_empty() {
            let count = page.mechs.len() as isize;
            page.mech = (page.mech as isize + by_step).rem_euclid(count) as usize;
            design_bay::forget(design_bay::NETWORK);
        }
    }
    if lb::button(
        ui,
        b,
        edit,
        id.with("edit"),
        "EDIT A COPY IN MECHLAB",
        Look::Outline,
        archive.is_some() && free && !picking && !code.is_empty(),
    )
    .clicked()
        && let Some(source) = archive
    {
        design_bay::edit(design_bay::NETWORK, &code, source);
    }
    if !b.touch {
        lb::left(
            &painter,
            left.left(),
            left.bottom() - b.px(6.0),
            lb::text(
                &painter,
                b,
                if state == State::SeatAsked {
                    "Changing Mech leaves your seat and asks again."
                } else {
                    "The same selector as Instant Action, saved designs included."
                },
                Face::M4,
                10.0,
                0.0,
                Some(left.width()),
            ),
            colour(palette::TEXT_MUTED),
        );
    }

    // The footer: BACK, what is selected and what JOIN will do, JOIN.
    let cy = f.foot.center().y;
    let back_w = lb::button_width(&painter, b, "BACK", Look::Outline, 16.0);
    let back_at = egui::Rect::from_min_size(
        egui::pos2(f.foot.left(), cy - btn_h * 0.5),
        egui::vec2(back_w, btn_h),
    );
    let mut back = false;
    if lb::button(ui, b, back_at, id.with("back"), "BACK", Look::Outline, true).clicked() {
        if state == State::DesignRefused {
            page.dismiss_refusal();
        } else if !design_bay::back() {
            back = true;
        }
    }
    let lobby = page.picked_coop();
    let asks_password = lobby.as_ref().is_some_and(CoopPick::locked) && page.password.is_empty();
    // A LAN lobby full or in flight (ADR 0299): said, and not joined.
    let closed = lobby.as_ref().and_then(CoopPick::closed);
    let ready = joining.is_none() && page.target().is_some();
    let failure = state == State::Failed;
    let custom = design_bay::custom_seat();
    let (line, ink) = match (&joining, &lobby, state) {
        _ if design_bay::status().is_some() => {
            (design_bay::status().unwrap_or_default(), tone::RED_INK)
        }
        (Some(said), _, _) => (
            format!("Joining {said}\u{2026}"),
            colour(palette::AMBER_BRIGHT),
        ),
        (_, _, State::SeatOther | State::SeatAsked | State::DesignRefused) => (
            "Nothing launches until you choose.".to_owned(),
            colour(palette::TEXT_MUTED),
        ),
        (_, _, State::Failed) => (
            page.refusal.as_ref().map_or_else(String::new, |notice| {
                format!("{} \u{00b7} see the panel above", notice.title)
            }),
            tone::RED_INK,
        ),
        (None, Some(row), _) if closed.is_some() => (
            format!(
                "{}, a co-op lobby, is {}.",
                row.name(),
                closed.unwrap_or_default()
            ),
            colour(palette::AMBER_BRIGHT),
        ),
        (None, Some(row), _) if asks_password => (
            format!("{} is locked. Enter its password to join.", row.name()),
            colour(palette::AMBER_BRIGHT),
        ),
        (None, Some(row), _) => (
            format!("{}, a co-op lobby, as {}", row.name(), page.callsign()),
            colour(palette::TEXT_MUTED),
        ),
        (None, None, _) => match page.target() {
            Some(target) => {
                let at = target.said();
                let mech = if custom {
                    let design = archive.map_or_else(
                        || "a custom design".to_owned(),
                        |a| design_bay::design(design_bay::NETWORK, &code).label(a),
                    );
                    format!(
                        "prefers {design} (a custom design; the server judges it under the Mechlab's rules)"
                    )
                } else {
                    page.asked_mech()
                        .map_or_else(|| "the server's Mech".to_owned(), short_mech)
                };
                (
                    format!("Selected {at} \u{00b7} {} \u{00b7} {mech}", page.callsign()),
                    colour(palette::TEXT_MUTED),
                )
            }
            None => (
                "Choose a game or enter a server address.".to_owned(),
                colour(palette::TEXT_MUTED),
            ),
        },
    };
    let mut right = f.foot.right();
    let browsing = matches!(state, State::Browse | State::Failed) && !picking;
    if browsing {
        let primary_pad = if b.touch { 34.0 } else { 18.0 };
        let (label, enabled) = match &lobby {
            Some(_) => ("JOIN CO-OP", ready && !asks_password && closed.is_none()),
            None if failure => ("RECONNECT", ready),
            None => ("JOIN", ready),
        };
        let w = lb::button_width(&painter, b, label, Look::Go, primary_pad);
        let at = egui::Rect::from_min_max(egui::pos2(right - w, f.foot.top()), f.foot.max);
        if lb::button(ui, b, at, id.with("join"), label, Look::Go, enabled).clicked() {
            match &lobby {
                Some(row) => page.join_coop(row),
                None => join = true,
            }
        }
        right = at.left() - b.px(10.0);
        // ADR 0222 §11: a co-op lobby by the address typed.
        if !page.address.trim().is_empty() && lobby.is_none() {
            let w = lb::button_width(&painter, b, "JOIN CO-OP", Look::Outline, 14.0);
            let at = egui::Rect::from_min_size(
                egui::pos2(right - w, cy - btn_h * 0.5),
                egui::vec2(w, btn_h),
            );
            if lb::button(
                ui,
                b,
                at,
                id.with("join-coop"),
                "JOIN CO-OP",
                Look::Outline,
                joining.is_none(),
            )
            .clicked()
            {
                let name = page.callsign().to_owned();
                let hash = page.prj_hash.unwrap_or_default();
                let password = page.password.clone();
                crate::coop_remote::with(|l| l.join(&page.address, &name, hash, &password));
            }
            right = at.left() - b.px(10.0);
        }
    }
    if picking {
        right = f.panel.right() - picker_w - b.px(8.0);
    }
    let line_left = back_at.right() + b.px(10.0);
    if right > line_left {
        lb::left(
            &painter,
            line_left,
            cy,
            lb::text(
                &painter,
                b,
                &line,
                Face::M4,
                10.0,
                0.0,
                Some(right - line_left),
            ),
            ink,
        );
    }
    if join {
        // **The design rides with the join** (protocol 30): the multiplayer
        // slot's working copy, or none for its stock Mech.
        let design = design_bay::network_design();
        match design {
            Some(Err(why)) => {
                page.refusal = Some(crate::net_notice::Notice::new(
                    "The design cannot be sent",
                    [why, "Edit it in the Mechlab, or fly its base.".to_owned()],
                ));
            }
            design => {
                crate::net_play::set_join_design(design.and_then(Result::ok));
                page.review_seat = true;
                page.join();
            }
        }
    }

    // The selector, over the right of the panel.
    if picking {
        let at = egui::Rect::from_min_max(
            egui::pos2(f.panel.right() - picker_w, f.panel.top()),
            f.panel.max,
        )
        .shrink(1.0);
        design_bay::selector(ui, b, at, &code);
    }
    back
}

/// What a seat panel says.
struct Seat {
    heading: String,
    edge: egui::Color32,
    /// YOU ASKED FOR: the name, and the line under it.
    asked: (String, String),
    /// THE SERVER OFFERS.
    got: (String, String),
    got_ink: egui::Color32,
    got_edge: egui::Color32,
    message: String,
    /// The buttons down the panel, each with its short word for the touch
    /// frame (where they stand side by side), and whether it is the solid
    /// one.
    buttons: Vec<(String, &'static str, bool)>,
    foot: &'static str,
}

/// **A seat panel** (the board's states 2 to 4): its heading, the two cards
/// (what you asked for, what the server offers), a sentence, and full-width
/// buttons, the first one solid. Answers the button pressed.
fn seat_panel(ui: &mut Ui, b: B, rect: egui::Rect, id: egui::Id, seat: &Seat) -> Option<usize> {
    let painter = ui.painter().clone();
    lb::boxed(&painter, rect, tone::black(0.5), seat.edge);
    let inner = rect.shrink(b.px(12.0));
    lb::left(
        &painter,
        inner.left(),
        inner.top() + b.px(5.0),
        lb::text(
            &painter,
            b,
            &seat.heading,
            Face::C6,
            10.0,
            0.14,
            Some(inner.width()),
        ),
        colour(palette::AMBER_DIM),
    );
    let mut y = inner.top() + b.px(10.0 + 8.0);
    let card_w = (inner.width() - b.px(6.0)) * 0.5;
    let card_h = b.px(60.0);
    for (i, (label, (name, sub), edge, ink)) in [
        (
            "YOU ASKED FOR",
            &seat.asked,
            tone::white(0.14),
            colour(palette::TEXT_TITLE),
        ),
        ("THE SERVER OFFERS", &seat.got, seat.got_edge, seat.got_ink),
    ]
    .into_iter()
    .enumerate()
    {
        let card = egui::Rect::from_min_size(
            egui::pos2(inner.left() + i as f32 * (card_w + b.px(6.0)), y),
            egui::vec2(card_w, card_h),
        );
        lb::outline(&painter, card, 1.0, edge);
        let x = card.left() + b.px(8.0);
        let w = card.width() - b.px(16.0);
        lb::left(
            &painter,
            x,
            card.top() + b.px(13.0),
            lb::text(&painter, b, label, Face::C6, 9.5, 0.14, Some(w)),
            colour(palette::TEXT_MUTED),
        );
        lb::left(
            &painter,
            x,
            card.top() + b.px(28.0),
            lb::text(&painter, b, name, Face::C7, 13.0, 0.0, Some(w)),
            ink,
        );
        painter.galley(
            egui::pos2(x, card.top() + b.px(36.0)),
            lb::paragraph(&painter, b, sub, Face::M4, 9.5, 1.2, w, 2),
            colour(palette::TEXT_MUTED),
        );
    }
    y += card_h + b.px(8.0);
    let btn_h = b.pick(34.0, 48.0);
    let mut pressed = None;
    let mut button = |ui: &mut Ui, i: usize, at: egui::Rect, label: &str, primary: bool| {
        let look = if primary {
            Look::Primary
        } else {
            Look::Outline
        };
        let response = lb::button(ui, b, at, id.with(("seat", i)), label, look, true);
        super::menu_pages::claim_focus(ui, &response);
        if response.clicked() {
            pressed = Some(i);
        }
    };
    if b.touch {
        // The touch frame is short: the buttons stand side by side at the
        // panel's foot under their short words, and the note is left out.
        let gap = b.px(6.0);
        let count = seat.buttons.len() as f32;
        let w = (inner.width() - (count - 1.0) * gap) / count;
        let top = inner.bottom() - btn_h;
        painter.galley(
            egui::pos2(inner.left(), y),
            lb::paragraph(
                &painter,
                b,
                &seat.message,
                Face::B4,
                12.5,
                1.4,
                inner.width(),
                3,
            ),
            colour(palette::TEXT),
        );
        for (i, (_, short, primary)) in seat.buttons.iter().enumerate() {
            let at = egui::Rect::from_min_size(
                egui::pos2(inner.left() + i as f32 * (w + gap), top),
                egui::vec2(w, btn_h),
            );
            button(ui, i, at, short, *primary);
        }
        return pressed;
    }
    painter.galley(
        egui::pos2(inner.left(), y),
        lb::paragraph(
            &painter,
            b,
            &seat.message,
            Face::B4,
            12.5,
            1.45,
            inner.width(),
            5,
        ),
        colour(palette::TEXT),
    );
    // The foot's note, then the buttons above it, from the bottom.
    let foot = lb::paragraph(
        &painter,
        b,
        seat.foot,
        Face::M4,
        9.5,
        1.35,
        inner.width(),
        3,
    );
    let foot_top = inner.bottom() - foot.size().y;
    painter.galley(
        egui::pos2(inner.left(), foot_top),
        foot,
        colour(palette::TEXT_DISABLED),
    );
    let count = seat.buttons.len() as f32;
    let mut top = foot_top - b.px(8.0) - count * btn_h - (count - 1.0) * b.px(6.0);
    for (i, (label, _, primary)) in seat.buttons.iter().enumerate() {
        let at = egui::Rect::from_min_size(
            egui::pos2(inner.left(), top),
            egui::vec2(inner.width(), btn_h),
        );
        button(ui, i, at, label, *primary);
        top += btn_h + b.px(6.0);
    }
    pressed
}

/// **The games and the fields** (the board's first state): the callsign,
/// the four lists as one tab bar, the list, and DIRECT CONNECT beside
/// PASSWORD at the foot. On touch, where the height holds less, the callsign
/// and the two fields are the bar's fifth tab, CONNECT.
fn browse(ui: &mut Ui, b: B, rect: egui::Rect, page: &mut Page, id: egui::Id) {
    let painter = ui.painter().clone();
    let gap = b.px(8.0);
    let field_h = b.pick(32.0, 48.0);
    let connect_id = egui::Id::new("net-touch-connect");
    let mut connect = b.touch
        && ui
            .ctx()
            .data(|d| d.get_temp::<bool>(connect_id))
            .unwrap_or(false);
    let mut y = rect.top();
    // Why the last co-op lobby was left or would not have this player.
    if let Some(why) = crate::coop_remote::with(|l| l.error.clone()) {
        let galley = lb::paragraph(&painter, b, &why, Face::B4, 11.0, 1.35, rect.width(), 3);
        let h = galley.size().y;
        painter.galley(egui::pos2(rect.left(), y), galley, tone::RED_INK);
        y += h + gap;
        if why.contains("ADDONS") {
            let at = egui::Rect::from_min_size(
                egui::pos2(rect.left(), y),
                egui::vec2(rect.width(), field_h),
            );
            return_to_addons(ui, b, at, id.with("addons"));
            y += field_h + gap;
        }
    }
    let callsign = |ui: &mut Ui, page: &mut Page, y: f32, width: f32| -> f32 {
        lb::heading(ui.painter(), b, egui::pos2(rect.left(), y), "CALLSIGN");
        let at = egui::Rect::from_min_size(
            egui::pos2(rect.left(), y + b.px(15.0)),
            egui::vec2(width, field_h),
        );
        let hint = page.default_name.clone();
        let response = lb::field(
            ui,
            b,
            at,
            id.with("callsign"),
            &mut page.name,
            &hint,
            14.0,
            10.0,
            0.0,
            false,
            false,
        );
        crate::osk::offer(ui.ctx(), &response, "Callsign", &page.name, false);
        at.bottom()
    };
    let fields = |ui: &mut Ui, page: &mut Page, y: f32| -> f32 {
        let password_w = b.px(130.0);
        let address_w = rect.width() - password_w - b.px(6.0);
        lb::heading(
            ui.painter(),
            b,
            egui::pos2(rect.left(), y),
            "DIRECT CONNECT",
        );
        lb::heading(
            ui.painter(),
            b,
            egui::pos2(rect.left() + address_w + b.px(6.0), y),
            "PASSWORD",
        );
        let top = y + b.px(15.0);
        let address =
            egui::Rect::from_min_size(egui::pos2(rect.left(), top), egui::vec2(address_w, field_h));
        let response = lb::field(
            ui,
            b,
            address,
            id.with("address"),
            &mut page.address,
            "Host or host:port (default 47100)",
            12.0,
            10.0,
            0.0,
            false,
            false,
        )
        .on_hover_text("The first join pins the server's certificate. Later joins must match it.");
        crate::osk::offer(ui.ctx(), &response, "Direct connect", &page.address, false);
        if response.changed() {
            page.typed_address();
        }
        let password = egui::Rect::from_min_size(
            egui::pos2(address.right() + b.px(6.0), top),
            egui::vec2(password_w, field_h),
        );
        let response = lb::field(
            ui,
            b,
            password,
            id.with("password"),
            &mut page.password,
            "not saved",
            12.0,
            10.0,
            0.0,
            false,
            true,
        )
        .on_hover_text("Needed for a locked game. Cleared when you quit.");
        crate::osk::offer(ui.ctx(), &response, "Password", &page.password, true);
        address.bottom()
    };
    if !b.touch {
        y = callsign(ui, page, y, rect.width()) + gap;
    }
    // The four lists, one joined bar (and CONNECT on touch).
    let lists = [
        (List::Lan, "THIS NETWORK"),
        (List::Internet, "INTERNET"),
        (List::Favourites, "FAVOURITES"),
        (List::Recent, "RECENT"),
    ];
    let tab_h = b.pick(28.0, 48.0);
    let tabs = lists.len() + usize::from(b.touch);
    let tab_w = (rect.width() + (tabs as f32 - 1.0)) / tabs as f32;
    for (i, (list, label)) in lists.iter().enumerate() {
        let at = egui::Rect::from_min_size(
            egui::pos2(rect.left() + i as f32 * (tab_w - 1.0), y),
            egui::vec2(tab_w, tab_h),
        );
        let response = lb::tab(
            ui,
            b,
            at,
            id.with(("list", i)),
            label,
            page.list == *list && !connect,
            false,
            if b.touch { 11.0 } else { 10.5 },
        );
        // The open list's tab takes the page's first focus.
        if page.list == *list {
            super::menu_pages::claim_focus(ui, &response);
        }
        if response.clicked() {
            page.show(*list);
            connect = false;
        }
    }
    if b.touch {
        let at = egui::Rect::from_min_size(
            egui::pos2(rect.left() + lists.len() as f32 * (tab_w - 1.0), y),
            egui::vec2(tab_w, tab_h),
        );
        if lb::tab(
            ui,
            b,
            at,
            id.with("connect"),
            "CONNECT",
            connect,
            false,
            11.0,
        )
        .clicked()
        {
            connect = true;
        }
        ui.ctx().data_mut(|d| d.insert_temp(connect_id, connect));
    }
    y += tab_h + gap;
    if connect {
        let bottom = callsign(ui, page, y, rect.width());
        fields(ui, page, bottom + gap);
        return;
    }
    let list_bottom = if b.touch {
        rect.bottom()
    } else {
        let top = rect.bottom() - b.px(15.0) - field_h;
        fields(ui, page, top);
        top - gap
    };
    let area = egui::Rect::from_min_max(
        egui::pos2(rect.left(), y),
        egui::pos2(rect.right(), list_bottom),
    );
    let mut list_ui = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt("games"));
    list_ui.set_clip_rect(area.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical()
        .id_salt(("net-games", page.list as u8))
        .auto_shrink([false, false])
        .max_height(area.height())
        .show(&mut list_ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, b.px(4.0));
            match page.list {
                List::Lan => lan_list(ui, b, page),
                List::Internet => internet_list(ui, b, page),
                List::Favourites | List::Recent => kept_list(ui, b, page),
            }
        });
}

/// A line in a list that is no game: what the list is doing, or why it is
/// empty.
fn list_note(ui: &mut Ui, b: B, words: &str) {
    let width = ui.available_width();
    let galley = lb::paragraph(ui.painter(), b, words, Face::M4, 10.0, 1.4, width, 3);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, galley.size().y + b.px(4.0)),
        egui::Sense::hover(),
    );
    ui.painter()
        .galley(rect.min, galley, colour(palette::TEXT_MUTED));
}

/// What a row's press did.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Press {
    None,
    /// The row: picked for JOIN.
    Row,
    /// Its star: a favourite, or no longer.
    Star,
}

/// **A game's rules as its row says them**: the preset, then NO CLAN
/// where the game bars Clan Mechs and technology (ADR 0296; its LAN
/// reply's flag), beside them.
fn rules_said(info: &mercs_net::discovery::ServerInfo) -> String {
    if info.no_clan {
        format!("{} \u{00b7} NO CLAN", info.rules)
    } else {
        info.rules.clone()
    }
}

/// **The LAN's games** (ADR 0141): name, pilots of slots and ping; map,
/// rules and the address it is joined at; a game on another protocol or
/// build says it will refuse this one.
fn lan_list(ui: &mut Ui, b: B, page: &mut Page) {
    if let Some(error) = &page.browser_error {
        list_note(ui, b, error);
    } else if page.servers.is_empty() {
        list_note(ui, b, "Looking for LAN games\u{2026}");
    }
    let servers = page.servers.clone();
    for server in &servers {
        let info = &server.info;
        if let Some(lobby) = &info.lobby {
            lobby_row(ui, b, page, server, lobby.locked);
            continue;
        }
        let figures = format!(
            "{} of {} \u{00b7} {} ms",
            info.players,
            info.slots,
            server.ping.as_millis()
        );
        let detail = format!(
            "{} \u{00b7} {} \u{00b7} {}",
            info.map,
            rules_said(info),
            server.join_addresses()[0]
        );
        let warning = if info.protocol != mercs_net::msg::PROTOCOL_VERSION {
            Some("Another protocol: it refuses this build")
        } else if info.build != mercs_net::BUILD {
            Some("Another build: it refuses this one")
        } else {
            None
        };
        let saved = Saved {
            address: server.join_addresses()[0].to_string(),
            fingerprint: Some(info.fingerprint),
            name: info.name.clone(),
        };
        let pick = Pick::Lan(server.game_addr);
        match server_row(
            ui,
            b,
            page.selected.as_ref() == Some(&pick),
            page.is_favourite(&saved),
            &info.name,
            &figures,
            &detail,
            warning,
            false,
            Some(info.custom_designs),
        ) {
            Press::Row => page.select(pick),
            Press::Star => page.star(saved),
            Press::None => {}
        }
    }
}

/// **A co-op lobby's row on the LAN list** (ADR 0299), its lock drawn as an
/// internet lobby's is; picked, the footer's JOIN CO-OP joins it.
fn lobby_row(
    ui: &mut Ui,
    b: B,
    page: &mut Page,
    server: &mercs_net::discovery::LanServer,
    locked: bool,
) {
    let (title, figures, detail, warning) = lobby_row_said(server);
    let saved = Saved {
        address: server.lobby_address().to_string(),
        fingerprint: Some(server.info.fingerprint),
        name: title.clone(),
    };
    let pick = Pick::Lan(server.game_addr);
    match server_row(
        ui,
        b,
        page.selected.as_ref() == Some(&pick),
        page.is_favourite(&saved),
        &title,
        &figures,
        &detail,
        warning.as_deref(),
        locked,
        None,
    ) {
        Press::Row => page.select(pick),
        Press::Star => page.star(saved),
        Press::None => {}
    }
}

/// **What a co-op lobby's LAN row says** (ADR 0299): its title (the
/// company), its figures (the pilots in of the seats, the ping), its detail
/// (a co-op lobby, the commander, the contract or that none is chosen yet,
/// the rules, where it is joined), and what keeps it from a join: another
/// protocol or build, a mission in flight, every seat taken.
fn lobby_row_said(
    server: &mercs_net::discovery::LanServer,
) -> (String, String, String, Option<String>) {
    let info = &server.info;
    let title = if info.name.trim().is_empty() {
        "A co-op lobby".to_owned()
    } else {
        info.name.clone()
    };
    let figures = format!(
        "{} of {} pilots \u{00b7} {} ms",
        info.players,
        info.slots,
        server.ping.as_millis()
    );
    let commander = info
        .lobby
        .as_ref()
        .map(|l| l.commander.trim())
        .filter(|c| !c.is_empty())
        .map_or_else(String::new, |c| format!(" \u{00b7} commander {c}"));
    let contract = if info.map.trim().is_empty() {
        "no contract chosen yet".to_owned()
    } else {
        format!("contract {}", info.map.to_uppercase())
    };
    let detail = format!(
        "CO-OP LOBBY{commander} \u{00b7} {contract} \u{00b7} {} \u{00b7} {}",
        info.rules,
        server.lobby_address()
    );
    let warning = if info.protocol != mercs_net::msg::PROTOCOL_VERSION {
        Some("Another protocol: it refuses this build".to_owned())
    } else if info.build != mercs_net::BUILD {
        Some("Another build: it refuses this one".to_owned())
    } else {
        CoopPick::Lan(server.clone()).closed().map(|why| {
            let mut why = why.to_owned();
            if let Some(first) = why.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            why
        })
    };
    (title, figures, detail, warning)
}

/// **The internet's games** (ADR 0158): the master server's list, what it
/// is doing (asking, answered, unreachable and why), its filters and
/// order, and the rows.
fn internet_list(ui: &mut Ui, b: B, page: &mut Page) {
    let master = page.internet.master.clone();
    let master = if master.is_empty() {
        crate::net_browser::master_url()
    } else {
        master
    };
    let host = crate::net_browser::master_host(&master).to_owned();
    let now = std::time::Instant::now();
    // What the list is doing, beside its REFRESH.
    let status = master_status(page, &host, now);
    let width = ui.available_width();
    let btn_h = b.pick(24.0, 48.0);
    let (row, _) = ui.allocate_exact_size(egui::vec2(width, btn_h), egui::Sense::hover());
    let refresh_w = lb::button_width(ui.painter(), b, "REFRESH", Look::Small, 8.0);
    let at = egui::Rect::from_min_size(row.min, egui::vec2(refresh_w, btn_h));
    let id = ui.id().with("refresh");
    if lb::button(ui, b, at, id, "REFRESH", Look::Small, true).clicked() {
        page.internet.refresh();
    }
    // **Touch: the filters are one FILTERS button** beside REFRESH (the
    // owner, 2026-12-17: the filter buttons "occupy too much space and
    // should probably be behind a single filter button instead that pops
    // them out when tapped"). It says how many are
    // changed from the usual and stays lit while any is.
    let mut taken = refresh_w + b.px(8.0);
    if b.touch && page.internet.rows_at.is_some() {
        let set = page.filters.changed();
        let words = if set == 0 {
            "FILTERS".to_owned()
        } else {
            format!("FILTERS \u{00b7} {set}")
        };
        let w = lb::tab_width(ui.painter(), b, &words, 12.0, 14.0);
        let at = egui::Rect::from_min_size(
            egui::pos2(row.left() + taken, row.top()),
            egui::vec2(w, btn_h),
        );
        let id = ui.id().with("filters-open");
        if lb::tab(
            ui,
            b,
            at,
            id,
            &words,
            page.filters_open || set > 0,
            page.filters_open,
            12.0,
        )
        .clicked()
        {
            page.filters_open = !page.filters_open;
        }
        taken += w + b.px(8.0);
    }
    let galley = lb::paragraph(
        ui.painter(),
        b,
        &status,
        Face::M4,
        9.5,
        1.25,
        width - taken,
        2,
    );
    ui.painter().galley(
        egui::pos2(row.left() + taken, row.center().y - galley.size().y * 0.5),
        galley,
        colour(palette::TEXT_MUTED),
    );
    if let Some(error) = page.internet.error() {
        let error = error.to_owned();
        master_box(ui, b, &host, &error, !page.internet.rows.is_empty());
    }
    // Filters over no list at all would only say nothing twice.
    if page.internet.rows_at.is_none() {
        page.filters_open = false;
    } else if !b.touch {
        filters_row(ui, b, page, false);
    } else if page.filters_open {
        // Popped out over the list's first rows, which keep their place.
        let width = ui.available_width();
        let at = ui.cursor().min;
        let context = ui.ctx().clone();
        egui::Area::new(egui::Id::new("net-touch-filters"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .constrain(false)
            .show(&context, |ui| {
                egui::Frame::new()
                    .fill(colour(palette::FIELD_BLACK))
                    .stroke(egui::Stroke::new(1.0, colour(palette::AMBER)))
                    .inner_margin(b.px(8.0))
                    .show(ui, |ui| {
                        ui.set_width(width - 2.0 * b.px(8.0));
                        if filters_row(ui, b, page, true) {
                            page.filters_open = false;
                        }
                    });
            });
    }
    let rows = page.listed();
    if rows.is_empty() && page.internet.rows_at.is_some() {
        list_note(
            ui,
            b,
            if page.internet.rows.is_empty() {
                "The master lists no games now."
            } else {
                "No games match these filters."
            },
        );
    }
    for row in &rows {
        listed_row(ui, b, page, row, Pick::Listed(row.id.clone()), None);
    }
}

/// One of the master's games as a row, starred by its certificate.
fn listed_row(ui: &mut Ui, b: B, page: &mut Page, row: &Listed, pick: Pick, kept: Option<&Saved>) {
    let mut detail = format!(
        "{} \u{00b7} {}",
        row.map,
        row.figures(page.lan_ping(&row.fingerprint))
    );
    detail.push_str(&format!(" \u{00b7} {}", row.endpoint));
    if kept.is_some() {
        detail.push_str(" \u{00b7} listed now");
    }
    let saved = kept.cloned().unwrap_or_else(|| Saved {
        address: row.endpoint.clone(),
        fingerprint: Some(row.fingerprint),
        name: row.name.clone(),
    });
    let warning = row.warning();
    match server_row(
        ui,
        b,
        page.selected.as_ref() == Some(&pick),
        page.is_favourite(&saved),
        &row.name,
        "",
        &detail,
        warning.as_deref(),
        row.locked,
        None,
    ) {
        Press::Row => page.select(pick),
        Press::Star => page.star(saved),
        Press::None => {}
    }
}

/// The internet list's line beside REFRESH.
fn master_status(page: &Page, host: &str, now: std::time::Instant) -> String {
    let internet = &page.internet;
    let age = |at: std::time::Instant| crate::net_browser::age(now, at);
    let mut line = match (internet.rows_at, internet.error()) {
        (_, Some(_)) if internet.in_flight.is_none() => format!(
            "No answer from {host}; asked {}.",
            internet
                .last
                .as_ref()
                .map_or_else(String::new, |f| age(f.asked))
        ),
        (Some(at), _) => format!(
            "{} listed by {host}, {} \u{00b7} {} shown.",
            games(internet.rows.len()),
            age(at),
            page.listed().len()
        ),
        (None, _) => format!("Asking the master server at {host}\u{2026}"),
    };
    if internet.in_flight.is_some() && internet.rows_at.is_some() {
        line.push_str(" Asking again\u{2026}");
    }
    line
}

fn games(n: usize) -> String {
    match n {
        1 => "1 game".to_owned(),
        n => format!("{n} games"),
    }
}

/// **The master unreachable** (today's normal: it is not live yet): said
/// plainly, with the reason, and what works without it.
fn master_box(ui: &mut Ui, b: B, host: &str, error: &str, has_rows: bool) {
    // The reason as the client met it, named by the host once.
    let mut reason = if error.contains(host) {
        error.to_owned()
    } else {
        format!("{host}: {error}")
    };
    if !reason.ends_with('.') {
        reason.push('.');
    }
    let mut lines = vec![
        reason,
        "Checking for internet games every 15 seconds.".to_owned(),
        "LAN, direct join and saved servers still work.".to_owned(),
    ];
    if has_rows {
        lines.insert(1, "The games below are from its last answer.".to_owned());
    }
    let width = ui.available_width();
    let inner_w = width - b.px(20.0);
    let body = lb::paragraph(
        ui.painter(),
        b,
        &lines.join(" "),
        Face::B4,
        11.0,
        1.4,
        inner_w,
        6,
    );
    let height = b.px(8.0 + 12.0 + 5.0) + body.size().y + b.px(8.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter().clone();
    lb::boxed(&painter, rect, tone::amber(0.08), tone::amber(0.45));
    let x = rect.left() + b.px(10.0);
    lb::left(
        &painter,
        x,
        rect.top() + b.px(8.0 + 6.0),
        lb::text(
            &painter,
            b,
            "THE MASTER SERVER CANNOT BE REACHED",
            Face::C7,
            12.0,
            0.08,
            Some(inner_w),
        ),
        colour(palette::AMBER_BRIGHT),
    );
    painter.galley(
        egui::pos2(x, rect.top() + b.px(8.0 + 12.0 + 5.0)),
        body,
        colour(palette::TEXT),
    );
}

/// The internet list's filters and order, as chips that step or switch,
/// wrapped to the list's width. `popped` (touch, out from the FILTERS
/// button) ends them with DONE; answers whether that was pressed.
fn filters_row(ui: &mut Ui, b: B, page: &mut Page, popped: bool) -> bool {
    let any = |v: &Option<String>| v.as_deref().map(str::to_uppercase);
    let rules: Vec<String> = RULES.iter().map(|r| (*r).to_owned()).collect();
    let mut modes: Vec<String> = crate::net_browser::MODES
        .iter()
        .map(|m| (*m).to_owned())
        .collect();
    for seen in &page.internet.seen_modes {
        if !modes.iter().any(|m| m.eq_ignore_ascii_case(seen)) {
            modes.push(seen.clone());
        }
    }
    let maps: Vec<String> = page.internet.seen_maps.iter().cloned().collect();
    let regions: Vec<String> = REGIONS.iter().map(|(c, _)| (*c).to_owned()).collect();
    let label = |name: &str, v: Option<String>| {
        format!("{name}: {}", v.unwrap_or_else(|| "ANY".to_owned()))
    };
    let filters = &page.filters;
    let region = filters
        .region
        .as_deref()
        .map(|r| crate::net_browser::region_name(r).to_uppercase());
    let mut chips = vec![
        (label("RULES", any(&filters.rules)), filters.rules.is_some()),
        (label("MODE", any(&filters.mode)), filters.mode.is_some()),
        (label("MAP", any(&filters.map)), filters.map.is_some()),
        (label("REGION", region), filters.region.is_some()),
        ("NOT FULL".to_owned(), filters.not_full),
        ("THIS VERSION ONLY".to_owned(), filters.this_version),
    ];
    let clear = filters.any();
    if clear {
        chips.push(("CLEAR".to_owned(), false));
    }
    chips.push((format!("SORT: {}", page.sort.label()), false));
    let sort = chips.len() - 1;
    if popped {
        chips.push(("DONE".to_owned(), true));
    }
    // Lay the chips out, wrapping, then take the room they need.
    let (chip_h, size, pad, gap) = (
        b.pick(24.0, 48.0),
        if b.touch { 12.0 } else { 10.0 },
        if b.touch { 14.0 } else { 8.0 },
        b.px(6.0),
    );
    let width = ui.available_width();
    let origin = ui.cursor().min;
    let (mut x, mut y) = (0.0_f32, 0.0_f32);
    let mut places = Vec::new();
    for (words, _) in &chips {
        let w = lb::tab_width(ui.painter(), b, words, size, pad);
        if x > 0.0 && x + w > width {
            x = 0.0;
            y += chip_h + gap;
        }
        places.push(egui::Rect::from_min_size(
            origin + egui::vec2(x, y),
            egui::vec2(w, chip_h),
        ));
        x += w + gap;
    }
    ui.allocate_exact_size(egui::vec2(width, y + chip_h), egui::Sense::hover());
    let id = ui.id().with("filters");
    let mut pressed = None;
    for (i, ((words, on), at)) in chips.iter().zip(&places).enumerate() {
        if lb::tab(ui, b, *at, id.with(i), words, *on, true, size).clicked() {
            pressed = Some(i);
        }
    }
    let filters = &mut page.filters;
    match pressed {
        Some(0) => filters.rules = step(&rules, &filters.rules),
        Some(1) => filters.mode = step(&modes, &filters.mode),
        Some(2) => filters.map = step(&maps, &filters.map),
        Some(3) => filters.region = step(&regions, &filters.region),
        Some(4) => filters.not_full = !filters.not_full,
        Some(5) => filters.this_version = !filters.this_version,
        Some(6) if clear => *filters = crate::net_browser::Filters::default(),
        Some(i) if i == sort => page.sort = page.sort.next(),
        Some(_) => return true,
        None => {}
    }
    false
}

/// **The favourites or the recent servers**: each joinable at its kept
/// address with its kept certificate; a favourite the master or the LAN
/// lists now shows its live entry.
fn kept_list(ui: &mut Ui, b: B, page: &mut Page) {
    let favourites = page.list == List::Favourites;
    let kept = if favourites {
        page.favourites.clone()
    } else {
        page.recent.clone()
    };
    if kept.is_empty() {
        list_note(
            ui,
            b,
            if favourites {
                "Star a game to save it here."
            } else {
                "Your last ten servers appear here."
            },
        );
        return;
    }
    if let Some(error) = page.internet.error() {
        list_note(
            ui,
            b,
            &format!("Directory unavailable ({error}). Using saved addresses."),
        );
    }
    for saved in &kept {
        let pick = Pick::Saved(saved.clone());
        if let Some(live) = page.live(saved).cloned() {
            listed_row(ui, b, page, &live, pick, Some(saved));
            continue;
        }
        let designs = page.live_lan(saved).map(|lan| lan.info.custom_designs);
        let (title, figures, detail) = if let Some(lan) = page.live_lan(saved) {
            let info = &lan.info;
            (
                info.name.clone(),
                format!(
                    "{} of {} \u{00b7} {} ms",
                    info.players,
                    info.slots,
                    lan.ping.as_millis()
                ),
                format!(
                    "{} \u{00b7} {} \u{00b7} on this network at {}",
                    info.map,
                    rules_said(info),
                    lan.join_addresses()[0]
                ),
            )
        } else {
            let pinned = if saved.fingerprint.is_some() {
                "its certificate pinned"
            } else {
                "no certificate kept: the first connection records it"
            };
            let at = if saved.name == saved.address {
                "a direct connect".to_owned()
            } else {
                saved.address.clone()
            };
            (
                saved.name.clone(),
                String::new(),
                format!("{at} \u{00b7} not listed now \u{00b7} {pinned}"),
            )
        };
        match server_row(
            ui,
            b,
            page.selected.as_ref() == Some(&pick),
            page.is_favourite(saved),
            &title,
            &figures,
            &detail,
            None,
            false,
            designs,
        ) {
            Press::Row => page.select(pick),
            Press::Star => page.star(saved.clone()),
            Press::None => {}
        }
    }
}

/// The side of a row's star, in board pixels: a control of its own.
fn star_side(b: B) -> f32 {
    b.pick(28.0, 48.0)
}

/// **A game in a list** (the board's game row): its name with its pilots
/// and ping at the right, then its map, mode and address, with STOCK ONLY
/// or CUSTOM ALLOWED at the right while a custom design is preferred, as
/// the game says (`designs`: its LAN reply's flag, protocol 30; `None` where
/// nothing says, a listed game's, whose join answers); a warning under them
/// when something stands in the way; the picked one held lit; and a star at
/// its right, which the board does not draw and a favourite needs.
#[allow(clippy::too_many_arguments)]
fn server_row(
    ui: &mut Ui,
    b: B,
    selected: bool,
    starred: bool,
    title: &str,
    figures: &str,
    detail: &str,
    warning: Option<&str>,
    locked: bool,
    designs: Option<bool>,
) -> Press {
    let width = ui.available_width();
    let height = b.pick(44.0, 56.0) + if warning.is_some() { b.px(13.0) } else { 0.0 };
    // **The row and its star are two controls side by side** (round
    // eight): the row's press stops short of the star's square, so the
    // keys' arrows reach the star as the pad's Right does (egui's arrows
    // pass over a control that lies inside another's rectangle).
    let (id, rect) = ui.allocate_space(egui::vec2(width, height));
    let side = star_side(b);
    let area = egui::Rect::from_center_size(
        egui::pos2(rect.right() - b.px(4.0) - side * 0.5, rect.center().y),
        egui::Vec2::splat(side),
    );
    let row_at = rect.with_max_x(area.left() - 2.0);
    let response = ui::follow_focus(ui.interact(row_at, id, egui::Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(detail);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, title)
    });
    super::menu_pages::claim_focus(ui, &response);
    let hot = response.hovered() || response.has_focus();
    let painter = ui.painter().clone();
    painter.rect_filled(
        rect,
        0.0,
        if selected {
            tone::amber(0.12)
        } else {
            tone::white(if hot { 0.06 } else { 0.03 })
        },
    );
    lb::outline(
        &painter,
        rect,
        1.0,
        if selected {
            colour(palette::AMBER)
        } else {
            tone::white(if hot { 0.25 } else { 0.1 })
        },
    );
    let x = rect.left() + b.px(10.0);
    let right = row_at.right() - b.px(6.0);
    let (top, mid) = if b.touch {
        (rect.top() + b.px(19.0), rect.top() + b.px(38.0))
    } else {
        (rect.top() + b.px(14.0), rect.top() + b.px(30.0))
    };
    // The first line: the name, and the pilots and ping at its right.
    let mut name_right = right;
    if !figures.is_empty() {
        name_right = lb::right(
            &painter,
            right,
            top,
            lb::text(&painter, b, figures, Face::M4, 10.0, 0.0, None),
            colour(palette::TEXT_MUTED),
        ) - b.px(6.0);
    }
    lb::left(
        &painter,
        x,
        top,
        lb::text(
            &painter,
            b,
            title,
            Face::C7,
            if b.touch { 15.0 } else { 13.0 },
            0.04,
            Some(name_right - x),
        ),
        if selected {
            colour(palette::AMBER_BRIGHT)
        } else {
            colour(palette::TEXT_TITLE)
        },
    );
    // The second: where and what, and what the server will fly.
    let mut detail_right = right;
    if locked {
        paint_padlock(&painter, b, egui::pos2(right - b.px(6.0), mid), selected);
        detail_right -= b.px(18.0);
    }
    if design_bay::custom_seat()
        && let Some(custom) = designs
    {
        let (tag, ink) = if custom {
            ("CUSTOM ALLOWED", tone::GREEN_INK)
        } else {
            ("STOCK ONLY", tone::AMBER_MID)
        };
        detail_right = lb::right(
            &painter,
            detail_right,
            mid,
            lb::text(&painter, b, tag, Face::C6, 9.5, 0.1, None),
            ink,
        ) - b.px(6.0);
    }
    lb::left(
        &painter,
        x,
        mid,
        lb::text(
            &painter,
            b,
            detail,
            Face::M4,
            10.0,
            0.0,
            Some(detail_right - x),
        ),
        colour(palette::TEXT_MUTED),
    );
    if let Some(warning) = warning {
        lb::left(
            &painter,
            x,
            mid + b.px(13.0),
            lb::text(&painter, b, warning, Face::M4, 9.5, 0.0, Some(right - x)),
            tone::RED_INK,
        );
    }
    // The star at the row's right: its own press, lit under the pointer
    // or the focus (the pad's Right from the row, the keys' Tab or Right;
    // A, Enter or Space presses it).
    let star = ui::follow_focus(ui.interact(area, id.with("star"), egui::Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    star.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, starred, "Favourite")
    });
    if star.has_focus() {
        // **The keys' Left from a star is its own row**, as the pad's Left
        // is. Left to itself egui's arrow weighs a tab above the list as
        // nearer than the row beside it, whose centre lies far to the left.
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                star.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
        });
        if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            ui.memory_mut(|m| m.request_focus(id));
        }
    }
    let star_hot = star.hovered() || star.has_focus();
    paint_star(
        &painter,
        area.center(),
        b.pick(7.0, 10.0),
        starred,
        star_hot,
    );
    if b.touch {
        for (r, at) in [(&response, row_at), (&star, area)] {
            if r.has_focus() {
                ui::touch::kit::ring(&painter, at, ui::touch::kit::Ring::Inside);
            }
        }
    }
    if star.clicked() {
        Press::Star
    } else if response.clicked() {
        Press::Row
    } else {
        Press::None
    }
}

/// **A padlock** (a listed game whose host set a password): a body and a
/// shackle, drawn, so the glyph atlas holds nothing for it.
fn paint_padlock(painter: &egui::Painter, b: B, centre: egui::Pos2, selected: bool) {
    let ink = if selected {
        colour(palette::AMBER_BRIGHT)
    } else {
        colour(palette::TEXT_MUTED)
    };
    let k = b.px(1.0) * 0.6;
    let body = egui::Rect::from_center_size(
        centre + egui::vec2(0.0, 4.0 * k),
        egui::vec2(16.0 * k, 12.0 * k),
    );
    painter.rect_filled(body, 2.0 * k, ink);
    let stroke = egui::Stroke::new(2.0 * k, ink);
    let (left, right, top) = (
        body.left() + 3.5 * k,
        body.right() - 3.5 * k,
        body.top() - 6.0 * k,
    );
    for segment in [
        [
            egui::pos2(left, body.top()),
            egui::pos2(left, top + 3.0 * k),
        ],
        [
            egui::pos2(right, body.top()),
            egui::pos2(right, top + 3.0 * k),
        ],
        [
            egui::pos2(left + 1.5 * k, top),
            egui::pos2(right - 1.5 * k, top),
        ],
        [
            egui::pos2(left, top + 3.0 * k),
            egui::pos2(left + 1.5 * k, top),
        ],
        [
            egui::pos2(right, top + 3.0 * k),
            egui::pos2(right - 1.5 * k, top),
        ],
    ] {
        painter.line_segment(segment, stroke);
    }
}

/// A five-pointed star: filled amber when starred, an outline otherwise.
fn paint_star(painter: &egui::Painter, centre: egui::Pos2, radius: f32, filled: bool, hot: bool) {
    let point = |i: usize, r: f32| {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        centre + egui::vec2(a.cos(), a.sin()) * r
    };
    let outline: Vec<egui::Pos2> = (0..10)
        .map(|i| point(i, if i % 2 == 0 { radius } else { radius * 0.45 }))
        .collect();
    let ink_of = if filled {
        colour(if hot {
            palette::AMBER_BRIGHT
        } else {
            palette::AMBER
        })
    } else if hot {
        colour(palette::AMBER_BRIGHT)
    } else {
        colour(palette::TEXT_MUTED)
    };
    if filled {
        // A concave shape, filled as its convex middle and five points.
        let inner: Vec<egui::Pos2> = (0..5).map(|i| outline[2 * i + 1]).collect();
        painter.add(egui::Shape::convex_polygon(
            inner,
            ink_of,
            egui::Stroke::NONE,
        ));
        for i in 0..5 {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    outline[(2 * i + 9) % 10],
                    outline[2 * i],
                    outline[2 * i + 1],
                ],
                ink_of,
                egui::Stroke::NONE,
            ));
        }
    } else {
        painter.add(egui::Shape::closed_line(
            outline,
            egui::Stroke::new(1.5, ink_of),
        ));
    }
}

/// "the Timber Wolf", from an offered Mech's label.
fn short_mech(mech: &Offered) -> String {
    let name = mech.label.split(" (").next().unwrap_or(&mech.label);
    format!("the {name}")
}

/// **The join that failed** (the board's red panel, and item 22): the
/// notice the command line shows in a window of its own (`net_notice`), in
/// the right column, with what to do about it.
///
/// TROUBLESHOOT, RETRY and BACK TO THE GAMES sit under the notice's words
/// and above everything long, so a pad's step reaches them. RETRY runs the
/// same join again to the game still selected, with the Mech, callsign and
/// password as they stand, and asks for the seat afresh. BACK TO THE GAMES
/// puts the notice away and keeps the selection. The troubleshooter, open,
/// says the step that failed, then offers one bounded check of the selected
/// address, which can be cancelled, and a redacted summary, copied when and
/// only when its button is pressed; under them, what is known and what to
/// try, in [`crate::net_diagnosis`]'s words.
#[allow(clippy::too_many_lines)]
fn failed(ui: &mut Ui, b: B, rect: egui::Rect, page: &mut Page, id: egui::Id) {
    let Some(refusal) = page.refusal.clone() else {
        return;
    };
    let painter = ui.painter().clone();
    lb::boxed(
        &painter,
        rect,
        egui::Color32::from_rgba_unmultiplied(8, 8, 10, 230),
        tone::RED,
    );
    let inner = rect.shrink(b.pick(16.0, 12.0));
    let mut panel = ui.new_child(egui::UiBuilder::new().max_rect(inner).id_salt("failed"));
    panel.set_clip_rect(inner.intersect(ui.clip_rect()));
    let open = page.troubleshoot.open;
    egui::ScrollArea::vertical()
        .id_salt("net-failed")
        .auto_shrink([false, false])
        .max_height(inner.height())
        .show(&mut panel, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, b.px(6.0));
            let width = ui.available_width();
            let put = |ui: &mut Ui, galley: std::sync::Arc<egui::Galley>, ink: egui::Color32| {
                let (at, _) = ui.allocate_exact_size(egui::vec2(width, galley.size().y), egui::Sense::hover());
                ui.painter().galley(at.min, galley, ink);
            };
            let words = |ui: &mut Ui, text: &str, ink: egui::Color32| {
                let galley = lb::paragraph(ui.painter(), b, text, Face::B4, 12.5, 1.45, width, 12);
                put(ui, galley, ink);
            };
            let small = |ui: &mut Ui, text: &str| {
                let galley = lb::paragraph(ui.painter(), b, text, Face::M4, 10.0, 1.35, width, 8);
                put(ui, galley, colour(palette::TEXT_MUTED));
            };
            let heading = |ui: &mut Ui, text: &str| {
                let galley = lb::text(ui.painter(), b, text, Face::C6, 10.0, 0.14, Some(width));
                put(ui, galley, colour(palette::AMBER_DIM));
            };
            // The buttons of a row, wrapped to the panel; answers the one
            // pressed.
            let row = |ui: &mut Ui, key: &str, buttons: &[(&str, Look)]| -> Option<usize> {
                let btn_h = b.pick(30.0, 48.0);
                let gap = b.px(6.0);
                let origin = ui.cursor().min;
                let (mut x, mut y) = (0.0_f32, 0.0_f32);
                let mut places = Vec::new();
                for (label, look) in buttons {
                    let w = lb::button_width(ui.painter(), b, label, *look, 12.0);
                    if x > 0.0 && x + w > width {
                        x = 0.0;
                        y += btn_h + gap;
                    }
                    places.push(egui::Rect::from_min_size(origin + egui::vec2(x, y), egui::vec2(w, btn_h)));
                    x += w + gap;
                }
                ui.allocate_exact_size(egui::vec2(width, y + btn_h), egui::Sense::hover());
                let mut pressed = None;
                for (i, ((label, look), at)) in buttons.iter().zip(&places).enumerate() {
                    if lb::button(ui, b, *at, id.with((key, i)), label, *look, true).clicked() {
                        pressed = Some(i);
                    }
                }
                pressed
            };
            let title = lb::paragraph(ui.painter(), b, &refusal.title.to_uppercase(), Face::C7, 15.0, 1.15, width, 2);
            put(ui, title, tone::RED_INK);
            for line in &refusal.lines {
                words(ui, line, colour(palette::TEXT));
            }
            // The step that failed, as the standalone notice says it.
            if let Some(step) = refusal.step_line() {
                small(ui, &step);
            }
            if refusal.lines.iter().any(|s| s.contains("ADDONS")) {
                let (at, _) = ui.allocate_exact_size(egui::vec2(width, b.pick(30.0, 48.0)), egui::Sense::hover());
                return_to_addons(ui, b, at, id.with("addons"));
            }
            // What to do about it.
            let mut buttons: Vec<(&str, Look)> = Vec::new();
            let diagnosed = page.diagnosis().is_some();
            if diagnosed {
                buttons.push((if open { "HIDE TROUBLESHOOTING" } else { "TROUBLESHOOT" }, Look::Outline));
            }
            let can_retry = page.retry_available();
            if can_retry {
                buttons.push(("RETRY", Look::Primary));
            }
            buttons.push(("BACK TO THE GAMES", Look::Outline));
            match row(ui, "act", &buttons).map(|i| buttons[i].0) {
                Some("TROUBLESHOOT" | "HIDE TROUBLESHOOTING") => page.troubleshoot(!open),
                Some("RETRY") => {
                    page.retry();
                }
                Some(_) => page.dismiss_refusal(),
                None => {}
            }
            let Some(diagnosis) = page.diagnosis().filter(|_| page.troubleshoot.open) else {
                return;
            };
            ui.add_space(b.px(4.0));
            heading(ui, "STEP THAT FAILED");
            words(ui, diagnosis.phase.said(), colour(palette::TEXT));
            // The panel's actions before its reading: a pad's step goes
            // only to a control on screen, and on a phone's height the
            // reading alone is taller than the screen.
            let checking = page.rechecking();
            let checkable = checking.is_some() || page.recheck_available();
            let mut checks: Vec<(&str, Look)> = Vec::new();
            if checking.is_some() {
                checks.push(("CANCEL CHECK", Look::Outline));
            } else if checkable {
                checks.push(("CHECK AGAIN", Look::Outline));
            }
            checks.push((
                if page.troubleshoot.copied {
                    "SUMMARY COPIED"
                } else {
                    "COPY SUMMARY"
                },
                Look::Outline,
            ));
            match row(ui, "check", &checks).map(|i| checks[i].0) {
                Some("CANCEL CHECK") => page.cancel_recheck(),
                Some("CHECK AGAIN") => {
                    page.start_recheck();
                }
                Some(_) => {
                    page.copy_summary();
                }
                None => {}
            }
            if let Some(elapsed) = checking {
                words(
                    ui,
                    &format!("Checking the selected address\u{2026} {:.0} s", elapsed.as_secs_f32()),
                    colour(palette::AMBER_BRIGHT),
                );
                ui.ctx().request_repaint();
            } else if let Some(result) = page.troubleshoot.result {
                words(ui, &result.said(), colour(palette::AMBER_BRIGHT));
            }
            heading(ui, "WHAT IS KNOWN");
            words(ui, diagnosis.reason.known(), colour(palette::TEXT));
            heading(ui, "WHAT TO TRY");
            for (index, advice) in diagnosis.advice(true).iter().enumerate() {
                words(ui, &format!("{}. {advice}", index + 1), colour(palette::TEXT));
            }
            if !diagnosis.retry_may_help() {
                small(ui, "Retrying without changing that will get the same answer.");
            }
            if checkable {
                small(
                    ui,
                    "CHECK AGAIN asks the selected game's address once, for up to 4 seconds. No seat is requested and nothing else is contacted.",
                );
            }
            small(
                ui,
                "COPY SUMMARY copies this build, the step, the time and the advice. It leaves out addresses, names, passwords and keys, and goes nowhere unless you paste it.",
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pad_bindings::MenuNav;

    /// **A game that bars Clan Mechs and technology says so beside its
    /// rules** (ADR 0296), and one that allows them (every server before,
    /// whose reply has no such byte) reads as it did.
    #[test]
    fn a_game_that_bars_clan_technology_says_so_beside_its_rules() {
        let allowed = mercs_net::discovery::ServerInfo {
            rules: "Enhanced".to_owned(),
            ..Default::default()
        };
        assert_eq!(rules_said(&allowed), "Enhanced");
        let barred = mercs_net::discovery::ServerInfo {
            no_clan: true,
            ..allowed
        };
        assert_eq!(rules_said(&barred), "Enhanced \u{00b7} NO CLAN");
    }

    /// **A co-op lobby's LAN row** (ADR 0299): the company, its pilots of
    /// four, a co-op lobby with its commander, the contract or that none is
    /// chosen, the rules and where it is joined; full or in flight said as
    /// what keeps it from a join; another build said first.
    #[test]
    fn a_lan_lobby_row_says_the_company_commander_contract_and_seats() {
        use mercs_net::discovery::{LanServer, LobbyInfo, PLAYS_IPV4, ServerInfo};
        let at: std::net::SocketAddr = "192.168.7.32:47199".parse().unwrap();
        let row = |players: u8, map: &str, in_flight: bool, build: &str| LanServer {
            game_addr: "192.168.7.32:47100".parse().unwrap(),
            answered_from: at,
            addresses: vec![at],
            info: ServerInfo {
                name: "Hanson's Roughriders".to_owned(),
                map: map.to_owned(),
                players,
                slots: 4,
                rules: "Enhanced".to_owned(),
                protocol: mercs_net::msg::PROTOCOL_VERSION,
                build: build.to_owned(),
                game_port: 47100,
                game_families: PLAYS_IPV4,
                game_ips: vec!["192.168.7.32".parse().unwrap()],
                lobby: Some(LobbyInfo {
                    commander: "Gideon".to_owned(),
                    locked: true,
                    in_flight,
                }),
                ..ServerInfo::default()
            },
            ping: std::time::Duration::from_millis(3),
            last_seen: std::time::Instant::now(),
        };
        let (title, figures, detail, warning) =
            lobby_row_said(&row(2, "mas4cam1", false, mercs_net::BUILD));
        assert_eq!(title, "Hanson's Roughriders");
        assert_eq!(figures, "2 of 4 pilots \u{00b7} 3 ms");
        assert_eq!(
            detail,
            "CO-OP LOBBY \u{00b7} commander Gideon \u{00b7} contract MAS4CAM1 \u{00b7} Enhanced \u{00b7} 192.168.7.32:47100"
        );
        assert_eq!(warning, None);
        let (_, _, detail, _) = lobby_row_said(&row(1, "", false, mercs_net::BUILD));
        assert!(detail.contains("no contract chosen yet"), "{detail}");
        let (_, _, _, full) = lobby_row_said(&row(4, "", false, mercs_net::BUILD));
        assert_eq!(full.as_deref(), Some("Full: every seat is taken"));
        let (_, _, _, flying) = lobby_row_said(&row(2, "", true, mercs_net::BUILD));
        assert_eq!(
            flying.as_deref(),
            Some("In flight: it takes no one until its mission is settled")
        );
        let (_, _, _, other) = lobby_row_said(&row(2, "", true, "another"));
        assert_eq!(other.as_deref(), Some("Another build: it refuses this one"));
    }

    /// The page drawn as the title draws it, a board across the screen;
    /// the focused control's rectangle after, in points.
    fn frame(host: &mut crate::ui::UiHost) -> Option<egui::Rect> {
        let mut rect = None;
        for _ in 0..2 {
            let _ = host.run((1280, 800), |context| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(context, |ui| {
                        let _ = multiplayer(ui, None);
                    });
                rect = context
                    .memory(egui::Memory::focused)
                    .and_then(|id| context.read_response(id))
                    .map(|r| r.rect);
            });
        }
        rect
    }

    fn kept(name: &str, last: u8) -> Saved {
        Saved {
            address: format!("203.0.113.{last}:47100"),
            fingerprint: Some([last; 32]),
            name: name.to_owned(),
        }
    }

    /// A game's row: most of the right column wide, two lines high.
    fn is_row(rect: egui::Rect) -> bool {
        rect.width() > 300.0 && (48.0..90.0).contains(&rect.height())
    }

    /// A row's star: the one square control that small.
    fn is_star(rect: egui::Rect) -> bool {
        (rect.width() - rect.height()).abs() < 1.0 && (28.0..56.0).contains(&rect.width())
    }

    /// **The star by the pad and by the keys** (the owner's round-seven
    /// flight: "the star works with the mouse only"): the pad steps down
    /// to a server's row, right to its star, and A stars it and A again
    /// unstars it; on the keys, Tab from a row is its star, Enter or Space
    /// presses it, and Tab goes on to the next row.
    #[test]
    fn the_star_is_reached_by_the_pad_and_the_keys() {
        let first = kept("Snord's Irregulars", 20);
        let second = kept("Kell Hounds", 21);
        crate::net_shell::with(|page| {
            page.recent = vec![first.clone(), second.clone()];
            page.favourites.clear();
            page.show(List::Recent);
            page.scroll_to_list = true;
        });
        let mut host = crate::ui::UiHost::new();
        let mut at = frame(&mut host);
        // Down until a server's row has the focus.
        let mut steps = 0;
        while !at.is_some_and(is_row) {
            assert!(steps < 16, "no row reached: the focus at {at:?}");
            host.push_pad_step(MenuNav::Down);
            at = frame(&mut host);
            steps += 1;
        }
        let row = at.unwrap();
        // Right: the row's star.
        host.push_pad_step(MenuNav::Right);
        let star = frame(&mut host).expect("a focus");
        assert!(
            is_star(star) && row.y_range().contains(star.center().y) && star.left() > row.right(),
            "the star of the row at {row:?}, not {star:?}"
        );
        host.push_pad_step(MenuNav::Accept);
        let _ = frame(&mut host);
        assert!(
            crate::net_shell::with(|page| page.is_favourite(&first)),
            "A on the star stars the row's server"
        );
        assert!(!crate::net_shell::with(|page| page.is_favourite(&second)));
        host.push_pad_step(MenuNav::Accept);
        let _ = frame(&mut host);
        assert!(
            !crate::net_shell::with(|page| page.is_favourite(&first)),
            "A again unstars it"
        );
        // Left: back to the row, which A picks for JOIN.
        host.push_pad_step(MenuNav::Left);
        assert_eq!(frame(&mut host), Some(row), "Left goes back to the row");
        // The keys' arrows as the pad's steps.
        host.push_key(egui::Key::ArrowRight);
        let by_arrow = frame(&mut host);
        assert!(
            by_arrow.is_some_and(is_star),
            "ArrowRight: the star, not {by_arrow:?}"
        );
        host.push_key(egui::Key::ArrowLeft);
        assert_eq!(frame(&mut host), Some(row), "ArrowLeft: the row");

        // The keys: Tab from the row is its star, then the next row, then
        // its star; Space presses it.
        host.push_key(egui::Key::Tab);
        assert!(frame(&mut host).is_some_and(is_star), "Tab: the star");
        host.push_key(egui::Key::Tab);
        let next = frame(&mut host).expect("a focus");
        assert!(
            is_row(next) && next.top() > row.top(),
            "Tab: the next row, not {next:?}"
        );
        host.push_key(egui::Key::Tab);
        assert!(frame(&mut host).is_some_and(is_star), "Tab: its star");
        host.push_key(egui::Key::Space);
        let _ = frame(&mut host);
        assert!(
            crate::net_shell::with(|page| page.is_favourite(&second)),
            "Space on the star stars the second"
        );
        host.push_key(egui::Key::Enter);
        let _ = frame(&mut host);
        assert!(
            !crate::net_shell::with(|page| page.is_favourite(&second)),
            "Enter on it unstars it"
        );
        crate::net_shell::with(|page| {
            page.recent.clear();
            page.scroll_to_list = false;
        });
    }

    // ------------------------------------------------ the troubleshooter

    use crate::net_diagnosis::{Phase, Reason, Recheck};
    use crate::net_shell::Target;
    use crate::ui::touch::kit;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    /// What one pass of the page drew and offered.
    struct Seen {
        /// Every text drawn, and where.
        texts: Vec<(String, egui::Rect)>,
        /// Every pressable of the pass before (the same layout).
        pressables: Vec<egui::Rect>,
        screen: egui::Rect,
        focus: Option<egui::Rect>,
    }

    impl Seen {
        fn says(&self, text: &str) -> bool {
            self.texts.iter().any(|(said, _)| said == text)
        }

        fn at(&self, text: &str) -> Option<egui::Rect> {
            self.texts
                .iter()
                .find(|(said, _)| said == text)
                .map(|(_, rect)| *rect)
        }

        /// The button that carries `label`.
        fn button(&self, label: &str) -> egui::Rect {
            let words = self
                .at(label)
                .unwrap_or_else(|| panic!("no {label} drawn among {:?}", self.words()));
            *self
                .pressables
                .iter()
                .filter(|rect| rect.contains(words.center()))
                .min_by(|a, b| a.area().total_cmp(&b.area()))
                .unwrap_or_else(|| panic!("{label} at {words:?} is on nothing pressable"))
        }

        fn words(&self) -> Vec<&str> {
            self.texts.iter().map(|(said, _)| said.as_str()).collect()
        }
    }

    /// Every text the pass has drawn so far.
    fn drawn(context: &egui::Context) -> Vec<(String, egui::Rect)> {
        fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Text(text) => out.push((
                    text.galley.job.text.clone(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        walk(shape, out);
                    }
                }
                _ => {}
            }
        }
        let mut layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
        layers.push(egui::LayerId::background());
        layers.sort_by_key(|layer| (layer.order as u8, layer.id.value()));
        layers.dedup();
        let mut out = Vec::new();
        context.graphics(|graphics| {
            for layer in layers {
                if let Some(list) = graphics.get(layer) {
                    for clipped in list.all_entries() {
                        walk(&clipped.shape, &mut out);
                    }
                }
            }
        });
        out
    }

    /// One pass of the page's body in its scroll area, with these events.
    fn look(host: &mut crate::ui::UiHost, size: (u32, u32), events: Vec<egui::Event>) -> Seen {
        host.push_events(events);
        let mut seen = Seen {
            texts: Vec::new(),
            pressables: Vec::new(),
            screen: egui::Rect::NOTHING,
            focus: None,
        };
        let _ = host.run(size, |context| {
            seen.pressables = kit::pressables(context)
                .into_iter()
                .map(|(_, rect)| rect)
                .collect();
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(context, |ui| {
                    let _ = multiplayer(ui, None);
                });
            seen.texts = drawn(context);
            seen.screen = context.screen_rect();
            seen.focus = context
                .memory(egui::Memory::focused)
                .and_then(|id| context.read_response(id))
                .map(|r| r.rect);
        });
        seen
    }

    /// The page settled: two passes, the second's sight.
    fn settled(host: &mut crate::ui::UiHost, size: (u32, u32)) -> Seen {
        let _ = look(host, size, Vec::new());
        look(host, size, Vec::new())
    }

    /// A press and its release at `at`, and the page after it.
    fn press(host: &mut crate::ui::UiHost, size: (u32, u32), at: egui::Pos2) -> Seen {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        for events in [
            vec![egui::Event::PointerMoved(at)],
            vec![button(true)],
            vec![button(false)],
            vec![egui::Event::PointerGone],
        ] {
            let _ = look(host, size, events);
        }
        settled(host, size)
    }

    fn answers(_target: &Target, _cancel: &AtomicBool) -> Recheck {
        Recheck::Answered(Duration::from_millis(42))
    }

    /// The page with a join to the address typed just failed for want of
    /// any reply, a password and a callsign on it, and a test's probe.
    fn failed_page() {
        crate::net_shell::with(|page| {
            *page = Page::default();
            page.open = true;
            page.probe = Some(answers);
            page.default_name = "Pilot 1A2B".to_owned();
            page.name = "Natasha".to_owned();
            page.address = "192.168.7.32:47100".to_owned();
            page.password = "hunter2".to_owned();
            page.refusal = Some(
                crate::net_notice::Notice::new(
                    "Could not reach the server",
                    ["Connecting to 192.168.7.32:47100: timed out.".to_owned()],
                )
                .because(Phase::Connecting, Reason::NoReply)
                .timed(Phase::Seat, Duration::from_millis(10_200)),
            );
        });
    }

    /// The page's own looks until the check's answer is in.
    fn await_check() {
        let started = Instant::now();
        while crate::net_shell::with(|page| {
            let _ = page.tick_at(Instant::now());
            page.troubleshoot.result.is_none()
        }) {
            assert!(started.elapsed() < Duration::from_secs(5), "no answer");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// **The troubleshooter worked from the page with the pointer**: the
    /// notice says its step; TROUBLESHOOT opens the step, what is known and
    /// what to try; CHECK AGAIN shows what it found; COPY SUMMARY copies the
    /// redacted summary; RETRY starts the same join; BACK TO THE GAMES puts
    /// the notice away with the address still typed.
    #[test]
    fn the_troubleshooter_is_worked_from_the_page() {
        let size = (1728, 1080);
        failed_page();
        let mut host = crate::ui::UiHost::new();
        let seen = settled(&mut host, size);
        assert!(
            seen.says("COULD NOT REACH THE SERVER"),
            "{:?}",
            seen.words()
        );
        assert!(seen.says("Failed while: reaching the server [connecting/no-reply]"));
        assert!(!seen.says("WHAT IS KNOWN"), "the panel waits to be asked");
        let (retry, back) = (seen.button("RETRY"), seen.button("BACK TO THE GAMES"));
        assert!(!retry.intersects(back));

        let seen = press(&mut host, size, seen.button("TROUBLESHOOT").center());
        for said in [
            "STEP THAT FAILED",
            "Reaching the server",
            "WHAT IS KNOWN",
            "WHAT TO TRY",
            "1. Check with the host that the server is running.",
            "2. Confirm the address and the game's port with the host.",
            "HIDE TROUBLESHOOTING",
        ] {
            assert!(seen.says(said), "{said} among {:?}", seen.words());
        }
        assert!(
            seen.texts
                .iter()
                .any(|(said, _)| said.contains("The attempt cannot tell why")),
            "no cause is asserted"
        );
        assert!(
            !seen.says("Retrying without changing that will get the same answer."),
            "a retry may help here"
        );

        let seen = press(&mut host, size, seen.button("CHECK AGAIN").center());
        assert!(
            crate::net_shell::with(
                |page| page.rechecking().is_some() || page.troubleshoot.result.is_some()
            ),
            "the check asked for: {:?}",
            seen.words()
        );
        await_check();
        let seen = settled(&mut host, size);
        assert!(
            seen.says("The server answers now (in 42 ms). Retry the join."),
            "{:?}",
            seen.words()
        );

        crate::net_shell::COPIED.with(|copied| *copied.borrow_mut() = None);
        let seen = press(&mut host, size, seen.button("COPY SUMMARY").center());
        let copied = crate::net_shell::COPIED
            .with(|copied| copied.borrow().clone())
            .expect("copied on the press");
        assert!(seen.says("SUMMARY COPIED"));
        assert!(copied.contains("Reason: connecting/no-reply\n"));
        assert!(copied.contains("Checked again: answered\n"));
        for held in ["hunter2", "Natasha", "192.168", "47100"] {
            assert!(!copied.contains(held), "{held} in {copied}");
        }

        let _ = press(&mut host, size, seen.button("RETRY").center());
        crate::net_shell::with(|page| {
            assert!(page.refusal.is_none() && !page.troubleshoot.open);
            assert!(page.review_seat, "the seat is reviewed afresh");
            assert_eq!(page.joining().as_deref(), Some("192.168.7.32:47100"));
            assert_eq!(page.password, "hunter2");
        });

        // BACK: the notice put away, what was typed kept.
        failed_page();
        let seen = settled(&mut host, size);
        let seen = press(&mut host, size, seen.button("BACK TO THE GAMES").center());
        assert!(!seen.says("COULD NOT REACH THE SERVER"));
        assert!(!seen.says("TROUBLESHOOT"));
        crate::net_shell::with(|page| {
            assert!(page.refusal.is_none());
            assert_eq!(page.address, "192.168.7.32:47100");
            assert_eq!(page.password, "hunter2");
            assert!(page.joining().is_none(), "BACK joins nothing");
        });
    }

    /// **A failure a retry cannot change says so**, offers no check of the
    /// address, and a notice with no diagnosis offers BACK alone.
    #[test]
    fn a_refusal_needing_a_change_says_so_and_offers_no_check() {
        let size = (1728, 1080);
        failed_page();
        crate::net_shell::with(|page| {
            page.refusal = Some(
                crate::net_notice::Notice::new(
                    "The server refused to seat you",
                    ["The password is missing or wrong.".to_owned()],
                )
                .because(
                    Phase::Handshake,
                    Reason::Refused(mercs_net::msg::RefuseReason::Password),
                ),
            );
            page.troubleshoot(true);
        });
        let mut host = crate::ui::UiHost::new();
        let seen = settled(&mut host, size);
        assert!(
            seen.says("Asking the server for a seat"),
            "{:?}",
            seen.words()
        );
        assert!(seen.says("1. Type the host's password in the Password field, then retry."));
        assert!(seen.says("Retrying without changing that will get the same answer."));
        assert!(!seen.says("CHECK AGAIN"), "the server answered");
        assert!(seen.says("COPY SUMMARY") && seen.says("RETRY"));
        crate::net_shell::with(|page| {
            page.refusal = Some(crate::net_notice::Notice::from("The match ended."));
        });
        let seen = settled(&mut host, size);
        assert!(seen.says("BACK TO THE GAMES") && seen.says("RETRY"));
        assert!(!seen.says("TROUBLESHOOT") && !seen.says("WHAT IS KNOWN"));
    }

    /// **The page with the panel open, on the touch frame**: on each of the
    /// kit's displays every control of the troubleshooter is at least the
    /// kit's smallest target, none lies over another, and no text or
    /// control runs off the side; on the display itself the pad walks down
    /// to the panel's last control, which scrolls into view and is
    /// pressed; and a tap on BACK puts the notice away.
    #[test]
    fn the_open_troubleshooter_fits_the_touch_frame() {
        use crate::pad_bindings::MenuNav;
        let controls = [
            "HIDE TROUBLESHOOTING",
            "RETRY",
            "BACK TO THE GAMES",
            "CHECK AGAIN",
            "COPY SUMMARY",
        ];
        for (size, density) in kit::DISPLAYS {
            // The display's width with height enough for the whole page:
            // the layout as it is, none of it scrolled away.
            let tall = (size.0, size.0 * 2);
            failed_page();
            crate::net_shell::with(|page| {
                page.troubleshoot(true);
                page.troubleshoot.result = Some(Recheck::NoReply);
            });
            let mut host = kit::test_host(720.0, density);
            let seen = settled(&mut host, tall);
            assert!(
                (seen.screen.width() - 960.0).abs() < 24.0,
                "the kit's width: {:?}",
                seen.screen
            );
            let side = seen.screen.x_range();
            let rects: Vec<egui::Rect> = controls.iter().map(|label| seen.button(label)).collect();
            for (label, rect) in controls.iter().zip(&rects) {
                assert!(
                    rect.width().min(rect.height()) >= 47.9,
                    "{size:?}: {label} at {rect:?} is under the smallest target"
                );
                assert!(
                    side.contains(rect.left()) && side.contains(rect.right()),
                    "{size:?}: {label} at {rect:?} runs off {side:?}"
                );
            }
            for (i, a) in rects.iter().enumerate() {
                for (j, b) in rects.iter().enumerate().skip(i + 1) {
                    assert!(
                        !a.intersects(*b),
                        "{size:?}: {} over {}",
                        controls[i],
                        controls[j]
                    );
                }
            }
            for (said, rect) in &seen.texts {
                assert!(
                    rect.left() >= side.min - 0.5 && rect.right() <= side.max + 0.5,
                    "{size:?}: {said:?} at {rect:?} runs off {side:?}"
                );
            }
            assert!(
                seen.says("Still no answer at that address. The check cannot tell why."),
                "{:?}",
                seen.words()
            );

            // The display itself: the pad's walk from its first step (Up,
            // Down, Left, Right, again from each stop reached) comes to
            // every control of the troubleshooter, and A presses the one
            // it stands on.
            failed_page();
            crate::net_shell::with(|page| page.troubleshoot(true));
            crate::net_shell::COPIED.with(|copied| *copied.borrow_mut() = None);
            let mut host = kit::test_host(720.0, density);
            let _ = settled(&mut host, size);
            host.push_pad_step(MenuNav::Down);
            let _ = settled(&mut host, size);
            let focused = |host: &crate::ui::UiHost| host.context().memory(egui::Memory::focused);
            let start = focused(&host).expect("the pad's first step focuses a control");
            let mut stops = std::collections::HashSet::from([start]);
            let mut reached = std::collections::HashMap::new();
            let mut queue = vec![start];
            while let Some(from) = queue.pop() {
                for step in [MenuNav::Up, MenuNav::Down, MenuNav::Left, MenuNav::Right] {
                    host.context().memory_mut(|m| m.request_focus(from));
                    let _ = settled(&mut host, size);
                    host.push_pad_step(step);
                    let seen = settled(&mut host, size);
                    let Some(to) = focused(&host) else { continue };
                    if stops.insert(to) {
                        queue.push(to);
                    }
                    for label in controls {
                        let on = seen.at(label).is_some_and(|words| {
                            seen.focus.is_some_and(|focus| {
                                focus.contains(words.center()) && seen.screen.contains_rect(focus)
                            })
                        });
                        if on {
                            reached.insert(label, to);
                        }
                    }
                }
            }
            for label in controls {
                assert!(
                    reached.contains_key(label),
                    "{size:?}: the pad never comes to {label} in view; it reaches {:?}",
                    reached.keys().collect::<Vec<_>>()
                );
            }
            host.context()
                .memory_mut(|m| m.request_focus(reached["COPY SUMMARY"]));
            let _ = settled(&mut host, size);
            host.push_pad_step(MenuNav::Accept);
            let _ = settled(&mut host, size);
            assert!(
                crate::net_shell::COPIED.with(|copied| copied.borrow().is_some()),
                "{size:?}: A on COPY SUMMARY copies"
            );

            // A finger on BACK.
            failed_page();
            let mut host = kit::test_host(720.0, density);
            let seen = settled(&mut host, size);
            let back = seen.button("BACK TO THE GAMES");
            assert!(seen.screen.contains_rect(back), "{size:?}: BACK in view");
            let _ = press(&mut host, size, back.center());
            assert!(
                crate::net_shell::with(
                    |page| page.refusal.is_none() && page.address == "192.168.7.32:47100"
                ),
                "{size:?}: BACK by touch"
            );
        }
    }

    // -------------------------------------------- the design the join carried

    /// The page with a design the join carried just refused (protocol 30):
    /// `why`, the server's words.
    fn design_refused_page(why: &str) {
        crate::net_shell::with(|page| {
            *page = Page::default();
            page.open = true;
            page.default_name = "Pilot 1A2B".to_owned();
            page.name = "Kell".to_owned();
            page.address = "192.168.7.32:47100".to_owned();
            page.typed_address();
            page.refusal = Some(crate::net_play::refusal_notice(
                &mercs_net::msg::Refusal {
                    reason: mercs_net::msg::RefuseReason::Design,
                    detail: why.to_owned(),
                },
                true,
            ));
        });
    }

    /// **A design the server refused is answered in the seat panel**
    /// (protocol 30; the Net board's state 2): JOIN carried the design and
    /// the server said no, stock only or against the Mechlab's rules. The
    /// panel says which, in the server's words, beside NOT ACCEPTED, and
    /// offers FLY ITS BASE, CHOOSE ANOTHER MECH and BACK TO THE GAMES, each
    /// reached by the pad in view on the desktop and on each touch display.
    /// FLY ITS BASE joins again with no design; BACK puts the answer away.
    #[test]
    fn a_refused_design_is_answered_in_the_seat_panel() {
        use crate::pad_bindings::MenuNav;
        let mentions =
            |seen: &Seen, text: &str| seen.texts.iter().any(|(said, _)| said.contains(text));
        let controls = ["FLY ITS BASE", "CHOOSE ANOTHER MECH", "BACK TO THE GAMES"];
        let size = (1728, 1080);
        // Against the lab's rules: the lab's own words.
        design_refused_page("Design exceeds the chassis tonnage.");
        let mut host = crate::ui::UiHost::new();
        let seen = settled(&mut host, size);
        assert!(seen.says("NOT ACCEPTED"), "{:?}", seen.words());
        assert!(mentions(&seen, "DESIGN REFUSED"), "{:?}", seen.words());
        assert!(mentions(&seen, "Design exceeds the chassis tonnage."));
        assert!(!seen.says("TROUBLESHOOT"), "an answer, not a failure");
        for label in controls {
            assert!(
                seen.texts.iter().any(|(said, _)| said.starts_with(label)),
                "{label} offered: {:?}",
                seen.words()
            );
        }
        let seen = press(&mut host, size, seen.button("BACK TO THE GAMES").center());
        assert!(!seen.says("NOT ACCEPTED"));
        crate::net_shell::with(|page| {
            assert!(page.refusal.is_none() && page.joining().is_none());
        });
        // Stock only: FLY ITS BASE joins again, with no design.
        design_refused_page(STOCK_ONLY);
        crate::net_play::set_join_design(Some(vec![1, 2, 3]));
        let seen = settled(&mut host, size);
        assert!(mentions(&seen, "STOCK DESIGNS ONLY"), "{:?}", seen.words());
        assert!(mentions(&seen, "seats only stock configurations"));
        let base = seen
            .texts
            .iter()
            .find(|(said, _)| said.starts_with("FLY ITS BASE"))
            .map(|(said, _)| said.clone())
            .expect("FLY ITS BASE drawn");
        let _ = press(&mut host, size, seen.button(&base).center());
        crate::net_shell::with(|page| {
            assert!(page.refusal.is_none());
            assert!(page.joining().is_some(), "FLY ITS BASE joins");
        });
        assert_eq!(
            crate::net_play::join_design_for_test(),
            None,
            "with no design"
        );

        // Each touch display: every choice reached by the pad in view (the
        // touch frame's buttons carry their short words).
        let controls = ["FLY ITS BASE", "ANOTHER MECH", "BACK"];
        for (size, density) in kit::DISPLAYS {
            design_refused_page(STOCK_ONLY);
            let mut host = kit::test_host(720.0, density);
            let _ = settled(&mut host, size);
            host.push_pad_step(MenuNav::Down);
            let _ = settled(&mut host, size);
            let focused = |host: &crate::ui::UiHost| host.context().memory(egui::Memory::focused);
            let start = focused(&host).expect("the pad's first step focuses a control");
            let mut stops = std::collections::HashSet::from([start]);
            let mut reached = std::collections::HashSet::new();
            let mut queue = vec![start];
            while let Some(from) = queue.pop() {
                for step in [MenuNav::Up, MenuNav::Down, MenuNav::Left, MenuNav::Right] {
                    host.context().memory_mut(|m| m.request_focus(from));
                    let _ = settled(&mut host, size);
                    host.push_pad_step(step);
                    let seen = settled(&mut host, size);
                    let Some(to) = focused(&host) else { continue };
                    if stops.insert(to) {
                        queue.push(to);
                    }
                    for label in controls {
                        let on = seen.texts.iter().any(|(said, words)| {
                            said.starts_with(label)
                                && seen.focus.is_some_and(|focus| {
                                    focus.contains(words.center())
                                        && seen.screen.contains_rect(focus)
                                })
                        });
                        if on {
                            reached.insert(label);
                        }
                    }
                }
            }
            for label in controls {
                assert!(
                    reached.contains(label),
                    "{size:?}: the pad never comes to {label} in view; it reaches {reached:?}"
                );
            }
        }
        crate::net_shell::with(|page| *page = Page::default());
    }

    // ------------------------------------------------ the preview's weapons

    /// Every text the pass drew, where, and whether it was cut short.
    fn drawn_cut(context: &egui::Context) -> Vec<(String, egui::Rect, bool)> {
        fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect, bool)>) {
            match shape {
                egui::Shape::Text(text) => out.push((
                    text.galley.job.text.clone(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                    text.galley.elided,
                )),
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        walk(shape, out);
                    }
                }
                _ => {}
            }
        }
        // The layers first: the context is not to be read inside its own
        // graphics.
        let mut layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
        layers.push(egui::LayerId::background());
        layers.sort_by_key(|layer| (layer.order as u8, layer.id.value()));
        layers.dedup();
        let mut out = Vec::new();
        context.graphics(|graphics| {
            for layer in layers {
                if let Some(list) = graphics.get(layer) {
                    for clipped in list.all_entries() {
                        walk(&clipped.shape, &mut out);
                    }
                }
            }
        });
        out
    }

    /// **The preview lists the Mech's weapons as Instant Action's does**
    /// (the owner, 19 December: "Instant action correctly lists the
    /// selected mechs weapons along the left side of the preview frame.
    /// Lets have the multiplayer mech preview frame do this as well"). The
    /// page over the Titanium archive with the Timber Wolf preferred, stock
    /// and as a working copy applied: on the desktop the list over the
    /// preview's left edge (`design_bay::mech_block`, Instant Action's own)
    /// draws WEAPONS, the count fitted, every line of the design's weapons
    /// uncut and the groups' sentence, and none of it lies on a control; on
    /// the touch frame the one summary line Instant Action's touch page
    /// draws. Then every Mech the page offers, on the desktop: no weapon's
    /// name cut short and none on a control.
    ///
    /// ```text
    /// MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-client --bin mercs-client --release the_preview_lists_the_weapons -- --ignored
    /// ```
    #[test]
    #[ignore = "needs the Titanium archive (MERCS_PRJ)"]
    fn the_preview_lists_the_weapons_as_instant_action_does() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).expect("MW2.PRJ");
        let archive = Archive::open(bytes.clone()).expect("the archive");
        crate::net_shell::NO_FILE.store(true, std::sync::atomic::Ordering::Relaxed);
        let nobody = std::net::UdpSocket::bind("127.0.0.1:0").expect("a loopback socket");
        let code = "tbr00std";
        let open = || {
            crate::net_shell::with(|page| {
                *page = Page::default();
                page.open_at(
                    &bytes,
                    mercs_net::discovery::BrowserOptions {
                        targets: vec![nobody.local_addr().expect("its address")],
                        ..mercs_net::discovery::BrowserOptions::default()
                    },
                );
                page.mech = page
                    .mechs
                    .iter()
                    .position(|m| m.configuration == code)
                    .expect("the Timber Wolf offered");
            });
        };
        let desktop = || {
            let mut host = crate::ui::UiHost::new();
            host.set_reference_height(1080.0);
            (host, (1920, 1080))
        };
        let (touch_size, density) = kit::DISPLAYS[0];
        let touch = || (kit::test_host(720.0, density), touch_size);
        for custom in [false, true] {
            design_bay::review_network(&archive, custom.then_some(code));
            let shown = design_bay::shown(design_bay::NETWORK, code, &archive);
            assert_eq!(
                shown.design.origin() == design_bay::Origin::Stock,
                !custom,
                "the slot holds the {} design",
                if custom { "custom" } else { "stock" }
            );
            let fitted = shown.design.loadout(&archive).expect("the weapons fitted");
            assert!(fitted.rows.len() > 3, "{fitted:?}");
            for on_touch in [false, true] {
                open();
                let (mut host, size) = if on_touch { touch() } else { desktop() };
                let mut texts = Vec::new();
                let mut pressables = Vec::new();
                for _ in 0..3 {
                    let _ = host.run(size, |context| {
                        pressables = kit::pressables(context)
                            .into_iter()
                            .map(|(_, rect)| rect)
                            .collect::<Vec<_>>();
                        egui::CentralPanel::default().frame(egui::Frame::NONE).show(
                            context,
                            |ui| {
                                let _ = multiplayer(ui, Some(&archive));
                            },
                        );
                        texts = drawn_cut(context);
                    });
                }
                let case = format!(
                    "{} {}",
                    if custom { "custom" } else { "stock" },
                    if on_touch { "touch" } else { "desktop" }
                );
                let words: Vec<&str> = texts.iter().map(|(said, ..)| said.as_str()).collect();
                let at = |text: &str| texts.iter().find(|(said, ..)| said == text);
                if on_touch {
                    assert!(
                        at(&fitted.summary()).is_some(),
                        "{case}: the summary line {:?} among {words:?}",
                        fitted.summary()
                    );
                    continue;
                }
                assert!(
                    at("WEAPONS").is_some(),
                    "{case}: the preview lists no weapons: {words:?}"
                );
                let count = format!("\u{00b7} {} fitted", fitted.fitted);
                assert!(at(&count).is_some(), "{case}: {count:?} among {words:?}");
                assert!(
                    at(&fitted.groups_line()).is_some(),
                    "{case}: the groups' sentence among {words:?}"
                );
                let mut listed = vec![at("WEAPONS").expect("WEAPONS").1];
                for row in &fitted.rows {
                    let (_, rect, cut) = at(&row.name)
                        .unwrap_or_else(|| panic!("{case}: {} not listed: {words:?}", row.name));
                    assert!(!cut, "{case}: {} is cut short at {rect:?}", row.name);
                    listed.push(*rect);
                }
                for rect in listed {
                    assert!(
                        rect.left() < size.0 as f32 / 2.0,
                        "{case}: the list at {rect:?} is not at the preview's left"
                    );
                    if let Some(under) = pressables.iter().find(|p| p.intersects(rect)) {
                        panic!("{case}: the list at {rect:?} lies on a control at {under:?}");
                    }
                }
            }
        }
        // Every Mech the page offers, on the desktop: each name in the list
        // whole, and none of the list on a control.
        design_bay::review_network(&archive, None);
        open();
        let offered: Vec<String> = crate::net_shell::with(|page| {
            page.mechs.iter().map(|m| m.configuration.clone()).collect()
        });
        assert!(offered.len() > 40, "{offered:?}");
        let (mut host, size) = desktop();
        let mut cut = Vec::new();
        for (index, code) in offered.iter().enumerate() {
            crate::net_shell::with(|page| page.mech = index);
            let mut texts = Vec::new();
            let mut pressables = Vec::new();
            for _ in 0..2 {
                let _ = host.run(size, |context| {
                    pressables = kit::pressables(context)
                        .into_iter()
                        .map(|(_, rect)| rect)
                        .collect::<Vec<_>>();
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(context, |ui| {
                            let _ = multiplayer(ui, Some(&archive));
                        });
                    texts = drawn_cut(context);
                });
            }
            let shown = design_bay::shown(design_bay::NETWORK, code, &archive);
            let Some(fitted) = shown.design.loadout(&archive) else {
                continue;
            };
            for row in &fitted.rows {
                let (_, rect, elided) = texts
                    .iter()
                    .find(|(said, ..)| *said == row.name)
                    .unwrap_or_else(|| panic!("{code}: {} not listed", row.name));
                if *elided {
                    cut.push(format!("{code}: {}", row.name));
                }
                if let Some(under) = pressables.iter().find(|p| p.intersects(*rect)) {
                    panic!(
                        "{code}: {} at {rect:?} lies on a control at {under:?}",
                        row.name
                    );
                }
            }
        }
        assert!(cut.is_empty(), "weapon names cut short: {cut:?}");
        crate::net_shell::with(|page| {
            page.close();
            *page = Page::default();
        });
    }
}
