// **The dedicated server's window, drawn** (ADR 0159): the menu pages'
// look (`menu_pages`) over the window's state (`crate::server_window`).
//
// Three pages: the settings (the options a host sets, the config file,
// START), the running server (what the full-screen console shows, ADR
// 0154, laid out for a window) and the end report. Every button that acts
// on the match is a console line (`ServerWindow::submit`), so it means what
// the typed command means.

use super::menu_pages::{
    Kind, action, choice_row, field, lit, note, paint_glass, secret_field, section, toggle,
};
use super::title_screen::{gradient, ink, mix, tracked};
use super::*;

use crate::server_window::{Confirm, Page, Place, RULES, ServerWindow, default_words};
use mercs_server::status::{self, Person, ServerStatus, State, Tone};

/// The page's outer margin and the footer's height.
const MARGIN: f32 = 28.0;
const FOOTER: f32 = 50.0 + 26.0;
/// A row's small button (Kick, Ban, Unban).
const SMALL_BUTTON: f32 = 28.0;
/// The settings' map list's height: about five rows (a row 62 tall, the 4
/// added under it and the layout's 6 between items).
const MAP_LIST: f32 = 5.0 * (62.0 + 4.0 + 6.0) - 10.0;

/// **The window, one frame.**
pub(super) fn draw(context: &egui::Context, w: &mut ServerWindow) {
    let frame = egui::Frame::new()
        .fill(colour(palette::FIELD_BLACK))
        .inner_margin(egui::Margin::same(MARGIN as i8));
    egui::CentralPanel::default()
        .frame(frame)
        .show(context, |ui| {
            backdrop(ui);
            match w.page() {
                Page::Settings => settings(ui, w),
                Page::Starting => starting(ui, w),
                Page::Running => running(ui, w),
                Page::Ended => ended(ui, w),
            }
        });
    if w.confirm.is_some() {
        confirm(context, w);
    }
}

/// A faint amber light across the window's top, the title's warmth.
fn backdrop(ui: &Ui) {
    let screen = ui.ctx().screen_rect();
    let band = egui::Rect::from_min_size(screen.min, egui::vec2(screen.width(), 220.0));
    gradient(
        ui.painter(),
        band,
        ink(palette::AMBER, 0.07),
        egui::Color32::TRANSPARENT,
    );
}

/// The page's heading and its strap, over a rule.
fn header(ui: &mut Ui, title: &str, strap: &str) {
    let width = ui.available_width();
    let heading = tracked(ui.painter(), title, 30.0, 0.08, true);
    let (at, _) = ui.allocate_exact_size(egui::vec2(width, heading.size().y), egui::Sense::hover());
    ui.painter()
        .galley(at.min, heading, colour(palette::TEXT_TITLE));
    ui.add_space(4.0);
    let strap = tracked(ui.painter(), strap, 13.0, 0.16, false);
    let (at, _) = ui.allocate_exact_size(egui::vec2(width, strap.size().y), egui::Sense::hover());
    ui.painter()
        .galley(at.min, strap, colour(palette::TEXT_MUTED));
    ui.add_space(10.0);
    rule(ui);
    ui.add_space(12.0);
}

fn rule(ui: &mut Ui) {
    let (r, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 0.0, colour(palette::DIVIDER));
}

/// A group's name, in the section label's amber.
fn group(ui: &mut Ui, text: &str) {
    ui.add_space(10.0);
    label(
        ui,
        &type_ramp::SECTION_LABEL,
        palette::AMBER,
        &text.to_uppercase(),
    );
    ui.add_space(6.0);
}

/// The footer: a rule, the notice on the left and the page's buttons on
/// the right, laid right to left by `buttons`.
fn footer(ui: &mut Ui, notice: Option<&str>, buttons: impl FnOnce(&mut Ui)) {
    ui.add_space(10.0);
    rule(ui);
    ui.add_space(12.0);
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 50.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            if let Some(text) = notice {
                ui.label(
                    RichText::new(text)
                        .font(ui::font_id(&type_ramp::BODY))
                        .color(colour(palette::AMBER_BRIGHT)),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), buttons);
        },
    );
}

/// A small page button on a row: answers whether it was pressed.
fn small_action(ui: &mut Ui, text: &str, kind: Kind) -> bool {
    let galley = tracked(ui.painter(), text, 13.0, 0.12, true);
    let size = egui::vec2(galley.size().x + 28.0, SMALL_BUTTON);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    let lit = lit(ui, &response);
    let (accent, rest) = match kind {
        Kind::Danger => (palette::DANGER, palette::MONEY_NEG),
        Kind::Primary => (palette::AMBER, palette::AMBER),
        Kind::Secondary => (palette::AMBER_DIM, palette::TEXT),
    };
    paint_glass(ui.painter(), rect, lit, accent);
    ui.painter().galley(
        rect.center() - galley.size() * 0.5,
        galley,
        mix(rest, palette::TEXT_TITLE, lit, 1.0),
    );
    response.clicked()
}

/// A chip among many (a Mech offered, a scene): lit amber when chosen.
fn chip(ui: &mut Ui, text: &str, chosen: bool) -> bool {
    let galley = tracked(ui.painter(), text, 13.0, 0.06, true);
    let size = egui::vec2(galley.size().x + 24.0, 30.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, chosen, text));
    let lit = lit(ui, &response);
    if chosen {
        ui.painter()
            .rect_filled(rect, 0.0, ink(palette::AMBER, 0.82 + 0.18 * lit));
    } else {
        paint_glass(ui.painter(), rect, lit, palette::AMBER_DIM);
    }
    ui.painter().galley(
        rect.center() - galley.size() * 0.5,
        galley,
        if chosen {
            colour(palette::ON_AMBER)
        } else {
            mix(palette::TEXT, palette::TEXT_TITLE, lit, 1.0)
        },
    );
    response.clicked()
}

/// A text field over one option, its hint the server's default.
fn option_field(ui: &mut Ui, w: &mut ServerWindow, title: &str, option: &'static str) {
    let hint = default_words(option, &w.form.place());
    if option == "password" {
        secret_field(ui, title, w.form.text(option), &hint);
    } else {
        field(ui, title, w.form.text(option), &hint);
    }
    ui.add_space(8.0);
}

// ------------------------------------------------------------ the settings

fn settings(ui: &mut Ui, w: &mut ServerWindow) {
    header(
        ui,
        "DEDICATED SERVER",
        &format!(
            "OPENMERCS \u{00b7} THE SERVER'S SETTINGS \u{00b7} PROTOCOL {} \u{00b7} BUILD {}",
            mercs_net::msg::PROTOCOL_VERSION,
            mercs_server::host::BUILD
        ),
    );
    let body = (ui.available_height() - FOOTER - 24.0).max(120.0);
    egui::ScrollArea::vertical()
        .id_salt("server-settings")
        .max_height(body)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.columns(2, |columns| {
                let [left, right] = columns else { return };
                left.set_max_width(left.available_width() - 16.0);
                settings_left(left, w);
                settings_right(right, w);
            });
        });
    let notice = w.notice.clone();
    footer(ui, notice.as_deref(), |ui| {
        if action(ui, "START", Kind::Primary) {
            w.start();
        }
    });
}

fn settings_left(ui: &mut Ui, w: &mut ServerWindow) {
    group(ui, "The server");
    option_field(ui, w, "Name", "name");
    option_field(ui, w, "Password", "password");
    option_field(ui, w, "Bind address", "bind");
    note(
        ui,
        "Empty: every network, so friends can join (the firewall asks once). 127.0.0.1: this machine alone.",
    );
    ui.add_space(8.0);
    option_field(ui, w, "Port", "port");
    option_field(ui, w, "LAN discovery port", "discovery-port");
    if toggle(
        ui,
        "List on the internet: the master's list, where the game's MULTIPLAYER page finds servers",
        w.form.listed(),
    ) {
        let on = w.form.listed();
        w.form.set_listed(!on);
    }
    if w.form.listed() {
        ui.add_space(6.0);
        field(
            ui,
            "Master server",
            &mut w.form.master_url,
            "the default master (MERCS_MASTER_URL, else https://master.openmercs.com)",
        );
        ui.add_space(4.0);
        if toggle(
            ui,
            "Ask the router to open the port (PCP, NAT-PMP, UPnP-IGD)",
            w.form.mapping(),
        ) {
            let on = w.form.mapping();
            w.form.set_mapping(!on);
        }
        ui.add_space(4.0);
        note(
            ui,
            "Bind 0.0.0.0 for strangers to join. Players behind most home routers get in by hole punching; a router that opens the port lets them straight in, and the mapping is removed when the server stops.",
        );
    }
    ui.add_space(8.0);

    group(ui, "The map");
    let place = w.form.place();
    if w.reading_archive() {
        note(ui, "Reading the archive's maps, scenes and Mechs\u{2026}");
    } else if let Some(error) = &w.catalogue.error {
        note(ui, error);
    } else if w.catalogue.archive.is_empty() {
        note(ui, "Name the archive under Files to list its maps.");
    }
    map_list(ui, w, &place);
    ui.add_space(8.0);
    section(ui, "Or a scene of the campaign");
    if let Place::Scene(scene) = &place {
        note(ui, &format!("Chosen: {scene}"));
    }
    ui.add_space(4.0);
    let scenes = w.catalogue.scenes.clone();
    ui.horizontal_wrapped(|ui| {
        for scene in &scenes {
            let chosen = matches!(&place, Place::Scene(s) if s.eq_ignore_ascii_case(scene));
            if chip(ui, scene, chosen) {
                w.form.set_place(Place::Scene(scene.clone()));
            }
        }
    });
}

/// **The MercNet maps**, a list of their own about five rows tall that
/// opens on the chosen map: at the page's opening (the owner's round-seven
/// flight: FRE2 chosen, the list showing BAS1), after LOAD and back from a
/// match (`ServerWindow::show_place`), once the archive's maps are read.
fn map_list(ui: &mut Ui, w: &mut ServerWindow, place: &Place) {
    let maps = w.catalogue.maps.clone();
    if maps.is_empty() {
        return;
    }
    let chosen_index = maps
        .iter()
        .position(|m| matches!(place, Place::Map(id) if id.eq_ignore_ascii_case(&m.id)));
    let output = egui::ScrollArea::vertical()
        .id_salt("server-maps")
        .max_height(MAP_LIST)
        // Inside the page's own scroll, the room left below the list's
        // top is the page's view less how far down the page it sits, so
        // egui's default floor (64 points) set the list's height: one row
        // at 1280 by 800 (the round-eight capture). Its height is its own.
        .min_scrolled_height(MAP_LIST)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 12.0);
            let content_top = ui.min_rect().top();
            let mut chosen_at = None;
            for (i, map) in maps.iter().enumerate() {
                let title = format!("{} \u{00b7} {}", map.id, map.title);
                let detail = format!(
                    "MercNet map \u{00b7} {} \u{00b7} {} starts",
                    if map.free_for_all {
                        "free for all"
                    } else {
                        "a team game"
                    },
                    map.starts
                );
                if chosen_index == Some(i) {
                    chosen_at = Some(ui.cursor().top() - content_top);
                }
                if super::menu_pages::slot_row(ui, chosen_index == Some(i), &title, &detail) {
                    w.form.set_place(Place::Map(map.id.clone()));
                }
                ui.add_space(4.0);
            }
            chosen_at
        });
    if w.show_place && !w.reading_archive() {
        // The chosen row at the list's top, as far as the list goes (the
        // area holds the offset inside its content next frame); a scene,
        // or a map the archive lacks, leaves the list at its head.
        let mut state = output.state;
        state.offset.y = output.inner.unwrap_or(0.0);
        state.store(ui.ctx(), output.id);
        ui.ctx().request_repaint();
        w.show_place = false;
    }
}

fn settings_right(ui: &mut Ui, w: &mut ServerWindow) {
    group(ui, "The config file");
    let hint = crate::server_window::default_config()
        .map_or_else(String::new, |p| p.display().to_string());
    field(ui, "File", &mut w.form.config_path, &hint);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if action(ui, "LOAD", Kind::Secondary) {
            w.load_config();
        }
        if action(ui, "SAVE", Kind::Secondary) {
            w.save_config();
        }
    });
    note(
        ui,
        "The headless server reads the same file: mercs-server --config <file>.",
    );

    group(ui, "The match");
    let place = w.form.place();
    match &place {
        Place::Map(id) => {
            let mode = w
                .catalogue
                .maps
                .iter()
                .find(|m| m.id.eq_ignore_ascii_case(id))
                .map(|m| {
                    if m.free_for_all {
                        "free for all"
                    } else {
                        "a team game"
                    }
                });
            note(
                ui,
                &format!(
                    "The mode is the map's: {}.",
                    mode.unwrap_or("as the map says")
                ),
            );
        }
        Place::Scene(_) => {
            let team = w.form.flag("team");
            if let Some(next) = choice_row(
                ui,
                "Mode",
                &[(false, "FREE FOR ALL"), (true, "TEAM")],
                team,
                None,
            ) {
                w.form.set_flag("team", next);
            }
        }
    }
    ui.add_space(6.0);
    let rules = w.form.rules();
    let choices: Vec<(&str, &str)> = RULES
        .iter()
        .map(|r| {
            (
                *r,
                match *r {
                    "enhanced" => "ENHANCED",
                    "classic" => "CLASSIC",
                    _ => "CUSTOM",
                },
            )
        })
        .collect();
    if let Some(next) = choice_row(ui, "Rules", &choices, rules.as_str(), None) {
        w.form.set_rules(next);
    }
    if rules == "custom" {
        ui.add_space(6.0);
        option_field(ui, w, "Custom rules from", "rules-from");
    }
    ui.add_space(6.0);
    option_field(ui, w, "Pilots", "pilots");
    if toggle(
        ui,
        "Regeneration: a destroyed pilot is seated again",
        w.form.flag("regeneration"),
    ) {
        let on = w.form.flag("regeneration");
        w.form.set_flag("regeneration", !on);
    }
    ui.add_space(6.0);
    // **Clan Mechs and technology** (ADR 0296): allowed unless the host
    // turns it off, which writes `no-clan`.
    let barred = w.form.flag("no-clan");
    if toggle(ui, "Clan Mechs and technology allowed", !barred) {
        w.form.set_flag("no-clan", !barred);
    }
    if barred {
        note(
            ui,
            "Off: a Clan Mech, or a Clan weapon or ammunition on any Mech, is refused at the join. The Mechs offered and the AI bots must be Inner Sphere.",
        );
    }
    ui.add_space(6.0);
    option_field(ui, w, "End the match after (seconds)", "end-after");

    group(ui, "The Mechs offered");
    let offered = w.form.mechs();
    note(
        ui,
        &if offered.is_empty() {
            "None chosen: every slot flies cat00std, the server's default.".to_owned()
        } else {
            format!(
                "Seat by seat in this order, round again: {}.",
                offered.join(", ")
            )
        },
    );
    ui.add_space(4.0);
    let mechs = w.catalogue.mechs.clone();
    ui.horizontal_wrapped(|ui| {
        for (configuration, label) in &mechs {
            let chosen = offered
                .iter()
                .any(|m| m.eq_ignore_ascii_case(configuration));
            // Barred, a Clan chassis says so (ADR 0296).
            let clan = barred
                && configuration
                    .get(..3)
                    .and_then(mercs_campaign::catalog::chassis_by_key)
                    .is_some_and(|c| c.technology_base == mercs_server::design::CLAN_TECHNOLOGY);
            let text = if clan {
                format!("{label} \u{00b7} {configuration} \u{00b7} CLAN")
            } else {
                format!("{label} \u{00b7} {configuration}")
            };
            if chip(ui, &text, chosen) {
                w.form.toggle_mech(configuration);
            }
        }
    });

    group(ui, "Files");
    option_field(ui, w, "The archive (MW2.PRJ)", "prj");
    option_field(ui, w, "Bans file", "bans");
    if toggle(ui, "Keep no bans", w.form.flag("no-bans")) {
        let on = w.form.flag("no-bans");
        w.form.set_flag("no-bans", !on);
    }
    ui.add_space(6.0);
    option_field(ui, w, "Log file", "log");
    option_field(ui, w, "Certificate", "cert");
    if toggle(
        ui,
        "A fresh certificate for this run (clients that pinned the kept one refuse it)",
        w.form.flag("fresh-cert"),
    ) {
        let on = w.form.flag("fresh-cert");
        w.form.set_flag("fresh-cert", !on);
    }

    group(ui, "Advanced");
    option_field(ui, w, "A leaver's slot kept (seconds)", "rejoin-grace");
    option_field(ui, w, "Lag compensation (milliseconds)", "rewind-ms");
    option_field(ui, w, "Watchers", "watchers");
    option_field(ui, w, "Snapshots a second", "snapshot-hz");
    option_field(ui, w, "Ground built ahead (metres)", "relief-warm");
    option_field(ui, w, "Threads that build it", "warm-threads");
}

// ------------------------------------------------------------- starting

fn starting(ui: &mut Ui, w: &mut ServerWindow) {
    header(
        ui,
        "STARTING",
        &format!("THE MATCH ASSEMBLES \u{00b7} {:.0} S", w.starting_seconds()),
    );
    let body = (ui.available_height() - FOOTER - 24.0).max(120.0);
    let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), body));
    ui.allocate_rect(rect, egui::Sense::hover());
    log_box(ui, w, rect, false);
    footer(ui, None, |_| {});
}

// -------------------------------------------------------------- running

fn running(ui: &mut Ui, w: &mut ServerWindow) {
    let s = w.status.clone();
    let map = if s.map_title.is_empty() {
        s.map.clone()
    } else {
        format!("{} {}", s.map, s.map_title)
    };
    header(
        ui,
        &if s.name.is_empty() {
            "THE SERVER".to_owned()
        } else {
            s.name.to_uppercase()
        },
        &format!(
            "{} \u{00b7} {} \u{00b7} {} OF {} PILOTS{}",
            map.to_uppercase(),
            status::clock(s.match_seconds),
            s.pilots(),
            s.pilot_slots,
            // Where friends join (ADR 0291): this machine's first address
            // on every interface, else the address bound.
            s.join_at
                .first()
                .filter(|_| s.address.is_some_and(|a| a.ip().is_unspecified()))
                .map(|at| format!(" \u{00b7} JOIN AT {at}"))
                .or_else(|| s.address.map(|a| format!(" \u{00b7} LISTENING ON {a}")))
                .unwrap_or_default()
        ),
    );
    let body_height = (ui.available_height() - FOOTER - 24.0).max(160.0);
    let top = ui.cursor().min;
    let width = ui.available_width();
    let left_width = (width * 0.56).max(360.0).min(width - 300.0);
    let line_height = 44.0;
    let hint_height = 36.0;
    let log_rect = egui::Rect::from_min_size(
        top,
        egui::vec2(left_width, body_height - line_height - hint_height - 8.0),
    );
    let line_rect = egui::Rect::from_min_size(
        egui::pos2(top.x, log_rect.bottom() + 6.0),
        egui::vec2(left_width, line_height),
    );
    let hint_rect = egui::Rect::from_min_size(
        egui::pos2(top.x, line_rect.bottom() + 2.0),
        egui::vec2(left_width, hint_height),
    );
    let pane_rect = egui::Rect::from_min_max(
        egui::pos2(top.x + left_width + 20.0, top.y),
        egui::pos2(top.x + width, top.y + body_height),
    );
    ui.allocate_rect(
        egui::Rect::from_min_size(top, egui::vec2(width, body_height)),
        egui::Sense::hover(),
    );
    log_box(ui, w, log_rect, true);
    command_line(ui, w, line_rect, hint_rect);
    let mut pane = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(pane_rect)
            .layout(Layout::top_down(Align::Min))
            .id_salt("server-pane"),
    );
    pane.set_clip_rect(pane_rect.intersect(ui.clip_rect()));
    status_pane(&mut pane, w, &s);
    let notice = w.notice.clone();
    footer(ui, notice.as_deref(), |ui| {
        if action(ui, "STOP SERVER", Kind::Danger) {
            w.ask(Confirm::Stop);
        }
        ui.add_space(8.0);
        if !s.over && action(ui, "END MATCH", Kind::Secondary) {
            w.ask(Confirm::EndMatch);
        }
    });
}

/// A tone's colour: the full-screen console's inks in the shell's palette.
fn tone_colour(tone: Tone) -> egui::Color32 {
    colour(match tone {
        Tone::Plain => palette::TEXT_BODY,
        Tone::Good => palette::MONEY_POS,
        Tone::Notice => palette::AMBER,
        Tone::Warn => palette::MONEY_NEG,
        Tone::Typed => palette::TEXT_TITLE,
    })
}

/// The log's font: the shell's mono, every character one width.
fn log_font() -> egui::FontId {
    egui::FontId::new(15.0, egui::FontFamily::Name("mono-400".into()))
}

/// **The log in `rect`**: every line said and typed, wrapped as the
/// full-screen console wraps it, coloured by tone; following the newest
/// unless scrolled up (the wheel, PgUp and PgDn; Esc back to the newest).
fn log_box(ui: &mut Ui, w: &mut ServerWindow, rect: egui::Rect, keys: bool) {
    ui.painter()
        .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(130));
    ui.painter().rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)),
        egui::StrokeKind::Inside,
    );
    let inner = rect.shrink2(egui::vec2(14.0, 10.0));
    let font = log_font();
    let (cell, row) = ui.fonts(|f| (f.glyph_width(&font, 'M'), f.row_height(&font)));
    let columns = ((inner.width() - 14.0) / cell.max(1.0)).floor().max(20.0) as u16;
    let mut rows: Vec<(String, Tone)> = Vec::new();
    for (line, tone) in &w.log {
        for part in mercs_server::screen::wrap(line, columns) {
            rows.push((part, *tone));
        }
    }
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min))
            .id_salt("server-log"),
    );
    child.spacing_mut().item_spacing.y = 0.0;
    let page = (inner.height() - row).max(row);
    let offset_id = egui::Id::new("server-log-offset");
    let last: f32 = child.ctx().data(|d| d.get_temp(offset_id)).unwrap_or(0.0);
    // A page asked for lets go of the newest for this frame (the area
    // would hold it at the end); the end asked for is clamped to the
    // content, where the area holds it again.
    let jump = keys && w.scroll_pages != 0;
    let mut area = egui::ScrollArea::vertical()
        .id_salt("server-log-scroll")
        .stick_to_bottom(!jump)
        .auto_shrink([false, false]);
    if jump {
        area = area.vertical_scroll_offset((last + page * w.scroll_pages as f32).max(0.0));
        w.scroll_pages = 0;
    }
    if std::mem::take(&mut w.follow) {
        // The rows' whole height less the view's: the newest at the foot.
        // Drawn again next frame, so the area's own clamp settles it.
        area = area.vertical_scroll_offset((rows.len() as f32 * row - inner.height()).max(0.0));
        ui.ctx().request_repaint();
    }
    let output = area.show_rows(&mut child, row, rows.len(), |ui, range| {
        for (text, tone) in &rows[range] {
            ui.label(
                RichText::new(text)
                    .font(font.clone())
                    .color(tone_colour(*tone)),
            );
        }
    });
    let offset = output.state.offset.y;
    child.ctx().data_mut(|d| d.insert_temp(offset_id, offset));
    let max = (output.content_size.y - output.inner_rect.height()).max(0.0);
    if max - offset > row * 1.5 && w.confirm.is_none() {
        let newer = ((max - offset) / row).round() as usize;
        let text = format!("{newer} rows newer below \u{00b7} Esc: the newest");
        // Over the log's rows, on a layer above the page.
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("server-log-newer"),
        ));
        let galley = painter.layout_no_wrap(
            text,
            ui::font_id(&type_ramp::LIST_SUB),
            colour(palette::AMBER_BRIGHT),
        );
        let at = egui::pos2(
            rect.right() - galley.size().x - 16.0,
            rect.bottom() - galley.size().y - 8.0,
        );
        painter.rect_filled(
            egui::Rect::from_min_size(at, galley.size()).expand(4.0),
            0.0,
            colour(palette::FIELD_BLACK),
        );
        painter.galley(at, galley, colour(palette::AMBER_BRIGHT));
    }
}

/// **The command line**: the full-screen console's (`screen::View`), its
/// editing, history and Tab; it holds the keyboard while the page is up.
fn command_line(ui: &mut Ui, w: &mut ServerWindow, rect: egui::Rect, hint_rect: egui::Rect) {
    let id = egui::Id::new("server-command-line");
    let response = ui.interact(rect, id, egui::Sense::click());
    if w.confirm.is_none() {
        response.request_focus();
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                },
            );
        });
        let events = ui.input(|i| i.events.clone());
        for event in events {
            match event {
                egui::Event::Text(text) | egui::Event::Paste(text) => {
                    for c in text.chars().filter(|c| !c.is_control()) {
                        w.key(mercs_server::screen::Key::Char(c));
                    }
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if let Some(k) = crate::server_window::console_key(key, modifiers) {
                        w.key(k);
                    }
                }
                _ => {}
            }
        }
    }
    let painter = ui.painter();
    paint_glass(painter, rect, 1.0, palette::AMBER);
    let font = egui::FontId::new(18.0, egui::FontFamily::Name("mono-400".into()));
    let prompt = painter.layout_no_wrap("> ".to_owned(), font.clone(), colour(palette::AMBER));
    let x0 = rect.left() + 18.0;
    let cy = rect.center().y;
    let prompt_width = prompt.size().x;
    painter.galley(
        egui::pos2(x0, cy - prompt.size().y * 0.5),
        prompt,
        colour(palette::AMBER),
    );
    let typed = w.line.input();
    let cursor = w.line.cursor();
    let before: String = typed.chars().take(cursor).collect();
    let text = painter.layout_no_wrap(typed, font.clone(), colour(palette::TEXT_TITLE));
    let before_width = painter
        .layout_no_wrap(before, font.clone(), colour(palette::TEXT_TITLE))
        .size()
        .x;
    let text_height = text.size().y;
    painter.galley(
        egui::pos2(x0 + prompt_width, cy - text_height * 0.5),
        text,
        colour(palette::TEXT_TITLE),
    );
    if w.confirm.is_none() {
        let caret = egui::Rect::from_min_size(
            egui::pos2(x0 + prompt_width + before_width, cy - text_height * 0.5),
            egui::vec2(2.0, text_height),
        );
        painter.rect_filled(caret, 0.0, colour(palette::AMBER_BRIGHT));
    }
    let hint = w.line.hint().map_or_else(
        || {
            "status \u{00b7} kick <who> \u{00b7} ban <who> \u{00b7} unban <who> \u{00b7} bans \u{00b7} end \u{00b7} quit \u{00b7} Tab completes \u{00b7} Up and Down: the history \u{00b7} PgUp, PgDn, Esc: the log"
                .to_owned()
        },
        str::to_owned,
    );
    // Two lines at most under the log's width, the rest cut short with an
    // ellipsis, rather than running on into the pane beside it.
    let mut job = egui::text::LayoutJob::simple(
        hint,
        ui::font_id(&type_ramp::LIST_SUB),
        colour(palette::TEXT_MUTED),
        hint_rect.width() - 4.0,
    );
    job.wrap.max_rows = 2;
    let galley = painter.layout_job(job);
    painter.galley(
        egui::pos2(hint_rect.left() + 2.0, hint_rect.top()),
        galley,
        colour(palette::TEXT_MUTED),
    );
}

/// The status pane's inks.
#[derive(Clone, Copy)]
enum Ink {
    Plain,
    Dim,
    Notice,
}

/// A line of the status pane, in the log's mono.
fn pane_line(ui: &mut Ui, text: &str, ink: Ink) {
    ui.label(
        RichText::new(text)
            .font(egui::FontId::new(
                14.0,
                egui::FontFamily::Name("mono-400".into()),
            ))
            .color(colour(match ink {
                Ink::Plain => palette::TEXT_BODY,
                Ink::Dim => palette::TEXT_MUTED,
                Ink::Notice => palette::AMBER,
            })),
    );
}

/// **The status pane**: the match and the last second's health held at
/// its head, then the pilots and watchers (Kick, Ban), the kept slots and
/// the bans (Unban) in a list of their own that scrolls under them, so a
/// full server never pushes the match or its health out of view (the
/// owner's round-seven flight: at 1280 by 800 with four pilots the health
/// fell below the pane's fold).
fn status_pane(ui: &mut Ui, w: &mut ServerWindow, s: &ServerStatus) {
    ui.set_max_width(ui.available_width() - 12.0);
    group(ui, "The match");
    if s.name.is_empty() {
        pane_line(ui, "waiting for the host's first status", Ink::Dim);
        return;
    }
    pane_line(
        ui,
        &format!(
            "{} \u{00b7} {} \u{00b7} password {}",
            if s.team_game {
                "a team game"
            } else {
                "free for all"
            },
            if s.rules.is_empty() {
                "rules unnamed"
            } else {
                &s.rules
            },
            if s.password { "on" } else { "off" }
        ),
        Ink::Plain,
    );
    pane_line(
        ui,
        &format!(
            "clock {}  tick {}{}  running {}",
            status::clock(s.match_seconds),
            s.tick,
            if s.over { "  over" } else { "" },
            status::clock(s.up_seconds),
        ),
        Ink::Plain,
    );
    pane_line(
        ui,
        &format!(
            "{}  discovery {}",
            s.address.map_or_else(|| "-".to_owned(), |a| a.to_string()),
            s.discovery_port
                .map_or_else(|| "off".to_owned(), |p| p.to_string())
        ),
        Ink::Plain,
    );
    // Where friends join (ADR 0291), as the console's `status` says it.
    if let Some(join) = s.join_line() {
        pane_line(
            ui,
            &join,
            if s.address.is_some_and(|a| a.ip().is_loopback()) {
                Ink::Notice
            } else {
                Ink::Plain
            },
        );
    }
    pane_line(
        ui,
        &format!("protocol {}  build {}", s.protocol, s.build),
        Ink::Dim,
    );
    // On the internet's master (ADR 0157), as the full-screen console's
    // pane says it.
    if s.listing != status::Listing::Off {
        pane_line(
            ui,
            &s.listing.line(false),
            match s.listing {
                status::Listing::Failed { .. } => Ink::Notice,
                _ => Ink::Plain,
            },
        );
    }
    // Whether internet players can reach it, and the plain advice when
    // they probably cannot (ADR 0160).
    if let Some(reach) = &s.reach {
        pane_line(
            ui,
            &reach.line(),
            if reach.warns() {
                Ink::Notice
            } else {
                Ink::Plain
            },
        );
        if let Some(check) = reach.check_line() {
            pane_line(ui, &check, Ink::Plain);
        }
        if let Some(advice) = reach.advice() {
            pane_line(ui, &advice, Ink::Dim);
        }
        // The router's mapping of the game port (ADR 0162).
        if let Some(mapping) = reach.mapping_line() {
            pane_line(ui, &mapping, Ink::Plain);
        }
    }

    let h = &s.health;
    group(ui, "Health  the last second");
    pane_line(
        ui,
        &format!(
            "tick mean {:.3} ms  max {:.2} ms  busy {:.1} %  overruns {}",
            h.step_mean_ms, h.step_max_ms, h.busy_percent, h.overruns
        ),
        if h.overruns > 0 {
            Ink::Notice
        } else {
            Ink::Plain
        },
    );
    pane_line(
        ui,
        &format!(
            "KB/s up {:.1}  down {:.1}  view lag max {} ticks  rewound {}",
            h.bytes_up as f64 / 1000.0,
            h.bytes_down as f64 / 1000.0,
            h.view_lag_max,
            h.rewound
        ),
        Ink::Plain,
    );

    let mut heading = format!("Pilots  {} of {}", s.pilots(), s.pilot_slots);
    let watchers = s.watchers();
    if watchers > 0 {
        heading.push_str(&format!(" \u{00b7} {watchers} watcher(s)"));
    }
    if s.waiting > 0 {
        heading.push_str(&format!(" \u{00b7} {} at hello", s.waiting));
    }
    group(ui, &heading);
    // The rest of the pane: the people and the bans, scrolling.
    egui::ScrollArea::vertical()
        .id_salt("server-pane-people")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 12.0);
            people_and_bans(ui, w, s);
        });
}

/// The pane's list: a row for each pilot, watcher and kept slot, then the
/// bans with Unban.
fn people_and_bans(ui: &mut Ui, w: &mut ServerWindow, s: &ServerStatus) {
    if s.people.is_empty() {
        pane_line(ui, "nobody yet", Ink::Dim);
    }
    for p in &s.people {
        person_row(ui, w, p, s.team_game);
        ui.add_space(4.0);
    }

    group(ui, &format!("Bans  {}", s.banned.len()));
    if s.banned.is_empty() {
        pane_line(ui, "nobody is banned", Ink::Dim);
    }
    for name in &s.banned {
        let rect = row_glass(ui, 42.0);
        let galley = tracked(ui.painter(), name, 16.0, 0.04, true);
        ui.painter().galley(
            egui::pos2(rect.left() + 18.0, rect.center().y - galley.size().y * 0.5),
            galley,
            colour(palette::TEXT),
        );
        let button = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 98.0, rect.center().y - SMALL_BUTTON * 0.5),
            egui::vec2(88.0, SMALL_BUTTON),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(button)
                .layout(Layout::right_to_left(Align::Center))
                .id_salt(("unban", name)),
        );
        if small_action(&mut child, "UNBAN", Kind::Secondary) {
            w.unban(name);
        }
        ui.add_space(4.0);
    }
}

/// A row's glass across the pane, `height` tall.
fn row_glass(ui: &mut Ui, height: f32) -> egui::Rect {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    paint_glass(ui.painter(), rect, 0.0, palette::AMBER_DIM);
    rect
}

/// **A pilot's or a watcher's row**: the name with who it is (slot,
/// pilot, Mech, squad) and Kick and Ban on its first line, the figures the
/// console's table carries across the row's whole width under it; a kept
/// slot, Ban alone. Two lines where the figures fit one, which they do in
/// a window's first size (1280 by 800); the row grows where they wrap.
fn person_row(ui: &mut Ui, w: &mut ServerWindow, p: &Person, team_game: bool) {
    let kept = matches!(p.state, State::Kept(_));
    let name = tracked(ui.painter(), &p.name, 18.0, 0.04, true);
    let mut who = vec![match p.pilot {
        Some(n) => format!("slot {} \u{00b7} pilot {n}", p.slot),
        None => format!("slot {} \u{00b7} watcher", p.slot),
    }];
    if let Some(mech) = &p.mech {
        who.push(mech.clone());
    }
    if team_game && let Some(team) = p.team {
        who.push(format!("squad {}", status::squad(team)));
    }
    let mut figures = Vec::new();
    match p.state {
        State::Kept(left) => figures.push(format!("left: kept {left:.0} s")),
        State::Building => figures.push("building the match".to_owned()),
        State::Playing => {
            figures.push(
                p.ping_ms
                    .map_or_else(|| "- ms".to_owned(), |ms| format!("{ms} ms")),
            );
            figures.push(
                p.loss_percent
                    .map_or_else(|| "-".to_owned(), |l| format!("{l:.1}% lost")),
            );
        }
    }
    if p.pilot.is_some() {
        figures.push(format!("kills {} \u{00b7} score {}", p.kills, p.score));
    }
    if !kept {
        figures.push(status::short_clock(p.connected_seconds));
    }
    figures.push(format!("key {}", p.key));
    let buttons = if kept { 64.0 } else { 136.0 };
    let width = ui.available_width();
    let font = ui::font_id(&type_ramp::LIST_SUB);
    // Who it is beside the name where it fits before the buttons; else it
    // leads the figures' line.
    let who = who.join(" \u{00b7} ");
    let beside =
        ui.painter()
            .layout_no_wrap(who.clone(), font.clone(), colour(palette::TEXT_MUTED));
    let room = width - 18.0 - name.size().x - 12.0 - buttons - 20.0;
    let (beside, figures) = if beside.size().x <= room {
        (Some(beside), figures.join(" \u{00b7} "))
    } else {
        (
            None,
            format!("{who} \u{00b7} {}", figures.join(" \u{00b7} ")),
        )
    };
    let detail = ui
        .painter()
        .layout(figures, font, colour(palette::TEXT_MUTED), width - 36.0);
    let head = name.size().y.max(SMALL_BUTTON);
    let rect = row_glass(ui, 5.0 + head + 3.0 + detail.size().y + 6.0);
    let head_mid = rect.top() + 5.0 + head * 0.5;
    let name_width = name.size().x;
    ui.painter().galley(
        egui::pos2(rect.left() + 18.0, head_mid - name.size().y * 0.5),
        name,
        colour(if kept {
            palette::TEXT_MUTED
        } else {
            palette::TEXT_TITLE
        }),
    );
    if let Some(beside) = beside {
        ui.painter().galley(
            egui::pos2(
                rect.left() + 18.0 + name_width + 12.0,
                head_mid - beside.size().y * 0.5 + 1.0,
            ),
            beside,
            colour(palette::TEXT_MUTED),
        );
    }
    ui.painter().galley(
        egui::pos2(rect.left() + 18.0, rect.top() + 5.0 + head + 3.0),
        detail,
        colour(match p.state {
            State::Kept(_) => palette::TEXT_DISABLED,
            State::Building => palette::AMBER,
            State::Playing => palette::TEXT_MUTED,
        }),
    );
    let area = egui::Rect::from_min_size(
        egui::pos2(rect.right() - buttons - 10.0, head_mid - SMALL_BUTTON * 0.5),
        egui::vec2(buttons, SMALL_BUTTON),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(area)
            .layout(Layout::right_to_left(Align::Center))
            .id_salt(("person", p.slot, &p.key)),
    );
    if small_action(&mut child, "BAN", Kind::Danger) {
        w.ask(Confirm::Ban(p.clone()));
    }
    if !kept {
        child.add_space(6.0);
        if small_action(&mut child, "KICK", Kind::Secondary) {
            w.ask(Confirm::Kick(p.clone()));
        }
    }
}

/// **The confirmation**: the question over the page, which it holds until
/// answered (Enter confirms, Esc cancels).
fn confirm(context: &egui::Context, w: &mut ServerWindow) {
    let Some(what) = w.confirm.clone() else {
        return;
    };
    let screen = context.screen_rect();
    egui::Area::new(egui::Id::new("server-confirm-dim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(context, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(170));
        });
    let (title, detail, yes) = what.question();
    let danger = matches!(what, Confirm::Ban(_) | Confirm::Stop);
    egui::Area::new(egui::Id::new("server-confirm"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(context, |ui| {
            let width = 560.0;
            ui.set_width(width);
            let top = ui.cursor().min;
            let glass = ui.painter().add(egui::Shape::Noop);
            ui.add_space(24.0);
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                ui.vertical(|ui| {
                    ui.set_width(width - 56.0);
                    let heading = tracked(ui.painter(), &title, 26.0, 0.04, true);
                    let (at, _) = ui.allocate_exact_size(heading.size(), egui::Sense::hover());
                    ui.painter()
                        .galley(at.min, heading, colour(palette::TEXT_TITLE));
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(&detail)
                            .font(ui::font_id(&type_ramp::BODY))
                            .color(colour(palette::TEXT_BODY)),
                    );
                    ui.add_space(20.0);
                    ui.horizontal(|ui| {
                        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
                        if action(ui, yes, if danger { Kind::Danger } else { Kind::Primary })
                            || enter
                        {
                            w.confirmed();
                        } else if action(ui, "CANCEL", Kind::Secondary) || escape {
                            w.confirm = None;
                        }
                    });
                });
            });
            ui.add_space(24.0);
            let rect = egui::Rect::from_min_size(top, egui::vec2(width, ui.min_rect().height()));
            ui.painter().set(
                glass,
                egui::Shape::Vec(vec![
                    egui::Shape::rect_filled(rect, 0.0, colour(palette::FIELD_BLACK)),
                    egui::Shape::rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(1.0, ink(palette::AMBER, 0.6)),
                        egui::StrokeKind::Inside,
                    ),
                    egui::Shape::rect_filled(
                        egui::Rect::from_min_size(rect.min, egui::vec2(4.0, rect.height())),
                        0.0,
                        colour(if danger {
                            palette::DANGER
                        } else {
                            palette::AMBER
                        }),
                    ),
                ]),
            );
        });
}

// ---------------------------------------------------------------- ended

fn ended(ui: &mut Ui, w: &mut ServerWindow) {
    let Some(e) = w.ended().cloned() else {
        return;
    };
    header(
        ui,
        "THE MATCH ENDED",
        &format!(
            "{} \u{00b7} {} \u{00b7} {}",
            e.last.name.to_uppercase(),
            e.reason().to_uppercase(),
            status::clock(e.ran_seconds)
        ),
    );
    let body_height = (ui.available_height() - FOOTER - 24.0).max(160.0);
    let top = ui.cursor().min;
    let width = ui.available_width();
    let left_width = (width * 0.56).max(360.0).min(width - 300.0);
    ui.allocate_rect(
        egui::Rect::from_min_size(top, egui::vec2(width, body_height)),
        egui::Sense::hover(),
    );
    log_box(
        ui,
        w,
        egui::Rect::from_min_size(top, egui::vec2(left_width, body_height)),
        false,
    );
    let pane_rect = egui::Rect::from_min_max(
        egui::pos2(top.x + left_width + 20.0, top.y),
        egui::pos2(top.x + width, top.y + body_height),
    );
    let mut pane = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(pane_rect)
            .layout(Layout::top_down(Align::Min))
            .id_salt("server-report"),
    );
    egui::ScrollArea::vertical()
        .id_salt("server-report-scroll")
        .auto_shrink([false, false])
        .show(&mut pane, |ui| {
            ui.set_max_width(ui.available_width() - 12.0);
            group(ui, "The scores");
            let mut players: Vec<_> = e
                .scores
                .players
                .iter()
                .filter(|l| !l.name.is_empty())
                .collect();
            players.sort_by(|a, b| b.score.cmp(&a.score).then(b.kills.cmp(&a.kills)));
            if players.is_empty() {
                pane_line(ui, "nobody flew", Ink::Dim);
            }
            for (n, line) in players.iter().enumerate() {
                let rect = row_glass(ui, 42.0);
                let name = tracked(
                    ui.painter(),
                    &format!("{}. {}", n + 1, line.name),
                    17.0,
                    0.04,
                    true,
                );
                ui.painter().galley(
                    egui::pos2(rect.left() + 18.0, rect.center().y - name.size().y * 0.5),
                    name,
                    colour(if n == 0 {
                        palette::AMBER_BRIGHT
                    } else {
                        palette::TEXT
                    }),
                );
                let figures = ui.painter().layout_no_wrap(
                    format!("score {}   kills {}", line.score, line.kills),
                    ui::font_id(&type_ramp::DATA_SMALL),
                    colour(palette::TEXT_BODY),
                );
                ui.painter().galley(
                    egui::pos2(
                        rect.right() - figures.size().x - 18.0,
                        rect.center().y - figures.size().y * 0.5,
                    ),
                    figures,
                    colour(palette::TEXT_BODY),
                );
                ui.add_space(4.0);
            }
            group(ui, "The server");
            pane_line(
                ui,
                &format!("{} ticks, {} overruns", e.ticks, e.overruns),
                Ink::Plain,
            );
            pane_line(
                ui,
                &format!(
                    "{} on {} \u{00b7} {} pilot slot(s)",
                    e.last.name, e.last.map, e.last.pilot_slots
                ),
                Ink::Plain,
            );
            group(ui, "The end's report");
            for line in &e.lines {
                ui.label(
                    RichText::new(line.trim_start_matches("mercs-server: "))
                        .font(ui::font_id(&type_ramp::LIST_SUB))
                        .color(colour(palette::TEXT_MUTED)),
                );
            }
        });
    let notice = w.notice.clone();
    footer(ui, notice.as_deref(), |ui| {
        if action(ui, "START AGAIN", Kind::Primary) {
            w.start();
        }
        ui.add_space(8.0);
        if action(ui, "SETTINGS", Kind::Secondary) {
            w.back_to_settings();
        }
    });
}
