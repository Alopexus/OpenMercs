// **The title's MULTIPLAYER page, drawn** (ADR 0141): the menu pages' look
// (`menu_pages`), over the client's state for it (`crate::net_shell`).
//
// The original's NetMech shell began with a callsign and a transport, then
// the game list with each game's player count, and its Mech selection came
// later in the ready room (`docs/behavior/netmech.md`, *Session flow*).
// This page is that flow's first screen with the lobby still to come: the
// callsign, the Mech asked for in the hello, the games LAN discovery finds,
// and a direct connect by address. JOIN takes the command line's path in.
//
// ADR 0158: the games list is one of four, switched at its head: the LAN's,
// the internet's (the master server's, with its filters and order), the
// favourites and the recent servers. Every row carries a star.

use super::design_bay;
use super::menu_pages::{
    Kind, action, claim_focus, field, lit, note, paint_glass, secret_field, section, segments,
};
use super::title_screen::{Part, ink, mix, tracked};
use super::*;

use crate::net_browser::{Listed, REGIONS, RULES, Saved, step};
use crate::net_shell::{List, Offered, Page, Pick, Target};

/// A page row's height, as the menu pages'.
const ROW_HEIGHT: f32 = 46.0;

/// One part of the MULTIPLAYER page.
pub(super) fn multiplayer(ui: &mut Ui, part: Part, archive: Option<&Archive>) {
    // A co-op lobby held (ADR 0222 §11): the page is the lobby's.
    if crate::coop_remote::active() {
        match part {
            Part::Body => super::coop_lobby_page::body(ui),
            Part::Footer => super::coop_lobby_page::footer(ui),
        }
        return;
    }
    crate::net_shell::with(|page| {
        let code = page
            .asked_mech()
            .map_or("", |m| &m.configuration)
            .to_owned();
        if let Some(source) = archive
            && design_bay::overlay(ui, part, source, &code)
        {
            if let Some(choice) = design_bay::take(design_bay::NETWORK)
                && let Some(i) = page
                    .mechs
                    .iter()
                    .position(|m| m.configuration.eq_ignore_ascii_case(&choice))
            {
                page.mech = i;
                page.refusal = None;
            }
            return;
        }
        if let Some(offer) = &page.offer {
            let changed = offer.changed();
            match part {
                Part::Body => {
                    section(
                        ui,
                        if changed {
                            "REQUESTED SEAT TAKEN"
                        } else {
                            "READY CHECK"
                        },
                    );
                    note(
                        ui,
                        &format!(
                            "{}   /   {}   /   {}",
                            page.callsign(),
                            offer.server,
                            offer.map()
                        ),
                    );
                    note(
                        ui,
                        &format!(
                            "Requested   {}",
                            design_bay::name(design_bay::NETWORK, &offer.requested)
                        ),
                    );
                    note(
                        ui,
                        &format!("Server offer   {}", offer.offered.to_uppercase()),
                    );
                    if changed {
                        note(
                            ui,
                            "This is a different Mech. Accept it to fly, or decline to change your request.",
                        );
                    }
                    if let Some(source) = archive {
                        design_bay::preview(
                            ui,
                            source,
                            design_bay::NETWORK,
                            &offer.offered,
                            ui.clip_rect().height() - 145.,
                        );
                    }
                }
                Part::Footer => {
                    if action(ui, "DECLINE", Kind::Secondary) {
                        page.decline_seat();
                    } else if action(
                        ui,
                        if changed { "ACCEPT AND READY" } else { "READY" },
                        Kind::Primary,
                    ) {
                        page.accept_seat();
                    }
                }
            }
            return;
        }
        match part {
            Part::Body => {
                if let Some(source) = archive {
                    let h = ui.clip_rect().height().clamp(250., 670.) - 12.;
                    ui.columns(2,|cols|{
                        let left=&mut cols[0];
                        design_bay::preview(left,source,design_bay::NETWORK,&code,h-106.);
                        left.horizontal_wrapped(|ui|{
                            if design_bay::chip(ui,"CHANGE MECH",false){
                                design_bay::open(design_bay::NETWORK,&code,page.mechs.iter().map(|m|m.configuration.clone()),source);
                            }
                            if !code.is_empty()&&design_bay::chip(ui,"MECHLAB",false){design_bay::edit(design_bay::NETWORK,&code,source);}
                        });
                        if design_bay::custom_seat(){
                            note(left,"Local design only. This server protocol accepts named variants. Choose a stock or host-provided variant before joining.");
                            if design_bay::chip(left,"USE BASE VARIANT",false){design_bay::forget(design_bay::NETWORK);}
                        }else{note(left,"Server seat   /   Pending");}
                        design_bay::message(left);
                        egui::ScrollArea::vertical().id_salt("network-options").max_height(h).show(&mut cols[1],|ui|body(ui,page));
                    });
                } else {
                    body(ui, page);
                }
            }
            Part::Footer => footer(ui, page),
        }
    });
}

fn return_to_addons(ui: &mut Ui) {
    if std::env::var_os("MERCS_SUPERVISED").is_some()
        && action(ui, "CLOSE GAME AND OPEN ADDONS", Kind::Secondary)
    {
        crate::launcher_api::RETURN_TO_ADDONS.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

fn body(ui: &mut Ui, page: &mut Page) {
    note(ui, "Choose a game or enter a server address.");
    // Why the last join came back, first: it is what he looks for.
    if let Some(refusal) = &page.refusal {
        ui.add_space(16.0);
        refusal_box(ui, refusal);
        if refusal.lines.iter().any(|s| s.contains("ADDONS")) {
            return_to_addons(ui);
        }
        troubleshooter(ui, page);
    }
    // Why the last co-op lobby was left or would not have this player.
    if let Some(why) = crate::coop_remote::with(|l| l.error.clone()) {
        ui.add_space(16.0);
        if why.contains("ADDONS") {
            return_to_addons(ui);
        }
        ui.label(
            RichText::new(why)
                .font(ui::font_id(&type_ramp::BODY))
                .color(colour(palette::DANGER)),
        );
    }
    ui.add_space(22.0);
    let hint = page.default_name.clone();
    field(ui, "Callsign", &mut page.name, &hint);
    ui.add_space(16.0);
    section(ui, "Mech");
    if let Some(next) = mech_row(ui, &page.mechs, page.mech) {
        page.mech = next;

        design_bay::forget(design_bay::NETWORK);
    }
    ui.add_space(4.0);
    note(
        ui,
        "Stock or host-provided variants only. Review your actual seat before Ready.",
    );
    ui.add_space(24.0);
    let heading = ui.cursor();
    if page.scroll_to_list {
        // At once: a still's frames do not advance an animation.
        ui.scroll_to_rect_animation(
            egui::Rect::from_min_size(heading.min, egui::vec2(10.0, 10.0)),
            Some(Align::TOP),
            egui::style::ScrollAnimation::none(),
        );
    }
    section(ui, "Games");
    let lists = [
        (List::Lan, "THIS NETWORK"),
        (List::Internet, "INTERNET"),
        (List::Favourites, "FAVOURITES"),
        (List::Recent, "RECENT"),
    ];
    if let Some(list) = segments(ui, &lists, page.list) {
        page.show(list);
    }
    ui.add_space(12.0);
    match page.list {
        List::Lan => lan_list(ui, page),
        List::Internet => internet_list(ui, page),
        List::Favourites | List::Recent => kept_list(ui, page),
    }
    ui.add_space(18.0);
    if field(
        ui,
        "Direct connect",
        &mut page.address,
        "Host or host:port (default 47100)",
    )
    .changed()
    {
        page.typed_address();
    }
    ui.add_space(4.0);
    note(
        ui,
        "The first join pins the server certificate. Future joins must match.",
    );
    ui.add_space(18.0);
    secret_field(ui, "Password", &mut page.password, "none");
    ui.add_space(4.0);
    note(ui, "Required for locked games. Cleared when you quit.");
}

fn footer(ui: &mut Ui, page: &mut Page) {
    // A co-op lobby of the master's list is joined through the lobby's
    // page, and its lock asks for the password first.
    let lobby = page.picked_coop();
    let asks_password = lobby.as_ref().is_some_and(|l| l.locked) && page.password.is_empty();
    let joining = page.joining();
    let ready = joining.is_none() && page.target().is_some();
    let failure = joining.is_none() && page.refusal.is_some();
    let line = match (joining, &lobby) {
        (None, _) if failure => page
            .refusal
            .as_ref()
            .map(|notice| format!("{} · See details above", notice.title)),
        (Some(said), _) => Some(format!("Joining {said}\u{2026}")),
        (None, Some(row)) if asks_password => Some(format!(
            "{} is locked. Enter its password to join.",
            row.name
        )),
        (None, Some(row)) => Some(format!(
            "{}, a co-op lobby, as {}",
            row.name,
            page.callsign()
        )),
        (None, None) => page.target().map(|target: Target| {
            let at = target.said();
            let mech = page
                .asked_mech()
                .map_or_else(|| "the server's Mech".to_owned(), short_mech);
            format!("Selected {at} · {} · {mech}", page.callsign())
        }),
    };
    if let Some(line) = &line {
        ui.add_space(16.0);
        let status = RichText::new(line)
            .font(ui::font_id(&type_ramp::LIST_SUB))
            .color(colour(if failure {
                palette::DANGER
            } else {
                palette::AMBER_BRIGHT
            }));
        if ui::touch::kit::fitted(ui.ctx()) {
            ui.add_sized(
                [ui.available_width() - 360., 48.],
                egui::Label::new(status).truncate(),
            );
        } else {
            ui.label(status);
        }
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        match &lobby {
            Some(row) => {
                if ready && !asks_password && action(ui, "JOIN CO-OP", Kind::Primary) {
                    page.join_coop(row);
                }
            }
            None => {
                if ready
                    && !design_bay::custom_seat()
                    && action(
                        ui,
                        if failure { "RECONNECT" } else { "JOIN" },
                        Kind::Primary,
                    )
                {
                    page.review_seat = true;
                    page.join();
                }
            }
        }
        // ADR 0222 §11: a co-op lobby by the address typed.
        if !page.address.trim().is_empty() && action(ui, "JOIN CO-OP", Kind::Secondary) {
            let name = page.callsign().to_owned();
            let hash = page.prj_hash.unwrap_or_default();
            let password = page.password.clone();
            crate::coop_remote::with(|l| l.join(&page.address, &name, hash, &password));
        }
    });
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

/// **The LAN's games** (ADR 0141): name, map, pilots of slots, rules, the
/// address it is joined at and the ping; a game on another protocol or
/// build says it will refuse this one.
fn lan_list(ui: &mut Ui, page: &mut Page) {
    if let Some(error) = &page.browser_error {
        note(ui, error);
    } else if page.servers.is_empty() {
        note(ui, "Looking for LAN games…");
    }
    let servers = page.servers.clone();
    for server in &servers {
        let info = &server.info;
        let title = format!("{} \u{00b7} {}", info.name, info.map);
        let detail = format!(
            "{} of {} pilots \u{00b7} {} \u{00b7} {} \u{00b7} {} ms",
            info.players,
            info.slots,
            info.rules,
            server.join_addresses()[0],
            server.ping.as_millis()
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
            page.selected.as_ref() == Some(&pick),
            page.is_favourite(&saved),
            &title,
            &detail,
            warning,
            false,
        ) {
            Press::Row => page.select(pick),
            Press::Star => page.star(saved),
            Press::None => {}
        }
        ui.add_space(6.0);
    }
}

/// **The internet's games** (ADR 0158): the master server's list, what it
/// is doing (asking, answered, unreachable and why), its filters and
/// order, and the rows.
fn internet_list(ui: &mut Ui, page: &mut Page) {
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
    ui.horizontal(|ui| {
        if action(ui, "REFRESH", Kind::Secondary) {
            page.internet.refresh();
        }
        ui.add_space(12.0);
        ui.label(
            RichText::new(status)
                .font(ui::font_id(&type_ramp::LIST_SUB))
                .color(colour(palette::TEXT_MUTED)),
        );
    });
    ui.add_space(10.0);
    if let Some(error) = page.internet.error() {
        let error = error.to_owned();
        master_box(ui, &host, &error, !page.internet.rows.is_empty());
        ui.add_space(10.0);
    }
    // Filters over no list at all would only say nothing twice.
    if page.internet.rows_at.is_some() {
        filters_row(ui, page);
        ui.add_space(10.0);
    }
    let rows = page.listed();
    if rows.is_empty() && page.internet.rows_at.is_some() {
        note(
            ui,
            if page.internet.rows.is_empty() {
                "The master lists no games now."
            } else {
                "No games match these filters."
            },
        );
    }
    for row in &rows {
        listed_row(ui, page, row, Pick::Listed(row.id.clone()), None);
    }
}

/// One of the master's games as a row, starred by its certificate.
fn listed_row(ui: &mut Ui, page: &mut Page, row: &Listed, pick: Pick, kept: Option<&Saved>) {
    let title = format!("{} \u{00b7} {}", row.name, row.map);
    let mut detail = row.figures(page.lan_ping(&row.fingerprint));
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
        page.selected.as_ref() == Some(&pick),
        page.is_favourite(&saved),
        &title,
        &detail,
        warning.as_deref(),
        row.locked,
    ) {
        Press::Row => page.select(pick),
        Press::Star => page.star(saved),
        Press::None => {}
    }
    ui.add_space(6.0);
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
fn master_box(ui: &mut Ui, host: &str, error: &str, has_rows: bool) {
    egui::Frame::new()
        .fill(ink(palette::AMBER_DIM, 0.10))
        .stroke(egui::Stroke::new(1.0, ink(palette::AMBER_DIM, 0.55)))
        .inner_margin(egui::Margin::symmetric(20, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let title = tracked(
                ui.painter(),
                "THE MASTER SERVER CANNOT BE REACHED",
                16.0,
                0.10,
                true,
            );
            let (rect, _) = ui.allocate_exact_size(title.size(), egui::Sense::hover());
            ui.painter()
                .galley(rect.min, title, colour(palette::AMBER_BRIGHT));
            ui.add_space(6.0);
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
            for line in &lines {
                ui.label(
                    RichText::new(line)
                        .font(ui::font_id(&type_ramp::BODY))
                        .color(colour(palette::TEXT)),
                );
            }
        });
}

/// The internet list's filters and order, as chips that step or switch.
fn filters_row(ui: &mut Ui, page: &mut Page) {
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
    let filters = &mut page.filters;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        let label = |name: &str, v: Option<String>| {
            format!("{name}: {}", v.unwrap_or_else(|| "ANY".to_owned()))
        };
        if chip(
            ui,
            &label("RULES", any(&filters.rules)),
            filters.rules.is_some(),
        ) {
            filters.rules = step(&rules, &filters.rules);
        }
        if chip(
            ui,
            &label("MODE", any(&filters.mode)),
            filters.mode.is_some(),
        ) {
            filters.mode = step(&modes, &filters.mode);
        }
        if chip(ui, &label("MAP", any(&filters.map)), filters.map.is_some()) {
            filters.map = step(&maps, &filters.map);
        }
        let region = filters
            .region
            .as_deref()
            .map(|r| crate::net_browser::region_name(r).to_uppercase());
        if chip(ui, &label("REGION", region), filters.region.is_some()) {
            filters.region = step(&regions, &filters.region);
        }
        if chip(ui, "NOT FULL", filters.not_full) {
            filters.not_full = !filters.not_full;
        }
        if chip(ui, "THIS VERSION ONLY", filters.this_version) {
            filters.this_version = !filters.this_version;
        }
        if filters.any() && chip(ui, "CLEAR", false) {
            *filters = crate::net_browser::Filters::default();
        }
        ui.add_space(10.0);
        if chip(ui, &format!("SORT: {}", page.sort.label()), false) {
            page.sort = page.sort.next();
        }
    });
}

/// **The favourites or the recent servers**: each joinable at its kept
/// address with its kept certificate; a favourite the master or the LAN
/// lists now shows its live entry.
fn kept_list(ui: &mut Ui, page: &mut Page) {
    let favourites = page.list == List::Favourites;
    let kept = if favourites {
        page.favourites.clone()
    } else {
        page.recent.clone()
    };
    if kept.is_empty() {
        note(
            ui,
            if favourites {
                "Star a game to save it here."
            } else {
                "Your last ten servers appear here."
            },
        );
        return;
    }
    if let Some(error) = page.internet.error() {
        note(
            ui,
            &format!("Directory unavailable ({error}). Using saved addresses."),
        );
        ui.add_space(8.0);
    }
    for saved in &kept {
        let pick = Pick::Saved(saved.clone());
        if let Some(live) = page.live(saved).cloned() {
            listed_row(ui, page, &live, pick, Some(saved));
            continue;
        }
        let (title, detail, warning) = if let Some(lan) = page.live_lan(saved) {
            let info = &lan.info;
            (
                format!("{} \u{00b7} {}", info.name, info.map),
                format!(
                    "{} of {} pilots \u{00b7} {} \u{00b7} on this network at {} \u{00b7} {} ms",
                    info.players,
                    info.slots,
                    info.rules,
                    lan.join_addresses()[0],
                    lan.ping.as_millis()
                ),
                None,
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
                format!("{at} \u{00b7} not listed now \u{00b7} {pinned}"),
                None,
            )
        };
        match server_row(
            ui,
            page.selected.as_ref() == Some(&pick),
            page.is_favourite(saved),
            &title,
            &detail,
            warning,
            false,
        ) {
            Press::Row => page.select(pick),
            Press::Star => page.star(saved.clone()),
            Press::None => {}
        }
        ui.add_space(6.0);
    }
}

/// A small control that steps a filter or switches it: lit amber while it
/// narrows the list.
fn chip(ui: &mut Ui, text: &str, on: bool) -> bool {
    let label = tracked(ui.painter(), text, 13.0, 0.10, true);
    let height = if ui::touch::kit::fitted(ui.ctx()) {
        48.0
    } else {
        32.0
    };
    let size = egui::vec2(label.size().x + 28.0, height);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let response = ui::follow_focus(response).on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, text));
    claim_focus(ui, &response);
    let lit = lit(ui, &response);
    let painter = ui.painter();
    if on {
        painter.rect_filled(rect, 0.0, ink(palette::AMBER, 0.82 + 0.18 * lit));
    } else {
        paint_glass(painter, rect, lit, palette::AMBER_DIM);
    }
    let ink_of = if on {
        colour(palette::ON_AMBER)
    } else {
        mix(palette::TEXT, palette::TEXT_TITLE, lit, 1.0)
    };
    painter.galley(rect.center() - label.size() * 0.5, label, ink_of);
    response.clicked()
}

/// **A server in a list**: its name and map over its figures, a warning
/// under them when something stands in the way, the picked one held lit,
/// and a star at its right (the menu pages' saved-career row, with the
/// star).
fn server_row(
    ui: &mut Ui,
    selected: bool,
    starred: bool,
    title: &str,
    detail: &str,
    warning: Option<&str>,
    locked: bool,
) -> Press {
    let width = ui.available_width();
    // A locked row keeps room beside its star for the padlock.
    let star_room = if locked { 100.0 } else { 56.0 };
    let wrap = (width - 48.0 - star_room).max(80.0);
    let name = tracked(ui.painter(), &title.to_uppercase(), 18.0, 0.08, true);
    let line = ui.painter().layout(
        detail.to_owned(),
        ui::font_id(&type_ramp::LIST_SUB),
        colour(palette::TEXT_MUTED),
        wrap,
    );
    let warned = warning.map(|w| {
        ui.painter().layout(
            w.to_owned(),
            ui::font_id(&type_ramp::LIST_SUB),
            colour(palette::MONEY_NEG),
            wrap,
        )
    });
    let height = (9.0
        + name.size().y
        + 2.0
        + line.size().y
        + warned.as_ref().map_or(0.0, |w| w.size().y + 2.0)
        + 10.0)
        .max(62.0);
    // **The row and its star are two controls side by side** (round
    // eight): the row's press stops short of the star's square, so the
    // keys' arrows reach the star as the pad's Right does (egui's arrows
    // pass over a control that lies inside another's rectangle).
    let (id, rect) = ui.allocate_space(egui::vec2(width, height));
    let centre = egui::pos2(rect.right() - 30.0, rect.center().y);
    let side = if ui::touch::kit::fitted(ui.ctx()) {
        48.0
    } else {
        44.0
    };
    let area = egui::Rect::from_center_size(centre, egui::Vec2::splat(side));
    let response = ui.interact(rect.with_max_x(area.left() - 2.0), id, egui::Sense::click());
    let response = ui::follow_focus(response).on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, title)
    });
    claim_focus(ui, &response);
    let lit = lit(ui, &response).max(if selected { 0.7 } else { 0.0 });
    let painter = ui.painter();
    paint_glass(
        painter,
        rect,
        lit,
        if selected {
            palette::AMBER
        } else {
            palette::AMBER_DIM
        },
    );
    if selected {
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, ink(palette::AMBER, 0.55)),
            egui::StrokeKind::Inside,
        );
    }
    let x = rect.left() + 24.0 + 6.0 * lit;
    let name_height = name.size().y;
    let line_height = line.size().y;
    painter.galley(
        egui::pos2(x, rect.top() + 9.0),
        name,
        if selected {
            colour(palette::AMBER_BRIGHT)
        } else {
            mix(palette::TEXT, palette::TEXT_TITLE, lit, 1.0)
        },
    );
    let y = rect.top() + 11.0 + name_height;
    painter.galley(egui::pos2(x, y), line, colour(palette::TEXT_MUTED));
    if let Some(warned) = warned {
        painter.galley(
            egui::pos2(x, y + line_height + 2.0),
            warned,
            colour(palette::MONEY_NEG),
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
    let hot = star.hovered() || star.has_focus();
    paint_star(ui.painter(), centre, 11.0, starred, hot);
    if locked {
        paint_padlock(
            ui.painter(),
            egui::pos2(centre.x - 44.0, centre.y),
            selected,
        );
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
fn paint_padlock(painter: &egui::Painter, centre: egui::Pos2, selected: bool) {
    let ink = if selected {
        colour(palette::AMBER_BRIGHT)
    } else {
        colour(palette::TEXT_MUTED)
    };
    let body = egui::Rect::from_center_size(centre + egui::vec2(0.0, 4.0), egui::vec2(16.0, 12.0));
    painter.rect_filled(body, 2.0, ink);
    let stroke = egui::Stroke::new(2.0, ink);
    let (left, right, top) = (body.left() + 3.5, body.right() - 3.5, body.top() - 6.0);
    painter.line_segment(
        [egui::pos2(left, body.top()), egui::pos2(left, top + 3.0)],
        stroke,
    );
    painter.line_segment(
        [egui::pos2(right, body.top()), egui::pos2(right, top + 3.0)],
        stroke,
    );
    painter.line_segment(
        [egui::pos2(left + 1.5, top), egui::pos2(right - 1.5, top)],
        stroke,
    );
    painter.line_segment(
        [egui::pos2(left, top + 3.0), egui::pos2(left + 1.5, top)],
        stroke,
    );
    painter.line_segment(
        [egui::pos2(right, top + 3.0), egui::pos2(right - 1.5, top)],
        stroke,
    );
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

/// **What to do about the failed join** (item 22): TROUBLESHOOT, RETRY and
/// BACK under the notice, and the troubleshooter's panel when it is open.
///
/// RETRY runs the same join again to the game still selected, with the
/// Mech, callsign and password as they stand, and asks for the seat afresh.
/// BACK puts the notice away and keeps the selection. The panel says the
/// step that failed, then offers one bounded check of the selected
/// address, which can be cancelled, and a redacted summary, copied when and
/// only when its button is pressed; under them, what is known and what to
/// try, in [`crate::net_diagnosis`]'s words.
fn troubleshooter(ui: &mut Ui, page: &mut Page) {
    let open = page.troubleshoot.open;
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if page.diagnosis().is_some()
            && action(
                ui,
                if open {
                    "HIDE TROUBLESHOOTING"
                } else {
                    "TROUBLESHOOT"
                },
                Kind::Secondary,
            )
        {
            page.troubleshoot(!open);
        }
        if page.retry_available()
            && !design_bay::custom_seat()
            && action(ui, "RETRY", Kind::Primary)
        {
            page.retry();
        }
        if action(ui, "BACK", Kind::Secondary) {
            page.dismiss_refusal();
        }
    });
    let Some(diagnosis) = page.diagnosis().filter(|_| page.troubleshoot.open) else {
        return;
    };
    let line = |ui: &mut Ui, text: &str, colour_of: theme::Colour| {
        ui.label(
            RichText::new(text)
                .font(ui::font_id(&type_ramp::BODY))
                .color(colour(colour_of)),
        );
    };
    ui.add_space(8.0);
    egui::Frame::new()
        .fill(ink(palette::AMBER, 0.06))
        .stroke(egui::Stroke::new(1.0, ink(palette::AMBER, 0.35)))
        .inner_margin(egui::Margin::symmetric(20, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            note(ui, "Step that failed");
            line(ui, diagnosis.phase.said(), palette::TEXT);
            ui.add_space(8.0);
            // The panel's actions before its reading: a pad's step goes
            // only to a control on screen, and on a phone's height the
            // reading alone is taller than the screen.
            let checking = page.rechecking();
            let checkable = checking.is_some() || page.recheck_available();
            ui.horizontal_wrapped(|ui| {
                if checking.is_some() {
                    if action(ui, "CANCEL CHECK", Kind::Secondary) {
                        page.cancel_recheck();
                    }
                } else if checkable && action(ui, "CHECK AGAIN", Kind::Secondary) {
                    page.start_recheck();
                }
                if action(
                    ui,
                    if page.troubleshoot.copied {
                        "SUMMARY COPIED"
                    } else {
                        "COPY SUMMARY"
                    },
                    Kind::Secondary,
                ) {
                    page.copy_summary();
                }
            });
            if let Some(elapsed) = checking {
                line(
                    ui,
                    &format!(
                        "Checking the selected address\u{2026} {:.0} s",
                        elapsed.as_secs_f32()
                    ),
                    palette::AMBER_BRIGHT,
                );
                ui.ctx().request_repaint();
            } else if let Some(result) = page.troubleshoot.result {
                line(ui, &result.said(), palette::AMBER_BRIGHT);
            }
            ui.add_space(8.0);
            note(ui, "What is known");
            line(ui, diagnosis.reason.known(), palette::TEXT);
            ui.add_space(8.0);
            note(ui, "What to try");
            for (index, advice) in diagnosis.advice(true).iter().enumerate() {
                line(ui, &format!("{}. {advice}", index + 1), palette::TEXT);
            }
            if !diagnosis.retry_may_help() {
                ui.add_space(4.0);
                note(
                    ui,
                    "Retrying without changing that will get the same answer.",
                );
            }
            ui.add_space(8.0);
            if checkable {
                note(
                    ui,
                    "CHECK AGAIN asks the selected game's address once, for up to 4 seconds. No seat is requested and nothing else is contacted.",
                );
            }
            note(
                ui,
                "COPY SUMMARY copies this build, the step, the time and the advice. It leaves out addresses, names, passwords and keys, and goes nowhere unless you paste it.",
            );
        });
}

/// Why the last join failed: the notice the command line shows in a
/// window of its own (`net_notice`, the gaps' group 3a), on the page.
fn refusal_box(ui: &mut Ui, refusal: &crate::net_notice::Notice) {
    egui::Frame::new()
        .fill(ink(palette::DANGER, 0.10))
        .stroke(egui::Stroke::new(1.0, ink(palette::DANGER, 0.55)))
        .inner_margin(egui::Margin::symmetric(20, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let title = tracked(
                ui.painter(),
                &refusal.title.to_uppercase(),
                16.0,
                0.10,
                true,
            );
            let (rect, _) = ui.allocate_exact_size(title.size(), egui::Sense::hover());
            ui.painter()
                .galley(rect.min, title, colour(palette::AMBER_BRIGHT));
            ui.add_space(6.0);
            for line in &refusal.lines {
                ui.label(
                    RichText::new(line)
                        .font(ui::font_id(&type_ramp::BODY))
                        .color(colour(palette::TEXT)),
                );
            }
            // The step that failed, as the standalone notice says it.
            if let Some(step) = refusal.step_line() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(step)
                        .font(ui::font_id(&type_ramp::LIST_SUB))
                        .color(colour(palette::TEXT_MUTED)),
                );
            }
        });
}

/// The Mech asked for, between arrows that step through the offered list
/// (or left and right while the row has the focus): the resolution row's
/// control, over a list.
fn mech_row(ui: &mut Ui, mechs: &[Offered], value: usize) -> Option<usize> {
    let touch = ui::touch::kit::fitted(ui.ctx());
    let height = if touch { 48. } else { ROW_HEIGHT };
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let response = ui::follow_focus(response);
    let figure = mechs
        .get(value)
        .map_or_else(String::new, |m| m.label.clone());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &figure));
    claim_focus(ui, &response);
    let lit = lit(ui, &response);
    let step =
        |by: isize| -> Option<usize> { value.checked_add_signed(by).filter(|&i| i < mechs.len()) };
    let mut next = None;
    if response.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
        });
        let (left, right) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
            )
        });
        if left {
            next = step(-1);
        } else if right {
            next = step(1);
        }
    }
    let painter = ui.painter();
    paint_glass(painter, rect, lit, palette::AMBER_DIM);
    let count = painter.layout_no_wrap(
        format!("{} of {}", value + 1, mechs.len()),
        ui::font_id(&type_ramp::LIST_SUB),
        colour(palette::TEXT_MUTED),
    );
    let cy = rect.center().y;
    painter.galley(
        egui::pos2(rect.left() + 24.0, cy - count.size().y * 0.5),
        count,
        colour(palette::TEXT_MUTED),
    );
    let figure = tracked(painter, &figure.to_uppercase(), 18.0, 0.06, true);
    let right = rect.right() - 24.0;
    let figure_x = right - if touch { 48. } else { 30.0 } - figure.size().x;
    painter.galley(
        egui::pos2(figure_x, cy - figure.size().y * 0.5),
        figure,
        mix(palette::AMBER, palette::AMBER_BRIGHT, lit, 1.0),
    );
    let arrow = |ui: &Ui, x: f32, towards: f32, id: &str, enabled: bool| -> bool {
        let area = egui::Rect::from_center_size(
            egui::pos2(x, cy),
            egui::vec2(
                if touch { 48. } else { 26.0 },
                if touch { 48. } else { ROW_HEIGHT - 8.0 },
            ),
        );
        let response = ui.interact(area, ui.id().with(("mech", id)), egui::Sense::click());
        let hot = response.hovered() && enabled;
        let fill = if !enabled {
            ink(palette::TEXT_MUTED, 0.35)
        } else if hot {
            colour(palette::AMBER_BRIGHT)
        } else {
            colour(palette::AMBER_DIM)
        };
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(x - 5.0 * towards, cy - 7.0),
                egui::pos2(x - 5.0 * towards, cy + 7.0),
                egui::pos2(x + 5.0 * towards, cy),
            ],
            fill,
            egui::Stroke::NONE,
        ));
        enabled && response.clicked()
    };
    let lower = step(-1);
    let higher = step(1);
    if arrow(
        ui,
        figure_x - if touch { 24. } else { 18.0 },
        -1.0,
        "lower",
        lower.is_some(),
    ) {
        next = lower;
    }
    if arrow(
        ui,
        right - if touch { 24. } else { 12.0 },
        1.0,
        "higher",
        higher.is_some(),
    ) {
        next = higher;
    }
    ui.add_space(4.0);
    next.filter(|&v| v != value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pad_bindings::MenuNav;

    /// The page drawn as the title draws it, the body in a scroll area;
    /// the focused control's rectangle after, in points.
    fn frame(host: &mut crate::ui::UiHost) -> Option<egui::Rect> {
        let mut rect = None;
        for _ in 0..2 {
            let _ = host.run((1280, 800), |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("test-page")
                        .show(ui, |ui| multiplayer(ui, Part::Body, None));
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

    fn is_row(rect: egui::Rect) -> bool {
        rect.width() > 400.0 && rect.height() >= 60.0
    }

    fn is_star(rect: egui::Rect) -> bool {
        (rect.width() - 44.0).abs() < 1.0 && (rect.height() - 44.0).abs() < 1.0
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
            egui::CentralPanel::default().show(context, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("test-page")
                    .show(ui, |ui| multiplayer(ui, Part::Body, None));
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
    /// redacted summary; RETRY starts the same join; BACK puts the notice
    /// away with the address still typed.
    #[test]
    fn the_troubleshooter_is_worked_from_the_page() {
        let size = (1280, 1800);
        failed_page();
        let mut host = crate::ui::UiHost::new();
        let seen = settled(&mut host, size);
        assert!(
            seen.says("COULD NOT REACH THE SERVER"),
            "{:?}",
            seen.words()
        );
        assert!(seen.says("Failed while: reaching the server [connecting/no-reply]"));
        assert!(!seen.says("What is known"), "the panel waits to be asked");
        let (retry, back) = (seen.button("RETRY"), seen.button("BACK"));
        assert!(!retry.intersects(back));

        let seen = press(&mut host, size, seen.button("TROUBLESHOOT").center());
        for said in [
            "Step that failed",
            "Reaching the server",
            "What is known",
            "What to try",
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
        let seen = press(&mut host, size, seen.button("BACK").center());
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
        let size = (1280, 1800);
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
        assert!(seen.says("BACK") && seen.says("RETRY"));
        assert!(!seen.says("TROUBLESHOOT") && !seen.says("What is known"));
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
            "BACK",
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
            let back = seen.button("BACK");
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
}
