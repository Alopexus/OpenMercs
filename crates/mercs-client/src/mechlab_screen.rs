use super::*;
use mercs_campaign::lab::ArmourSide;
use mercs_shell::shell::{LabCategory, LabInventoryLine, MechLabView, StockFilter};

#[derive(Clone, Copy)]
enum LabDrag {
    Stock(usize),
    Installed { section: usize, slot: usize },
}

fn category_colour(category: LabCategory) -> theme::Colour {
    match category {
        LabCategory::Energy => palette::ENERGY,
        LabCategory::Ballistic => palette::BALLISTIC,
        LabCategory::Missile => palette::MISSILE,
        LabCategory::Equipment => palette::EQUIPMENT,
    }
}

fn dragged_stock<'a>(
    context: &egui::Context,
    view: &'a MechLabView,
) -> Option<&'a LabInventoryLine> {
    match *egui::DragAndDrop::payload::<LabDrag>(context)? {
        LabDrag::Stock(index) => view.inventory.iter().find(|i| i.index == index),
        LabDrag::Installed { .. } => None,
    }
}

/// **Two clicks on one thing are one press** of its own action: a row of
/// the inventory fits, a fitted part comes off. `clicked` is this pass's
/// click on `what`; the answer is whether it is the second within
/// [`TWO_CLICKS`] of the first. The toolkit's own double click counts any
/// two clicks near in time, so one on FIT and one on the row that moved up
/// under the pointer would be a pair.
pub(super) fn twice(context: &egui::Context, what: egui::Id, clicked: bool) -> bool {
    if !clicked {
        return false;
    }
    let now = context.input(|i| i.time);
    let key = egui::Id::new("lab-first-click");
    context.data_mut(|d| {
        let pair = d
            .get_temp::<(egui::Id, f64)>(key)
            .is_some_and(|(first, at)| first == what && now - at <= TWO_CLICKS);
        if pair {
            d.remove::<(egui::Id, f64)>(key);
        } else {
            d.insert_temp(key, (what, now));
        }
        pair
    })
}

/// The longest between two clicks that are a pair, in seconds: Windows' own
/// default, and slow enough for a finger.
const TWO_CLICKS: f64 = 0.5;

/// **A surface that takes the clicks behind what it holds**: laid down
/// before `add`'s widgets, so each button on it keeps its own (a frame that
/// interacts after its children covers them). The pointer's alone: no stop
/// for the focus, and a drag goes to the list it lies in.
fn pressable<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    ui.scope_builder(egui::UiBuilder::new().sense(egui::Sense::CLICK), |ui| {
        // A label whose text can be marked takes the press.
        ui.style_mut().interaction.selectable_labels = false;
        add(ui)
    })
}

/// **What a drag takes up, and what a click presses**: the toolkit's drag
/// source, which starts its drag as the button goes down and hears no click.
/// Here the drag starts once the pointer moves, so a press leaves the words
/// where they are. The answer's focus is the source's own stop, which the
/// pad passes over as before; its clicks are the pointer's.
fn drag_source(
    ui: &mut Ui,
    id: egui::Id,
    payload: LabDrag,
    contents: impl FnOnce(&mut Ui),
) -> egui::Response {
    if ui.ctx().is_being_dragged(id) {
        return ui.dnd_drag_source(id, payload, contents).response;
    }
    let drawn = ui.scope(contents).response.rect;
    let stop = ui.interact(drawn, id.with("stop"), egui::Sense::drag());
    let hand = ui
        .interact(drawn, id, ui::POINTER_ONLY)
        .on_hover_cursor(egui::CursorIcon::Grab);
    stop | hand
}

/// **A fitted part's name with its technology under it**, in the words of
/// the inventory's rows, so the mark takes nothing from the name's width; a
/// part without one is [`equipment_label`]'s. A narrow cell says `IS`.
///
/// A damaged part says so in its place, in the red of the inventory's damaged
/// rows, the technology after it (ADR 0336).
fn part_label(
    ui: &mut Ui,
    title: &str,
    tint: theme::Colour,
    technology: Option<&str>,
    damaged: bool,
) {
    let told = damaged.then(|| damaged_words(technology.map(short_technology)));
    let Some(technology) = told.as_deref().or(technology) else {
        equipment_label(ui, title, tint);
        return;
    };
    equipment_stripe(ui, tint);
    let (place, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), PART_LINES),
        egui::Sense::hover(),
    );
    let mut name = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(place)
            .layout(Layout::top_down(Align::Min)),
    );
    equipment_name(&mut name, title);
    let ink = colour(if damaged {
        palette::MONEY_NEG
    } else {
        palette::TEXT_MUTED
    });
    let line = |words: &str| {
        ui.painter()
            .layout_no_wrap(words.to_owned(), ui::font_id(&type_ramp::LIST_SUB), ink)
    };
    let mut mark = line(technology);
    if mark.size().x > place.width() {
        mark = line(if damaged {
            "Damaged"
        } else {
            short_technology(technology)
        });
    }
    let at = egui::pos2(place.left(), place.bottom() - mark.size().y);
    ui.painter().galley(at, mark, ink);
}

/// What a damaged part's second line says: `Damaged · IS`.
pub(super) fn damaged_words(technology: Option<&str>) -> String {
    technology.map_or_else(
        || "Damaged".to_owned(),
        |technology| format!("Damaged · {technology}"),
    )
}

/// A technology's words where they have no room, as the Hangar's loadout
/// writes them: `IS` for `Inner Sphere`.
pub(super) fn short_technology(technology: &str) -> &str {
    if technology == "Inner Sphere" {
        "IS"
    } else {
        technology
    }
}

/// The height of a part's name and its technology in a slot.
const PART_LINES: f32 = 34.0;

fn equipment_label(ui: &mut Ui, title: &str, tint: theme::Colour) {
    equipment_stripe(ui, tint);
    equipment_name(ui, title);
}

fn equipment_stripe(ui: &mut Ui, tint: theme::Colour) {
    let (stripe, _) = ui.allocate_exact_size(egui::vec2(4.0, 28.0), egui::Sense::hover());
    ui.painter().rect_filled(stripe, 1.0, colour(tint));
}

fn equipment_name(ui: &mut Ui, title: &str) {
    let font = ui::font_id(&type_ramp::BODY_SMALL);
    let response = ui.add(
        egui::Label::new(
            RichText::new(title)
                .font(font.clone())
                .color(colour(palette::TEXT)),
        )
        .truncate(),
    );
    if ui::was_cut(ui, &response, title, font) {
        ui::explain_on_focus(ui, &response, title);
    }
    response.on_hover_text(title);
}

/// **The count of a row's copies** as the store writes it, `× 4`; nothing
/// for a single one.
pub(super) fn copies_words(quantity: usize) -> Option<String> {
    (quantity > 1).then(|| format!("× {quantity}"))
}

/// **An inventory row's name and its count of copies**, the name cut to
/// leave the count whole.
fn stock_label(ui: &mut Ui, item: &LabInventoryLine, count: Option<&str>) {
    let tint = category_colour(item.category);
    let Some(count) = count else {
        equipment_label(ui, &item.label, tint);
        return;
    };
    label_beside(
        ui,
        &item.label,
        tint,
        count,
        &type_ramp::BODY_SMALL,
        palette::TEXT,
    );
}

/// A part's name and, beside it, `words` in full: the name is cut to leave
/// them their room.
fn label_beside(
    ui: &mut Ui,
    title: &str,
    tint: theme::Colour,
    words: &str,
    style: &theme::TypeStyle,
    ink: theme::Colour,
) {
    let (font, ink) = (ui::font_id(style), colour(ink));
    let wide = ui
        .painter()
        .layout_no_wrap(words.to_owned(), font.clone(), ink)
        .size()
        .x;
    let gap = ui.spacing().item_spacing.x;
    let room = (ui.available_width() - wide - gap).max(0.0);
    ui.scope(|ui| {
        ui.set_max_width(room);
        equipment_label(ui, title, tint);
    });
    ui.add(egui::Label::new(RichText::new(words).font(font).color(ink)).extend());
}

/// **The inventory's tabs**, the weapons in the lab's order and their
/// ammunition after them, with the word each frame writes.
pub(super) const STOCK_TABS: [(StockFilter, &str); 6] = [
    (StockFilter::All, "All"),
    (StockFilter::Missile, "Missiles"),
    (StockFilter::Ballistic, "Ballistics"),
    (StockFilter::Energy, "Energy"),
    (StockFilter::Ammunition, "Ammo"),
    (StockFilter::Equipment, "Equipment"),
];

/// The tab's ink, its items' own: none for ALL and AMMO, which hold every
/// weapon's.
pub(super) fn tab_category(filter: StockFilter) -> Option<LabCategory> {
    match filter {
        StockFilter::Missile => Some(LabCategory::Missile),
        StockFilter::Ballistic => Some(LabCategory::Ballistic),
        StockFilter::Energy => Some(LabCategory::Energy),
        StockFilter::Equipment => Some(LabCategory::Equipment),
        StockFilter::All | StockFilter::Ammunition | StockFilter::Damaged => None,
    }
}

/// **The inventory's rows under a tab and a search** (`search` in lower
/// case), desktop and touch.
pub(super) fn stock_shown<'a>(
    view: &'a MechLabView,
    filter: StockFilter,
    search: &'a str,
) -> impl Iterator<Item = &'a LabInventoryLine> {
    view.inventory.iter().filter(move |item| {
        filter.lists(item.category, item.ammunition, item.damaged)
            && item.label.to_lowercase().contains(search)
    })
}

fn drop_into_section(
    response: &egui::Response,
    shell: &mut Shell,
    view: &MechLabView,
    section: usize,
) {
    let Some(item) = dragged_stock(&response.ctx, view) else {
        return;
    };
    let refusal = item.section_refusals[section];
    let tint = if refusal.is_some() {
        palette::MONEY_NEG
    } else {
        category_colour(item.category)
    };
    response.ctx.layer_painter(response.layer_id).rect_stroke(
        response.rect,
        3.0,
        egui::Stroke::new(
            if response.contains_pointer() {
                2.0
            } else {
                1.0
            },
            colour(tint),
        ),
        egui::StrokeKind::Inside,
    );
    if response.contains_pointer() {
        response.clone().on_hover_text_at_pointer(
            refusal.unwrap_or("Release to fit into this section's available criticals."),
        );
    }
    if response.dnd_release_payload::<LabDrag>().is_some() {
        // The real transaction rechecks every rule, including invalid drops.
        shell.lab_place(item.index, section);
    }
}

/// The selected section's slots; answers the `−` of its first part that
/// comes off, the right column's start for the pad (ADR 0302).
fn critical_grid(ui: &mut Ui, shell: &mut Shell, view: &MechLabView) -> Option<egui::Id> {
    let section = view.sections.get(view.selected_section)?;
    let active: Vec<_> = section.criticals.iter().filter(|c| c.active).collect();
    let free = active.iter().filter(|c| c.code == 0).count();
    // Ferro-fibrous and endo steel slots make way (item 62 in a design's
    // lab, ADR 0295 in a career's).
    let reserved = active.iter().filter(|c| c.reserved).count();
    ui.horizontal(|ui| {
        section_label(ui, "Critical slots");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if reserved > 0 {
                muted(
                    ui,
                    &format!("{free} / {} free · {reserved} reserved", active.len()),
                );
            } else {
                muted(ui, &format!("{free} / {} free", active.len()));
            }
        });
    });
    if let Some(refit) = view.distribution {
        label(
            ui,
            &type_ramp::BODY_SMALL,
            palette::AMBER_BRIGHT,
            &format!(
                "{} · {} of {} left",
                refit.name(),
                refit.remaining,
                refit.total
            ),
        );
        if step(ui, "ASSIGN ONE HERE", view.assignment_refusal) {
            shell.lab_assign_refit(section.index);
        }
        if let Some(reason) = view.assignment_refusal {
            muted(ui, reason);
        }
    } else if reserved > 0 {
        // One line, so that the panel under the slots keeps its last row in
        // sight: each reserved slot says for itself that it moves, and this
        // names the control that removes them, by its words.
        muted(
            ui,
            if view.sink_switch {
                "Drop to fit · TO STANDARD removes the reserved slots"
            } else {
                "Drop to fit · RETURN KIT removes the reserved slots"
            },
        );
    } else {
        muted(ui, "Drop to fit · highlighted slots fill first");
    }
    ui.add_space(4.0);
    let width = (ui.available_width() - 6.0) / 2.0;
    let minus_width = {
        let font = egui::TextStyle::Button.resolve(ui.style());
        let glyph = ui.fonts(|f| {
            f.layout_no_wrap("−".to_owned(), font, egui::Color32::WHITE)
                .size()
                .x
        });
        (glyph + 2.0 * ui.spacing().button_padding.x).max(28.0)
    };
    let dragged = dragged_stock(ui.ctx(), view);
    let mut first_off = None;
    egui::Grid::new("critical-grid")
        .num_columns(2)
        .spacing(egui::vec2(6.0, 6.0))
        .show(ui, |ui| {
            // The fitted parts' places, for the ring kept after A (ADR 0302).
            let mut fitted = 0;
            let first_off = &mut first_off;
            for (i, critical) in active.iter().enumerate() {
                let target = dragged.is_some_and(|item| {
                    item.destinations.contains(&(section.index, critical.slot))
                });
                let tint = if target {
                    category_colour(dragged.unwrap().category)
                } else if critical.reserved {
                    palette::TEXT_MUTED
                } else {
                    category_colour(critical.category)
                };
                // A reserved slot reads as its kind, dimmed, and says it moves.
                // A cell is narrow: "Ferro-fibrous · moves" keeps the mark.
                let title = if critical.reserved {
                    format!("{} · moves", critical.label.trim_end_matches(" armour"))
                } else {
                    critical.label.clone()
                };
                let mut pressed = false;
                let cell = pressable(ui, |ui| egui::Frame::new()
                    .inner_margin(6)
                    .fill(if target {
                        colour(tint).gamma_multiply(0.18)
                    } else if critical.reserved {
                        colour(palette::ROW).gamma_multiply(0.5)
                    } else {
                        colour(palette::ROW)
                    })
                    .stroke(egui::Stroke::new(
                        1.0,
                        colour(if target { tint } else { palette::STROKE_GLASS }),
                    ))
                    .show(ui, |ui| {
                        ui.set_width(width - 14.0);
                        ui.set_height(theme::mechlab::CRITICAL_CELL_HEIGHT - 14.0);
                        ui.horizontal(|ui| {
                            // What the part's button leaves of the cell, so
                            // the cell, and the card with it, keep their width.
                            let source_width = (width - 22.0 - minus_width).max(60.0);
                            let contents = |ui: &mut Ui| {
                                ui.set_width(source_width);
                                ui.horizontal(|ui| {
                                    label(
                                        ui,
                                        &type_ramp::FOOTNOTE,
                                        palette::TEXT_MUTED,
                                        &format!("{:02}", critical.slot + 1),
                                    );
                                    part_label(
                                        ui,
                                        &title,
                                        tint,
                                        critical.technology,
                                        critical.damaged,
                                    );
                                });
                            };
                            let source = if critical.code != 0 && critical.remove_refusal.is_none()
                            {
                                Some(
                                    drag_source(ui,
                                        egui::Id::new((
                                            "lab-installed",
                                            section.index,
                                            critical.slot,
                                        )),
                                        LabDrag::Installed {
                                            section: section.index,
                                            slot: critical.slot,
                                        },
                                        contents,
                                    )
                                    .on_hover_text("Double-click, or drag to the inventory, to remove this item."),
                                )
                            } else {
                                contents(ui);
                                None
                            };
                            pressed = source.as_ref().is_some_and(egui::Response::clicked);
                            if critical.code != 0 {
                                let minus = step_response(ui, "−", critical.remove_refusal);
                                let part = Ringed::Fitted(section.index, critical.slot);
                                if minus.clicked() {
                                    remove_part(shell, section.index, critical.slot);
                                    // The pad's A keeps the ring on the
                                    // parts, as X does (ADR 0302).
                                    if minus.has_focus() {
                                        ring_after(ui.ctx(), part, fitted, true);
                                    }
                                }
                                // X on the part strips it as its `−` does
                                // (ADR 0302).
                                let stand = if critical.remove_refusal.is_some() {
                                    minus.id.with("explained")
                                } else {
                                    minus.id
                                };
                                let mut stops = vec![stand, minus.id];
                                stops.extend(source.map(|s| s.id));
                                ringed(ui.ctx(), &stops, part);
                                if ui
                                    .ctx()
                                    .memory(egui::Memory::focused)
                                    .is_some_and(|f| stops.contains(&f))
                                {
                                    crate::pad_badges::lab_badge(
                                        ui.painter(),
                                        minus.rect,
                                        crate::pad::PadButton::West,
                                    );
                                }
                                fitted += 1;
                                if critical.remove_refusal.is_none() && first_off.is_none() {
                                    *first_off = Some(minus.id);
                                }
                            }
                        });
                    }));
                let frame = cell.inner;
                // Two clicks take off the part the slot belongs to, all its
                // slots with it; a fixed or a reserved one stays and the bar
                // says why.
                let part = egui::Id::new(("lab-slot", section.index, critical.slot, critical.code));
                if critical.code != 0
                    && twice(ui.ctx(), part, pressed || cell.response.clicked())
                {
                    take_off(shell, section.index, critical);
                }
                if critical.changed {
                    ui.painter().circle_filled(
                        frame.response.rect.right_top() + egui::vec2(-4.0, 4.0),
                        2.0,
                        colour(palette::AMBER_BRIGHT),
                    );
                }
                #[cfg(test)]
                ui.ctx().data_mut(|d| {
                    d.insert_temp(
                        egui::Id::new(("lab-slot-rect", section.index, critical.slot)),
                        frame.response.rect,
                    )
                });
                if critical.code == 0 || critical.reserved {
                    drop_into_section(&frame.response, shell, view, section.index);
                }
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    // Why a part here cannot come out, by the parts it names, as the touch
    // lab says it: a dark "−" and a part that will not drag are never left
    // to a hover.
    let mut refused: Vec<(&str, Vec<&str>)> = Vec::new();
    for critical in active.iter().filter(|c| c.code != 0 && !c.reserved) {
        // The whole lab shut is the Whole Mech panel's to say, and the bar's.
        if let Some(why) = critical
            .remove_refusal
            .filter(|why| Some(*why) != view.edit_refusal)
        {
            match refused.iter_mut().find(|(w, _)| *w == why) {
                Some((_, names)) => {
                    if !names.contains(&critical.label.as_str()) {
                        names.push(&critical.label);
                    }
                }
                None => refused.push((why, vec![&critical.label])),
            }
        }
    }
    for (why, names) in refused {
        label(
            ui,
            &type_ramp::FOOTNOTE,
            palette::TEXT_MUTED,
            &format!("{}: {why}", names.join(", ")),
        );
    }
    first_off
}

/// **Two clicks on a fitted part** (a touch slot's two taps): it comes off
/// as its `−` takes it off, and one that stays says why in the notice, which
/// a dark `−` leaves to a hover.
pub(super) fn take_off(
    shell: &mut Shell,
    section: usize,
    part: &mercs_shell::shell::CriticalLine,
) -> Effect {
    match part.remove_refusal {
        Some(why) => {
            shell.notice = Some(why.to_owned());
            Effect::None
        }
        None => remove_part(shell, section, part.slot),
    }
}

/// **A fitted part taken off, and a line in the log when the lab refuses
/// it** (tester feedback, 19 December 2026: Clan Mechs whose parts would
/// not come off in one run of the game, and did after a restart). The line
/// names the Mech, its technology, the slot and the lab's reason, so the
/// next report of it says which rule spoke.
pub(super) fn remove_part(shell: &mut Shell, section: usize, slot: usize) -> Effect {
    let before = shell.lab_edits().len();
    let effect = shell.lab_remove(section, slot);
    if shell.lab_edits().len() == before {
        let (mech, technology, code) = shell.lab_bench().map_or_else(
            || (String::from("no Mech"), "", None),
            |m| {
                (
                    m.designation.clone(),
                    if m.technology_base == 0 {
                        "Clan"
                    } else {
                        "Inner Sphere"
                    },
                    m.config
                        .pieces
                        .get(section)
                        .and_then(|p| p.critical_slots.get(slot).copied()),
                )
            },
        );
        eprintln!(
            "mechlab: removal refused: {mech} ({technology}), section {section} slot {slot}, code {code:?}: {}",
            shell.notice.as_deref().unwrap_or("no reason given")
        );
    }
    effect
}

fn lab_panel(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) -> egui::Response {
    let width = ui.available_width();
    let pad = if width <= 200.0 {
        theme::frame::PANEL_PADDING_NARROW
    } else {
        theme::frame::PANEL_PADDING
    };
    egui::Frame::new()
        .fill(colour(palette::PANEL_GLASS))
        .stroke(egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)))
        .inner_margin(pad)
        .show(ui, |ui| {
            ui.set_min_width((width - 2.0 * pad - 2.0).max(0.0));
            ui.set_max_width((width - 2.0 * pad - 2.0).max(0.0));
            ui.spacing_mut().item_spacing.y = 6.0;
            if title == "MechLab" {
                ui.set_min_height(880.0 - 2.0 * pad - 2.0);
            }
            if !title.is_empty() {
                panel_title(ui, title);
                ui.add_space(8.0);
            }
            add(ui);
        })
        .response
}

/// A card of the right column, where a test finds it.
#[cfg(test)]
fn right_card(ui: &Ui, name: &str, rect: egui::Rect) {
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new(("lab-right-card", name)), rect));
}

fn region(context: &egui::Context, id: &str, x: f32, width: f32, add: impl FnOnce(&mut Ui)) {
    let scale = context.screen_rect().width() / 1920.0;
    egui::Area::new(egui::Id::new(id))
        .fade_in(false)
        .fixed_pos(egui::pos2(x * scale, 96.0))
        .constrain(false)
        .sense(ui::POINTER_ONLY)
        .show(context, |ui| {
            ui.set_width(width * scale);
            ui.set_max_width(width * scale);
            ui.set_max_height(880.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
}

/// **The Mech's paint** (ADR 0043): its camouflage scheme, its unit number
/// and its windscreen's coating, for when it is drawn remade. Cosmetic and
/// free, so a change applies at once and is not part of the refit.
///
/// Two rows, as the lab's other steppers are laid out: the scheme on the
/// first, the number and the coating side by side on the second, each `<`
/// and `>` about a field showing the value (the scheme with its colours, the
/// coating with its tint), the two rows' right edges aligned. A value left at
/// its default (the company's scheme, the roster slot's number, the default
/// coating) is shown muted. RESET, beside the heading, forgets every choice;
/// it is greyed while there is none, so the rows never move.
fn paint(ui: &mut Ui, shell: &mut Shell, identity: mercs_campaign::career::Identity, chassis: &str) {
    use mercs_campaign::livery::{COMPANY_SCHEME, Livery, NUMBER_MAX};
    let Some((chosen, (_, number))) = shell.livery(identity) else {
        return;
    };
    let mut wanted = chosen.clone();
    // The second row's right edge, as it was last drawn: the heading's RESET
    // and the scheme's field reach to it, so everything ends together
    // whatever the buttons' width comes to.
    let edge_id = egui::Id::new("lab-paint-edge");
    let edge = ui.data(|d| d.get_temp::<f32>(edge_id));
    let heading = edge.map_or(ui.available_width(), |edge| edge - ui.cursor().left());
    ui.allocate_ui_with_layout(
        egui::vec2(heading, 0.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            section_label(ui, "Paint");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if glass_enabled(ui, "RESET", !chosen.is_default()) {
                    wanted = Livery::default();
                }
            });
        },
    );
    ui.add_space(6.0);
    let schemes: Vec<Option<String>> = std::iter::once(None)
        .chain(crate::remake::scheme_names().into_iter().map(Some))
        .collect();
    let scheme_at = schemes.iter().position(|c| *c == chosen.scheme).unwrap_or(0);
    let scheme = chosen.scheme.clone().unwrap_or_else(|| COMPANY_SCHEME.to_owned());
    let visors = crate::remake::visor_names();
    let default_visor = crate::remake::default_visor_for(chassis);
    let visor = chosen.visor.clone().unwrap_or_else(|| default_visor.clone());
    let visor_at = visors.iter().position(|v| *v == visor).unwrap_or(0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = PAINT_GAP;
        paint_label(ui, "SCHEME", PAINT_LABEL);
        let swatch = crate::remake::scheme_swatch(&scheme);
        let field = edge.map_or(Field::Wide(PAINT_SCHEME), Field::Reach);
        if let Some(by) = chooser(ui, field, &swatch, &scheme, chosen.scheme.is_none(), [None, None]) {
            let next = (scheme_at + schemes.len()).wrapping_add_signed(by) % schemes.len();
            wanted.scheme = schemes[next].clone();
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = PAINT_GAP;
        paint_label(ui, "NUMBER", PAINT_LABEL);
        let refusals = [
            (number == 0).then_some("The number is already 00."),
            (number >= NUMBER_MAX).then_some("Two digits go no higher."),
        ];
        let text = format!("{number:02}");
        if let Some(by) = chooser(ui, Field::Wide(PAINT_NUMBER), &[], &text, chosen.number.is_none(), refusals) {
            wanted.number = Some(number.saturating_add_signed(by as i8));
        }
        if !visors.is_empty() {
            ui.add_space(PAINT_PAIR_GAP);
            paint_label(ui, "VISOR", PAINT_VISOR_LABEL);
            let tint = crate::remake::visor_tint(&visor);
            if let Some(by) = chooser(ui, Field::Wide(PAINT_VISOR), &[tint], &visor, chosen.visor.is_none(), [None, None]) {
                let next = (visor_at + visors.len()).wrapping_add_signed(by) % visors.len();
                let name = visors[next].clone();
                wanted.visor = (name != default_visor).then_some(name);
            }
        }
        let right = ui.min_rect().right();
        if edge != Some(right) {
            ui.data_mut(|d| d.insert_temp(edge_id, right));
            ui.ctx().request_repaint();
        }
    });
    if wanted != chosen {
        shell.set_livery(identity, wanted);
    }
}

/// **One of the paint's three choices**, for the touch lab's PAINT step
/// (ADR 0287), which steps them one at a time as the desktop's `<` and `>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PaintRow {
    Scheme,
    Number,
    Visor,
}

/// **What the touch lab's PAINT step shows** (a context key,
/// [`TOUCH_PAINT`]), as the desktop's block does: each row's value, whether
/// it is the default (shown muted), and whether it steps down and up.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TouchPaint {
    pub(crate) rows: Vec<(PaintRow, String, bool, [bool; 2])>,
}

/// The context key the touch lab reads its PAINT step from; absent where
/// the lab draws no paint.
pub(crate) const TOUCH_PAINT: &str = "touch-lab-paint";

/// The lab's Mech's identity and its chassis's package name, where the
/// desktop draws its PAINT: the remade Mechs drawn and a Mech the shell
/// can paint.
fn paintable(
    shell: &Shell,
    archive: &Archive,
) -> Option<(mercs_campaign::career::Identity, String)> {
    if !crate::remake::enabled() {
        return None;
    }
    let view = shell.mechlab_view(archive);
    let mech = view.focus.as_ref()?;
    let identity = mech.identity?;
    shell.livery(identity)?;
    Some((
        identity,
        super::super::chassis_of(archive.bytes(), &mech.chassis_key, &mech.designation),
    ))
}

/// **The touch lab's PAINT rows** for the lab's Mech, by the desktop's
/// rules ([`paint`]): `None` where the desktop draws no PAINT.
pub(crate) fn touch_paint(shell: &Shell, archive: &Archive) -> Option<TouchPaint> {
    use mercs_campaign::livery::{COMPANY_SCHEME, NUMBER_MAX};
    let (identity, chassis) = paintable(shell, archive)?;
    let (chosen, (_, number)) = shell.livery(identity)?;
    let visors = crate::remake::visor_names();
    let mut rows = vec![
        (
            PaintRow::Scheme,
            chosen
                .scheme
                .clone()
                .unwrap_or_else(|| COMPANY_SCHEME.to_owned()),
            chosen.scheme.is_none(),
            [true, true],
        ),
        (
            PaintRow::Number,
            format!("{number:02}"),
            chosen.number.is_none(),
            [number > 0, number < NUMBER_MAX],
        ),
    ];
    if !visors.is_empty() {
        let default_visor = crate::remake::default_visor_for(&chassis);
        rows.push((
            PaintRow::Visor,
            chosen.visor.clone().unwrap_or(default_visor),
            chosen.visor.is_none(),
            [true, true],
        ));
    }
    Some(TouchPaint { rows })
}

/// **A paint row stepped by `by`** (the touch lab's PAINT), as the
/// desktop's `<` and `>` step it: the schemes in a ring from the company's,
/// the number within two digits, the coatings in a ring, the chassis's own
/// coating chosen back as its default.
pub(crate) fn step_paint(shell: &mut Shell, archive: &Archive, row: PaintRow, by: i8) -> Effect {
    use mercs_campaign::livery::NUMBER_MAX;
    let Some((identity, chassis)) = paintable(shell, archive) else {
        return Effect::None;
    };
    let Some((chosen, (_, number))) = shell.livery(identity) else {
        return Effect::None;
    };
    let mut wanted = chosen.clone();
    let ring = |len: usize, at: usize| (at + len).wrapping_add_signed(isize::from(by)) % len;
    match row {
        PaintRow::Scheme => {
            let schemes: Vec<Option<String>> = std::iter::once(None)
                .chain(crate::remake::scheme_names().into_iter().map(Some))
                .collect();
            let at = schemes
                .iter()
                .position(|c| *c == chosen.scheme)
                .unwrap_or(0);
            wanted.scheme = schemes[ring(schemes.len(), at)].clone();
        }
        PaintRow::Number => {
            let next = number.saturating_add_signed(by);
            if next == number || next > NUMBER_MAX {
                return Effect::None;
            }
            wanted.number = Some(next);
        }
        PaintRow::Visor => {
            let visors = crate::remake::visor_names();
            if visors.is_empty() {
                return Effect::None;
            }
            let default_visor = crate::remake::default_visor_for(&chassis);
            let visor = chosen
                .visor
                .clone()
                .unwrap_or_else(|| default_visor.clone());
            let at = visors.iter().position(|v| *v == visor).unwrap_or(0);
            let name = visors[ring(visors.len(), at)].clone();
            wanted.visor = (name != default_visor).then_some(name);
        }
    }
    if wanted == chosen {
        return Effect::None;
    }
    shell.set_livery(identity, wanted)
}

/// The paint rows' measures: the label column, the number's field, the
/// coating's label and field, a stepper button's least size, the space
/// between items and the extra space between the number and the coating.
/// The scheme's field reaches to where the second row ends; PAINT_SCHEME is
/// its width on the first frame, before that is known.
const PAINT_LABEL: f32 = 64.0;
const PAINT_NUMBER: f32 = 48.0;
const PAINT_VISOR_LABEL: f32 = 46.0;
const PAINT_VISOR: f32 = 124.0;
const PAINT_SCHEME: f32 = 300.0;
const PAINT_STEP: f32 = 28.0;
const PAINT_GAP: f32 = 6.0;
const PAINT_PAIR_GAP: f32 = 12.0;

/// How wide a paint field is: a width, or as far as an edge, less the `>`
/// button after it.
#[derive(Clone, Copy)]
enum Field {
    Wide(f32),
    Reach(f32),
}

/// A paint row's label, in a column of `width`.
fn paint_label(ui: &mut Ui, text: &str, width: f32) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, PAINT_STEP),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            muted(ui, text);
        },
    );
}

/// **One paint control**: `<`, the value in a field of `width` with its
/// swatch, `>`. The value is muted while it is the default. `-1` or `1` when
/// stepped; each step may be refused, with the reason.
fn chooser(
    ui: &mut Ui,
    width: Field,
    swatch: &[[u8; 3]],
    text: &str,
    at_default: bool,
    refusals: [Option<&str>; 2],
) -> Option<isize> {
    let mut by = None;
    let back = step_response(ui, "<", refusals[0]);
    if back.clicked() {
        by = Some(-1);
    }
    // As tall as the buttons either side of it, and as wide as asked or as
    // reaches the edge less a button like the one before it.
    let width = match width {
        Field::Wide(width) => width,
        Field::Reach(edge) => {
            (edge - back.rect.right() - 2.0 * ui.spacing().item_spacing.x - back.rect.width()).max(PAINT_NUMBER)
        }
    };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, back.rect.height()), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, colour(palette::ROW));
    painter.rect_stroke(
        rect,
        2.0,
        egui::Stroke::new(1.0, colour(palette::STROKE_CONTROL)),
        egui::StrokeKind::Inside,
    );
    let mut x = rect.left() + 8.0;
    for c in swatch {
        let chip = egui::Rect::from_min_size(egui::pos2(x, rect.center().y - 7.0), egui::vec2(14.0, 14.0));
        painter.rect_filled(chip, 2.0, egui::Color32::from_rgb(c[0], c[1], c[2]));
        painter.rect_stroke(
            chip,
            2.0,
            egui::Stroke::new(1.0, colour(palette::STROKE_CONTROL)),
            egui::StrokeKind::Inside,
        );
        x += 17.0;
    }
    if !swatch.is_empty() {
        x += 5.0;
    }
    painter.text(
        egui::pos2(x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        ui::font_id(&type_ramp::DATA),
        colour(if at_default { palette::TEXT_MUTED } else { palette::TEXT }),
    );
    let next = step_response(ui, ">", refusals[1]);
    if next.clicked() {
        by = Some(1);
    }
    // A pad's Left and Right step the value while its focus rests on
    // either button, as on the lab's other values (`value_steps`).
    match ui::pad_value(ui.ctx(), back.id, next.id) {
        Some(-1) if refusals[0].is_none() => by = Some(-1),
        Some(1) if refusals[1].is_none() => by = Some(1),
        _ => {}
    }
    by
}

fn step(ui: &mut Ui, text: &str, refusal: Option<&str>) -> bool {
    step_response(ui, text, refusal).clicked()
}

/// [`step`]'s button itself, for a caller that sizes something beside it.
fn step_response(ui: &mut Ui, text: &str, refusal: Option<&str>) -> egui::Response {
    let response = ui.add_enabled(
        refusal.is_none(),
        egui::Button::new(text).min_size(egui::vec2(28.0, 28.0)),
    );
    if let Some(reason) = refusal {
        ui::explain_on_focus(ui, &response, reason);
        return response.on_hover_text(reason);
    }
    response
}

/// A cell of the weapon groups' grid: lit when it is the choice, dark
/// with its reason while the lab's edits are refused.
fn group_cell(ui: &mut Ui, text: &str, lit: bool, refusal: Option<&str>, hint: &str) -> bool {
    // Exactly a column wide: the kit's padding made CHAIN wider than G1, and
    // put the columns after it out of line with the rows below.
    let padding = std::mem::replace(&mut ui.spacing_mut().button_padding.x, 0.0);
    let response = ui.add_enabled(
        refusal.is_none(),
        egui::Button::new(text)
            .selected(lit)
            .min_size(egui::vec2(GROUP_CELL, GROUP_ROW)),
    );
    ui.spacing_mut().button_padding.x = padding;
    let response = ui::follow_focus(response);
    if let Some(reason) = refusal {
        ui::explain_on_focus(ui, &response, reason);
        return response.on_hover_text(reason).clicked();
    }
    response.on_hover_text(hint).clicked()
}

/// The weapon groups' grid: five cells to a row beside the row's name, each
/// as wide as a heading of two figures ("G1 \u{b7} 14").
const GROUP_CELL: f32 = 76.0;
const GROUP_ROW: f32 = 28.0;
const GROUP_GAP: f32 = 4.0;
/// The most of the weapons' rows shown before they scroll.
const GROUP_ROWS_SHOWN: f32 = 10.0;
/// The weapon groups' strip at the right column's foot, its panel's height.
const GROUPS_STRIP: f32 = 64.0;
/// The weapon groups' window, and whether it is open (a context key).
const GROUPS_WINDOW_WIDTH: f32 = 700.0;
const WEAPON_GROUPS_OPEN: &str = "lab-weapon-groups-open";
/// The Fitting costs window, open, and the pass it was last drawn.
const COST_DETAILS_OPEN: &str = "lab-cost-details";
/// DISCARD & RETURN's question, up, and the pass it was last drawn; and
/// the focus it owes its safe answer when it comes up.
const DISCARD_ASK: &str = "lab-discard-ask";
const DISCARD_FOCUS: &str = "lab-discard-focus";

/// Whether the window or question under `key` was up in the last pass.
fn up(context: &egui::Context, key: &str) -> bool {
    let pass = context.cumulative_pass_nr();
    context
        .data(|d| d.get_temp::<(bool, u64)>(egui::Id::new(key)))
        .is_some_and(|(open, drawn)| open && drawn + 1 >= pass)
}

/// **The pad's B in the desktop lab steps back before it leaves** (the
/// controller's traps): DISCARD's question answered KEEP EDITING, else
/// the Weapon groups window closed, else Fitting costs. Whether B was
/// taken.
pub(super) fn lab_back(context: &egui::Context) -> bool {
    for key in [DISCARD_ASK, WEAPON_GROUPS_OPEN, COST_DETAILS_OPEN] {
        if up(context, key) {
            let pass = context.cumulative_pass_nr();
            context.data_mut(|d| d.insert_temp(egui::Id::new(key), (false, pass)));
            context.request_repaint();
            return true;
        }
    }
    false
}

/// **What the pad's X and Y act on** (the Mechlab's buttons, ADR 0302): a
/// stop the lab drew, named for the thing it stands for. The desktop and
/// the touch lab name theirs as they draw them ([`ringed`]); the shell's pad
/// routing reads the ring's ([`ringed_at`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ringed {
    /// A section's card (or the touch grid's cell): X and Y pass it over;
    /// the ring comes back to it when nothing else is left to stand on.
    Section(usize),
    /// An inventory row, by its index in the lab's inventory: Y fits it.
    Stock(usize),
    /// A fitted part, its section and its slot: X strips it.
    Fitted(usize, usize),
}

impl Ringed {
    /// Whether `other` is of the same kind (a row, a part, a card).
    fn kin(self, other: Self) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
}

/// The stops the lab named in its last pass, in the order drawn, each with
/// its own stop first; and where the ring is to go once an edit has moved
/// the rows (a kind and a place among them).
const LAB_RINGED: &str = "lab-ringed";
const LAB_RING_AFTER: &str = "lab-ring-after";

#[derive(Clone, Debug, Default)]
struct RingedPass {
    pass: u64,
    stops: Vec<(Vec<egui::Id>, Ringed)>,
}

/// **The stops `stops` stand for `what`** this pass, the first the one the
/// ring is put back on: a greyed control's is its explaining stop
/// ([`ui::explain_on_focus`]), and a control that is no stop at all names
/// none (`&[]`), keeping its place among its kind.
pub(super) fn ringed(context: &egui::Context, stops: &[egui::Id], what: Ringed) {
    let pass = context.cumulative_pass_nr();
    context.data_mut(|d| {
        let drawn = d.get_temp_mut_or_default::<RingedPass>(egui::Id::new(LAB_RINGED));
        if drawn.pass != pass {
            *drawn = RingedPass {
                pass,
                stops: Vec::new(),
            };
        }
        drawn.stops.push((stops.to_vec(), what));
    });
}

/// **Menu's badge on the bar's ACCEPT** (APPLY, SEND): Menu presses it
/// while a Mech is open (ADR 0302), saying the reason where it is dark.
fn menu_badge(ui: &Ui, view: &MechLabView, button: &egui::Response) {
    if view.focus.is_some() {
        crate::pad_badges::lab_badge(ui.painter(), button.rect, crate::pad::PadButton::Menu);
    }
}

/// **A question's badges** (DISCARD's, ADR 0303): B on its safe answer,
/// which B gives; A on the answer the ring is on, which A presses.
pub(super) fn question_badges(
    painter: &egui::Painter,
    safe: &egui::Response,
    danger: &egui::Response,
) {
    use crate::pad::PadButton;
    let on_safe: &[PadButton] = if safe.has_focus() {
        &[PadButton::South, PadButton::East]
    } else {
        &[PadButton::East]
    };
    crate::pad_badges::badges(painter, safe.rect, on_safe);
    if danger.has_focus() {
        crate::pad_badges::badge(painter, danger.rect, PadButton::South);
    }
}

/// **The sections LB and RB select** from the selected one (ADR 0302), the
/// one before and the one after, round, in the order the frame lays the
/// cards out: on the desktop down the left column and then the right, on
/// the touch frame the grid's rows, left then right. The pad's routing and
/// the button pictures (ADR 0303) both read it.
pub(super) fn bumper_sections(touch: bool, view: &MechLabView) -> Option<(usize, usize)> {
    let order: [usize; 8] = if touch {
        [0, 2, 5, 4, 3, 1, 7, 6]
    } else {
        [0, 3, 5, 7, 2, 1, 4, 6]
    };
    let shown: Vec<usize> = order
        .into_iter()
        .filter(|&index| index < view.sections.len())
        .collect();
    let at = shown.iter().position(|&s| s == view.selected_section)?;
    Some((
        shown[(at + shown.len() - 1) % shown.len()],
        shown[(at + 1) % shown.len()],
    ))
}

/// **The Mechlab's bumper badges on a section's card** (ADR 0303): LB on
/// the section LB selects, RB on the one RB selects.
pub(super) fn bumper_badges(
    painter: &egui::Painter,
    view: &MechLabView,
    index: usize,
    card: egui::Rect,
) {
    let touch = ui::touch::kit::fitted(painter.ctx());
    let Some((previous, next)) = bumper_sections(touch, view) else {
        return;
    };
    let mut buttons = Vec::new();
    if index == next {
        buttons.push(crate::pad::PadButton::RightBumper);
    }
    if index == previous {
        buttons.push(crate::pad::PadButton::LeftBumper);
    }
    if !buttons.is_empty() && crate::pad_badges::lab(painter.ctx()) {
        crate::pad_badges::badges(painter, card, &buttons);
    }
}

/// What the stop `id` stood for in the last pass, and its place among its
/// kind.
pub(super) fn ringed_at(context: &egui::Context, id: egui::Id) -> Option<(usize, Ringed)> {
    let pass = context.cumulative_pass_nr();
    let drawn = context.data(|d| d.get_temp::<RingedPass>(egui::Id::new(LAB_RINGED)))?;
    if drawn.pass + 1 < pass {
        return None;
    }
    let (_, what) = *drawn.stops.iter().find(|(ids, _)| ids.contains(&id))?;
    let place = drawn
        .stops
        .iter()
        .filter(|(_, other)| what.kin(*other))
        .position(|(ids, _)| ids.contains(&id))?;
    Some((place, what))
}

/// **The ring kept in the lab after X or Y** (or LB and RB under a part):
/// the stop now at `place` among the rows of `kind`'s kind, the last of them
/// if fewer are left, else the selected section's card. Answered by
/// [`settle_ring`] at the end of the lab's next pass, once the rows are
/// drawn as the edit left them. `in_pass`: asked by a press the lab drew
/// (A on FIT or `−`), not between passes by the pad's routing.
pub(super) fn ring_after(context: &egui::Context, kind: Ringed, place: usize, in_pass: bool) {
    let from = context.cumulative_pass_nr() + u64::from(in_pass);
    context.data_mut(|d| d.insert_temp(egui::Id::new(LAB_RING_AFTER), (kind, place, from)));
}

/// **A press the lab drew, on the ringed stop** (the touch lab's FIT and
/// `-`, applied as acts): the ring kept on its kind, as [`ring_after`].
pub(super) fn ring_kept(context: &egui::Context) {
    if let Some((place, kind)) = context
        .memory(egui::Memory::focused)
        .and_then(|id| ringed_at(context, id))
    {
        ring_after(context, kind, place, true);
    }
}

/// The lab's last word in a pass: the ring put where [`ring_after`] asked,
/// on the stops this pass named; with none of its kind and no card, on
/// `page` (the touch page's own start).
pub(super) fn settle_ring(context: &egui::Context, selected: usize, page: Option<egui::Id>) {
    let pass = context.cumulative_pass_nr();
    let key = egui::Id::new(LAB_RING_AFTER);
    let Some((kind, place, from)) = context.data(|d| d.get_temp::<(Ringed, usize, u64)>(key))
    else {
        return;
    };
    if pass < from {
        return;
    }
    context.data_mut(|d| d.remove::<(Ringed, usize, u64)>(key));
    let Some(drawn) = context
        .data(|d| d.get_temp::<RingedPass>(egui::Id::new(LAB_RINGED)))
        .filter(|drawn| drawn.pass == pass)
    else {
        return;
    };
    // Every row of the kind, in order; a row with no stop to stand on (a
    // touch control dark for its refusal) keeps its place and is passed over.
    let kin: Vec<Option<egui::Id>> = drawn
        .stops
        .iter()
        .filter(|(_, what)| kind.kin(*what))
        .map(|(ids, _)| ids.first().copied())
        .collect();
    let on = kin
        .iter()
        .skip(place)
        .flatten()
        .next()
        .or_else(|| kin.iter().take(place).flatten().last())
        .copied();
    let card = drawn
        .stops
        .iter()
        .find(|(ids, what)| *what == Ringed::Section(selected) && !ids.is_empty())
        .map(|(ids, _)| ids[0]);
    if let Some(id) = on.or(card).or(page) {
        context.memory_mut(|m| m.request_focus(id));
        context.request_repaint();
    }
}

/// Whether DISCARD & RETURN's question is up (the last pass drew it).
pub(super) fn asking(context: &egui::Context) -> bool {
    up(context, DISCARD_ASK)
}

/// DISCARD & RETURN's question put up, as the bar's button puts it up with
/// work pending, its focus owed KEEP EDITING.
pub(super) fn ask_discard(context: &egui::Context) {
    let pass = context.cumulative_pass_nr();
    context.data_mut(|d| {
        d.insert_temp(egui::Id::new(DISCARD_ASK), (true, pass));
        d.insert_temp(egui::Id::new(DISCARD_FOCUS), true);
    });
    context.request_repaint();
}

/// **A ringed value's `−` and `+`** either side of what `show` draws (the
/// controller's traps): each a press as before, and the pad's Left and
/// Right on either a step down or up that repeats while held
/// (`ui::pad_value`). The step asked, or none.
fn value_steps(
    ui: &mut Ui,
    refusals: [Option<&str>; 2],
    show: impl FnOnce(&mut Ui),
) -> Option<i32> {
    let minus = step_response(ui, "\u{2212}", refusals[0]);
    show(ui);
    let plus = step_response(ui, "+", refusals[1]);
    let mut by = None;
    if minus.clicked() {
        by = Some(-1);
    }
    if plus.clicked() {
        by = Some(1);
    }
    match ui::pad_value(ui.ctx(), minus.id, plus.id) {
        Some(-1) if refusals[0].is_none() => by = Some(-1),
        Some(1) if refusals[1].is_none() => by = Some(1),
        _ => {}
    }
    by
}

/// **DISCARD & RETURN, asked first** in a career's lab with work pending
/// (the controller's traps; Instant Action's CANCEL is the model): KEEP
/// EDITING, the pad's focus when it comes up, and DISCARD AND RETURN. The
/// pad is held to the two; B, Escape or a press outside is KEEP EDITING.
fn discard_question(context: &egui::Context, shell: &mut Shell, view: &MechLabView) {
    let id = egui::Id::new(DISCARD_ASK);
    if !up(context, DISCARD_ASK) || !view.pending || view.choosing {
        context.data_mut(|d| d.remove::<(bool, u64)>(id));
        return;
    }
    let pass = context.cumulative_pass_nr();
    context.data_mut(|d| d.insert_temp(id, (true, pass)));
    let screen = context.screen_rect();
    let mut answer = None;
    egui::Area::new(egui::Id::new("lab-discard-question"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .constrain(false)
        .show(context, |ui| {
            ui.set_clip_rect(screen);
            // The scrim takes every press outside the box.
            if ui
                .interact(screen, ui.id().with("scrim"), egui::Sense::click())
                .clicked()
            {
                answer = Some(false);
            }
            ui.painter()
                .rect_filled(screen, 0.0, Color32::from_black_alpha(153));
            let width = 600.0_f32.min(screen.width() - 64.0);
            let at = egui::pos2(screen.center().x - width * 0.5, screen.center().y - 120.0);
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(
                    at,
                    egui::vec2(width, 400.0),
                )),
                |ui| {
                    lab_panel(ui, "Discard the MechLab work?", |ui| {
                        let name = view.focus.as_ref().map_or("The Mech", |m| m.display_name.as_str());
                        body(
                            ui,
                            &format!(
                                "{name} goes back to the configuration last accepted. Every edit made since is lost; nothing is charged."
                            ),
                        );
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            let keep = ui::follow_focus(ui.add(
                                egui::Button::new(
                                    RichText::new("KEEP EDITING")
                                        .font(ui::font_id(&type_ramp::BUTTON_SMALL))
                                        .color(colour(palette::TEXT)),
                                )
                                .fill(colour(palette::ROW))
                                .stroke(egui::Stroke::new(1.0, colour(palette::STROKE_CONTROL)))
                                .min_size(egui::vec2(180.0, 40.0)),
                            ));
                            let discard = ui.add(
                                egui::Button::new(
                                    RichText::new("DISCARD AND RETURN")
                                        .font(ui::font_id(&type_ramp::BUTTON_SMALL))
                                        .color(colour(palette::TEXT_TITLE)),
                                )
                                .fill(colour(palette::DANGER))
                                .stroke(egui::Stroke::new(1.0, colour(palette::DANGER)))
                                .min_size(egui::vec2(220.0, 40.0)),
                            );
                            if context
                                .data_mut(|d| d.remove_temp::<bool>(egui::Id::new(DISCARD_FOCUS)))
                                .unwrap_or(false)
                            {
                                keep.request_focus();
                            }
                            ui::hold_pad(context, ui::PadHold::Stops(vec![keep.id, discard.id]));
                            // B (and View) keep the work; A presses the
                            // ringed answer (ADR 0303).
                            question_badges(ui.painter(), &keep, &discard);
                            if keep.clicked() {
                                answer = Some(false);
                            }
                            if discard.clicked() {
                                answer = Some(true);
                            }
                        });
                    });
                },
            );
        });
    if context.input(|i| i.key_pressed(egui::Key::Escape)) && answer.is_none() {
        answer = Some(false);
    }
    match answer {
        Some(true) => {
            context.data_mut(|d| d.remove::<(bool, u64)>(id));
            shell.discard_mechlab();
        }
        Some(false) => context.data_mut(|d| d.insert_temp(id, (false, pass))),
        None => {}
    }
    if answer.is_some() {
        context.request_repaint();
    }
}

/// **WHOLE MECH, and at the card's right edge how many of its armour points
/// are allocated** (the owner, 23 December 2026: "there's space there for
/// it"), small, on the title's baseline.
fn whole_mech_title(ui: &mut Ui, view: &MechLabView) {
    let lay = |ui: &Ui, text: String, style: &theme::TypeStyle, ink: theme::Colour| {
        ui.painter()
            .layout_no_wrap(text, ui::font_id(style), colour(ink))
    };
    let baseline = |galley: &egui::Galley| {
        galley
            .rows
            .first()
            .and_then(|row| Some(row.pos.y + row.glyphs.first()?.pos.y))
            .unwrap_or(0.0)
    };
    let title = lay(
        ui,
        "WHOLE MECH".to_owned(),
        &type_ramp::PANEL_TITLE,
        palette::TEXT_TITLE,
    );
    let points = lay(
        ui,
        format!(
            "{} / {} points allocated",
            view.armour_points, view.armour_points_allowed
        ),
        &type_ramp::LIST_SUB,
        palette::TEXT_MUTED,
    );
    let row = egui::vec2(ui.available_width(), title.size().y);
    let (rect, _) = ui.allocate_exact_size(row, egui::Sense::hover());
    let at = egui::pos2(
        rect.right() - points.size().x,
        rect.top() + baseline(&title) - baseline(&points),
    );
    ui.painter()
        .galley(rect.min, title, colour(palette::TEXT_TITLE));
    ui.painter().galley(at, points, colour(palette::TEXT_MUTED));
    ui.add_space(8.0);
}

/// **The lab's word on an edit it refused, in the bar**, in the room its
/// buttons and lines leave: the lab's bar is laid out from the right and
/// fills it, so the notice every other bar puts after its buttons fell past
/// the right edge. Nothing where `reason`, already in the bar, says it.
/// Wrapped where a narrow screen leaves less than its one line.
fn refused_in_bar(ui: &mut Ui, notice: &Option<String>, reason: Option<&str>) {
    let Some(text) = notice.as_deref().filter(|text| Some(*text) != reason) else {
        return;
    };
    ui.add_space(8.0);
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(ui::font_id(&type_ramp::BODY))
                .color(colour(palette::AMBER_BRIGHT)),
        )
        .wrap(),
    );
}

/// What ALLOCATE REMAINING ARMOUR does.
const FILL_ARMOUR_HINT: &str = "Spread the armour the free tonnage allows evenly over the front. \
     Rear armour stays as it is.";

/// One row of the Whole Mech panel: in a card too narrow for it (a 5:4
/// screen's) it wraps rather than widen the card, and in one narrower than
/// 16:9 gives, its controls stand a little closer.
fn whole_mech_row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let room = ui.available_width();
    let add = |ui: &mut Ui| {
        if room < NARROW_CARD {
            ui.spacing_mut().item_spacing.x = 5.0;
        }
        add(ui);
    };
    if room < 440.0 {
        ui.horizontal_wrapped(add);
    } else {
        ui.horizontal(add);
    }
}

/// A value in a full row of the Whole Mech panel, in the small type where
/// the card is `narrow`.
fn whole_mech_value(ui: &mut Ui, narrow: bool, text: &str) {
    let style = if narrow {
        &type_ramp::LIST_SUB
    } else {
        &type_ramp::DATA
    };
    label(ui, style, palette::TEXT, text);
}

/// The room in the Whole Mech panel under which its rows are drawn closer:
/// a 16:9 screen's has 510.
const NARROW_CARD: f32 = 500.0;

/// **The armour's kind and the structure's, on one line** (the owner, 23
/// December 2026: "so that they're not forced to a hidden row"), STRUCTURE
/// from the card's middle. In a design's lab each is a switch (ADR 0286);
/// in a career's a kit fits the kind, and its button hands it back (ADR
/// 0295), since its reserved slots are not taken out one at a time, so a
/// kind not fitted is not named. The words are short for the line to hold:
/// FERRO, ENDO and TO STANDARD, whole on a hover; on a screen narrower than
/// 16:9 the kinds take the small type too. Why a button is refused is under
/// the line, once where both say the same.
fn kinds_line(ui: &mut Ui, shell: &mut Shell, view: &MechLabView) {
    if !(view.sink_switch || view.ferro_fibrous || view.endo_steel) {
        return;
    }
    let room = ui.available_width();
    let narrow = room < NARROW_CARD;
    let mut reasons: Vec<&str> = Vec::new();
    whole_mech_row(ui, |ui| {
        let from = ui.cursor().left();
        for armour in [true, false] {
            let (title, kind, whole, fitted, refusal) = if armour {
                (
                    "ARMOUR",
                    "FERRO",
                    "ferro-fibrous armour",
                    view.ferro_fibrous,
                    view.armour_refusal.as_deref(),
                )
            } else {
                (
                    "STRUCTURE",
                    "ENDO",
                    "endo steel structure",
                    view.endo_steel,
                    view.structure_refusal.as_deref(),
                )
            };
            if !view.sink_switch && !fitted {
                continue;
            }
            if !armour && !narrow {
                ui.add_space((from + room * 0.5 - ui.cursor().left()).max(0.0));
            }
            muted(ui, title);
            whole_mech_value(ui, narrow, if fitted { kind } else { "STANDARD" });
            let (words, hint) = if !view.sink_switch {
                (
                    "RETURN KIT".to_owned(),
                    format!("Return the kit of this {whole}."),
                )
            } else if fitted {
                (
                    "TO STANDARD".to_owned(),
                    format!("Switch from {whole} to standard."),
                )
            } else {
                (format!("TO {kind}"), format!("Switch to {whole}."))
            };
            let button = step_response(ui, &words, refusal);
            if button.clicked() {
                if armour {
                    shell.lab_ferro_fibrous(!fitted);
                } else {
                    shell.lab_endo_steel(!fitted);
                }
            }
            if refusal.is_none() {
                button.on_hover_text(hint);
            }
            if let Some(why) = refusal
                && !reasons.contains(&why)
            {
                reasons.push(why);
            }
        }
    });
    for reason in reasons {
        muted(ui, reason);
    }
}

/// **The weapon groups, always on the screen** (a player's report of
/// December 2026: at 1080 lines the button lay under the column's fold and
/// was not found): a strip of its own at the right column's foot, over the
/// bar, the button and the groups in two lines beside it. It opens the
/// groups in a window (tester feedback item 23): the column has no room for
/// a row a weapon.
fn groups_strip(ui: &mut Ui, shell: &mut Shell, view: &MechLabView) {
    let context = ui.ctx().clone();
    let context = &context;
    // Open only while the lab goes on drawing it: left for the list, the
    // Bridge or another Mech, it is closed. A refit being assigned holds the
    // whole-Mech controls, and these.
    let id = egui::Id::new(WEAPON_GROUPS_OPEN);
    let pass = context.cumulative_pass_nr();
    let assigning = view.distribution.is_some();
    let mut open = !assigning
        && context
            .data(|d| d.get_temp::<(bool, u64)>(id))
            .is_some_and(|(open, drawn)| open && drawn + 1 >= pass);
    ui.horizontal(|ui| {
        let refusal = assigning.then_some("Finish assigning this refit first.");
        if step_response(ui, "WEAPON GROUPS", refusal).clicked() {
            open = !open;
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let (held, fire) = groups_summary(view);
            muted(ui, &held);
            muted(ui, &fire);
        });
    });
    // Its own opaque ground: the kit's window is glass, and a grid of small
    // cells cannot be read over the cards and the Mech behind it.
    let ground =
        egui::Frame::window(&context.style()).fill(colour(palette::PANEL_GLASS).to_opaque());
    let shown = egui::Window::new("Weapon groups")
        .frame(ground)
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(GROUPS_WINDOW_WIDTH)
        .default_pos(egui::pos2(
            (context.screen_rect().width() - GROUPS_WINDOW_WIDTH) * 0.5,
            220.0,
        ))
        .show(context, |ui| {
            ui.set_width(GROUPS_WINDOW_WIDTH);
            weapon_groups(ui, shell, view);
        });
    // The top window holds the pad: the groups' over the costs' when both
    // are up.
    if let Some(shown) = shown {
        ui::hold_pad(context, ui::PadHold::Layer(shown.response.layer_id));
    }
    context.data_mut(|d| d.insert_temp(id, (open, pass)));
}

/// The groups in two lines, beside the button that opens them: how many
/// weapons each holds, and which are in group fire.
fn groups_summary(view: &MechLabView) -> (String, String) {
    let held: Vec<String> = (0..5)
        .filter_map(|group| {
            let count = view.weapons.iter().filter(|w| w.in_group(group)).count();
            (count > 0).then(|| format!("G{} {count}", group + 1))
        })
        .collect();
    let fire: Vec<String> = (0..5)
        .filter(|group| view.group_fire[*group])
        .map(|group| format!("G{}", group + 1))
        .collect();
    if held.is_empty() {
        return ("no weapon fitted".to_owned(), String::new());
    }
    (
        held.join(" · "),
        if fire.is_empty() {
            "all chain fire".to_owned()
        } else {
            format!("group fire: {}", fire.join(" "))
        },
    )
}

/// **The Mech's weapon groups and each group's fire mode** (tester
/// feedback item 23), in the window WEAPON GROUPS opens from the
/// whole-Mech controls:
/// a row of modes, CHAIN or GROUP under G1 to G5, a press changing one;
/// then a row a fitted weapon with its group lit, a press on another
/// moving it there. Both are the working copy's (`lab_weapon_group`,
/// `lab_group_fire`): ACCEPT keeps them with the Mech, at no charge. Where
/// the modes are not flown the panel says so; a co-op lab offers them too.
fn weapon_groups(ui: &mut Ui, shell: &mut Shell, view: &MechLabView) {
    let refusal = view.groups_refusal();
    let name_width = (ui.available_width() - 5.0 * (GROUP_CELL + GROUP_GAP)).max(120.0);
    let row = |ui: &mut Ui, name: &mut dyn FnMut(&mut Ui), cell: &mut dyn FnMut(&mut Ui, usize)| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GROUP_GAP;
            ui.allocate_ui_with_layout(
                egui::vec2(name_width, GROUP_ROW),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_width(name_width);
                    name(ui);
                },
            );
            for group in 0..5 {
                cell(ui, group);
            }
        });
    };
    row(ui, &mut |ui| muted(ui, "GROUP"), &mut |ui, group| {
        let count = view.weapons.iter().filter(|w| w.in_group(group)).count();
        ui.allocate_ui_with_layout(
            egui::vec2(GROUP_CELL, GROUP_ROW),
            Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| data(ui, &format!("G{} · {count}", group + 1)),
        );
    });
    // A co-op lab offers the modes too (item 32).
    row(ui, &mut |ui| muted(ui, "FIRE MODE"), &mut |ui, group| {
        let group_fire = view.group_fire[group];
        if group_cell(
            ui,
            if group_fire { "GROUP" } else { "CHAIN" },
            group_fire,
            refusal,
            if group_fire {
                "Group fire: every ready weapon of the group. Press for chain fire."
            } else {
                "Chain fire: one weapon a press. Press for group fire."
            },
        ) {
            shell.lab_group_fire(group, !group_fire);
        }
    });
    if let Some(note) = view.fire_modes.note() {
        muted(ui, note);
    }
    // **A weapon in several groups or none** (tester feedback item 29):
    // where the rules fly it each cell is a toggle; where they do not, one
    // group a weapon, and the lab says why.
    if !view.shared_groups {
        muted(ui, mercs_shell::shell::ONE_GROUP_NOTE);
    }
    if view.weapons.is_empty() {
        muted(ui, "No weapon is fitted.");
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("lab-weapon-groups")
        .max_height(GROUP_ROWS_SHOWN * (GROUP_ROW + ui.spacing().item_spacing.y))
        .show(ui, |ui| {
            for weapon in &view.weapons {
                row(
                    ui,
                    &mut |ui| {
                        let tint = category_colour(weapon.category);
                        ui.spacing_mut().item_spacing.x = 8.0;
                        // A damaged one will not fire, in any group.
                        let damaged = weapon
                            .damaged
                            .then(|| damaged_words(weapon.technology.map(short_technology)));
                        match damaged.as_deref().or(weapon.technology) {
                            Some(words) => label_beside(
                                ui,
                                &weapon.label,
                                tint,
                                words,
                                &type_ramp::LIST_SUB,
                                if weapon.damaged {
                                    palette::MONEY_NEG
                                } else {
                                    palette::TEXT_MUTED
                                },
                            ),
                            None => equipment_label(ui, &weapon.label, tint),
                        }
                    },
                    &mut |ui, group| {
                        let here = weapon.in_group(group);
                        if view.shared_groups {
                            if group_cell(
                                ui,
                                &format!("G{}", group + 1),
                                here,
                                refusal,
                                if here {
                                    "In this group. Press to take it out."
                                } else {
                                    "Press to put this weapon in the group too."
                                },
                            ) {
                                shell.lab_weapon_groups(weapon.index, weapon.groups ^ (1 << group));
                            }
                        } else if group_cell(
                            ui,
                            &format!("G{}", group + 1),
                            here,
                            refusal,
                            "Put this weapon in the group.",
                        ) && !here
                        {
                            shell.lab_weapon_group(weapon.index, group);
                        }
                    },
                );
            }
        });
}

/// The lab's first stage: every owned Mech on the right while the bay camera
/// holds its overview. Nothing is submitted to the scene until one is chosen,
/// and choosing is what eases the camera down to that Mech's stand.
fn draw_chooser(context: &egui::Context, shell: &mut Shell, view: &MechLabView, notice: &Option<String>) {
    bottom_bar(context, shell, notice, |_, _| {});
    egui::CentralPanel::default().show(context, |_| {});
    region(context, "lab-choose", 1328.0, 560.0, |ui| {
        lab_panel(ui, "Owned Mechs", |ui| {
            if view.mechs.is_empty() {
                muted(ui, "Buy a Mech in the hangar to begin.");
                return;
            }
            muted(ui, "Select a Mech to refit.");
            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .id_salt("lab-choose-list")
                .max_height(ui.available_height().max(96.0))
                .show(ui, |ui| {
                    for (index, mech) in view.mechs.iter().enumerate() {
                        let picked = row_pick(ui, index == view.selected, |ui| {
                            label(ui, &type_ramp::LIST_TITLE, palette::TEXT_TITLE, &mech.display_name);
                            muted(
                                ui,
                                &format!(
                                    "{} · {} t · {}",
                                    mech.designation,
                                    mech.tonnage,
                                    mech.pilot.as_deref().unwrap_or("no pilot")
                                ),
                            );
                            if mech.damaged {
                                label(ui, &type_ramp::STATUS_BADGE, palette::MONEY_NEG, "DAMAGED");
                            }
                        });
                        if picked {
                            shell.choose_lab_mech(index);
                        }
                        ui.add_space(4.0);
                    }
                });
        });
    });
}

/// **The lab's model of `mech`**, built once and kept: its chassis key,
/// the crest's fingerprint and the model, or `None` when the archive has
/// none. The desktop's page and the touch lane's.
#[allow(clippy::type_complexity)]
fn lab_model(
    context: &egui::Context,
    archive: &Archive,
    mech: &mercs_shell::shell::MechLine,
) -> (
    String,
    Option<u64>,
    Option<std::sync::Arc<crate::hangar::MechPreview>>,
) {
        let chassis =
            super::super::chassis_of(archive.bytes(), &mech.chassis_key, &mech.designation);
        let crest = crate::crest::from_context(context);
        let crest_key = crest.as_ref().map(|c| c.fingerprint());
        let worn = crate::remake::worn(context, mech.identity);
        let model_id = egui::Id::new(("lab-model", &chassis, crest_key, &worn));
        let model = context
            .data(|data| data.get_temp::<std::sync::Arc<crate::hangar::MechPreview>>(model_id))
            .or_else(|| {
                crate::hangar::MechPreview::build(archive.bytes(), &chassis).map(|mut model| {
                    if let Some((scheme, number, visor)) = &worn {
                        model.wear(archive.bytes(), &chassis, scheme.clone(), *number, visor.clone());
                    }
                    if let Some(crest) = &crest {
                        model.apply_insignia(
                            archive.bytes(),
                            &chassis,
                            crate::crest::texture(crest),
                            crate::crest::bind,
                        );
                    }
                    let model = std::sync::Arc::new(model);
                    context.data_mut(|data| data.insert_temp(model_id, model.clone()));
                    model
                })
            });
        (chassis, crest_key, model)
}

/// **The touch MechLab's Mech** (board 3, MechLab 1: "the Mech (200 x 192:
/// tap a section, drag to turn)"): the focused Mech drawn into `rect` at
/// the desktop's turn (`lab-turn`), the chosen section tinted, as the
/// desktop's view draws it (the shell's room when it stands one, else the
/// preview studio where it stands, else the software picture). Its own
/// lane: `Sense::CLICK | Sense::DRAG` without `FOCUSABLE`, so a finger taps
/// or turns it and the pad never stops on it (the right stick turns it).
/// It does not turn by itself, as the desktop's does not. Answers the
/// section a tap chose (the room answers its own through the shell's loop).
pub(super) fn touch_lane(
    ui: &mut Ui,
    archive: Option<&Archive>,
    view: &MechLabView,
    rect: egui::Rect,
) -> Option<usize> {
    let context = ui.ctx().clone();
    let response = ui.interact(
        rect,
        egui::Id::new("touch-lab-lane"),
        egui::Sense::CLICK | egui::Sense::DRAG,
    );
    let turn_id = egui::Id::new("lab-turn");
    let mut turn = context
        .data(|data| data.get_temp::<f32>(turn_id))
        .unwrap_or(std::f32::consts::PI + 0.2);
    if response.dragged() {
        turn -= response.drag_delta().x * 0.006;
        context.data_mut(|data| data.insert_temp(turn_id, turn));
    }
    let look = ui::pad_look(&context).x;
    if look != 0.0 {
        turn -= look * ui::PAD_TURN_PER_SECOND;
        context.data_mut(|data| data.insert_temp(turn_id, turn));
    }
    let (archive, mech) = (archive?, view.focus.as_ref()?);
    let (chassis, crest_key, model) = lab_model(&context, archive, mech);
    let model = model?;
    let wear: [u8; 8] = std::array::from_fn(|i| view.sections.get(i).map_or(0, |s| s.wear));
    if crate::shell_environment::active(&context) {
        crate::shell_environment::submit(
            &context,
            crate::shell_environment::Request {
                model,
                turn,
                selected: u8::try_from(view.selected_section).ok().filter(|s| *s < 8),
                wear,
                rect,
                click: if response.clicked() {
                    response.interact_pointer_pos()
                } else {
                    None
                },
                scale: context.pixels_per_point(),
            },
        );
        return None;
    }
    // **The preview studio where no room stands** (ADR 0310), as the
    // desktop's `studio_view`: the room's Mech in the lane, the chosen
    // section marked, a tap read off the studio's own picture and handed to
    // the shell by the host, as the room's is.
    if crate::preview_studio::active(&context) {
        let now = ui.input(|i| i.time);
        crate::preview_studio::submit(
            &context,
            crate::preview_studio::Request {
                model,
                wear,
                rect,
                scale: context.pixels_per_point(),
                turn: crate::preview_studio::Turn {
                    angle: f64::from(turn),
                    speed: 0.0,
                    paused: true,
                    hold_until: now,
                    time: now,
                    at: std::time::Instant::now(),
                },
                selected: u8::try_from(view.selected_section).ok().filter(|s| *s < 8),
                click: if response.clicked() {
                    response.interact_pointer_pos()
                } else {
                    None
                },
            },
        );
        crate::ui::mark_studio_lane(ui.painter(), rect);
        return None;
    }
    let size = (
        (rect.width() * 2.0).round().max(2.0) as u32,
        (rect.height() * 2.0).round().max(2.0) as u32,
    );
    let angle = (turn * 24.0).round() as i32;
    let key = format!(
        "{chassis}:{crest_key:?}:{}:{angle}:{wear:?}:{size:?}",
        view.selected_section
    );
    let image_id = egui::Id::new("touch-lab-image");
    let cached = context.data(|data| {
        data.get_temp::<(
            String,
            egui::TextureHandle,
            std::sync::Arc<crate::hangar::MechPreviewFrame>,
        )>(image_id)
    });
    let (texture, rendered) = match cached {
        Some((previous, texture, rendered)) if previous == key => (texture, rendered),
        _ => {
            let frame = model.render(size, angle as f32 / 24.0, view.selected_section, wear);
            let pixels: Vec<u8> = frame.image.colour.iter().flatten().copied().collect();
            let texture = context.load_texture(
                "touch-lab-chassis",
                egui::ColorImage::from_rgba_unmultiplied(
                    [size.0 as usize, size.1 as usize],
                    &pixels,
                ),
                egui::TextureOptions::LINEAR,
            );
            let rendered = std::sync::Arc::new(frame);
            context.data_mut(|data| {
                data.insert_temp(image_id, (key, texture.clone(), rendered.clone()))
            });
            (texture, rendered)
        }
    };
    ui.painter().image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    if response.clicked()
        && let Some(point) = response.interact_pointer_pos()
    {
        let relative = (point - rect.min) / rect.size();
        return rendered.section_at(
            (relative.x * size.0 as f32) as u32,
            (relative.y * size.1 as f32) as u32,
        );
    }
    None
}

/// **The desktop Mechlab's Mech in the preview studio** where no room
/// stands (ADR 0310): the room's lane and the room's Mech (remade where the
/// package has it), the chosen section (`selected`) marked as the room
/// marks it, and a click read off the studio's own picture
/// (`preview_studio::Studio::pick`), which the host hands the shell as it
/// hands the room's. It turns only by a drag or the stick (`turn`, kept as
/// `lab-turn`), as the software's does.
fn studio_view(
    context: &egui::Context,
    model: &std::sync::Arc<crate::hangar::MechPreview>,
    wear: [u8; 8],
    selected: usize,
    turn: &mut f32,
) {
    let turn_id = egui::Id::new("lab-turn");
    let scale = context.screen_rect().width() / 1920.0;
    egui::Area::new(egui::Id::new("lab-chassis-view"))
        .fade_in(false)
        .fixed_pos(egui::pos2(624.0 * scale, 96.0))
        .constrain(false)
        .order(egui::Order::Background)
        .sense(ui::POINTER_ONLY)
        .show(context, |ui| {
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(672.0 * scale, 880.0), ui::POINTER_ONLY);
            if response.dragged() {
                *turn -= response.drag_delta().x * 0.006;
                context.data_mut(|data| data.insert_temp(turn_id, *turn));
            }
            let look = ui::pad_look(context).x;
            if look != 0.0 {
                *turn -= look * ui::PAD_TURN_PER_SECOND;
                context.data_mut(|data| data.insert_temp(turn_id, *turn));
            }
            let now = ui.input(|i| i.time);
            crate::preview_studio::submit(
                context,
                crate::preview_studio::Request {
                    model: model.clone(),
                    wear,
                    rect,
                    scale: context.pixels_per_point(),
                    turn: crate::preview_studio::Turn {
                        angle: f64::from(*turn),
                        speed: 0.0,
                        paused: true,
                        hold_until: now,
                        time: now,
                        at: std::time::Instant::now(),
                    },
                    selected: u8::try_from(selected).ok().filter(|s| *s < 8),
                    click: if response.clicked() {
                        response.interact_pointer_pos()
                    } else {
                        None
                    },
                },
            );
            crate::ui::mark_studio_lane(ui.painter(), rect);
        });
}

pub(super) fn draw(
    context: &egui::Context,
    shell: &mut Shell,
    archive: &Archive,
    view: &MechLabView,
    notice: &Option<String>,
) {
    if view.choosing {
        draw_chooser(context, shell, view, notice);
        return;
    }
    // **A player's co-op Mechlab** (ADR 0222 §11, C12f): ACCEPT sends the
    // edits to the commander; BACK TO LOBBY gives the player's shell back.
    if let Some(lab) = shell.coop_lab_state().cloned() {
        bottom_bar(context, shell, &None, |ui, shell| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let send = primary_enabled_response(
                    ui,
                    &format!("SEND TO COMMANDER · {}", money(view.charge)),
                    view.accept_refusal.is_none() && view.focus.is_some(),
                );
                menu_badge(ui, view, &send);
                if send.clicked() {
                    shell.accept_mechlab();
                }
                if glass(ui, "BACK TO LOBBY") {
                    shell.leave_coop_lab();
                }
                let left = lab
                    .allowance_left
                    .map_or_else(|| "unlimited".to_owned(), money);
                muted(ui, &format!("Your refit allowance: {left}"));
                if let Some(reason) = view.accept_refusal {
                    muted(ui, reason);
                }
                refused_in_bar(ui, notice, view.accept_refusal);
            });
        });
    } else if let Some(lab) = shell.design_lab_state().cloned() {
        // **A design's working copy** (item 31): the lab is the career's,
        // and its bar is the copy's thin frame. APPLY puts the copy in the
        // slot it was opened for; the client answers each of the four.
        use mercs_shell::shell::DesignAsk;
        bottom_bar(context, shell, &None, |ui, shell| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let apply = primary_enabled_response(
                    ui,
                    &format!("APPLY TO {}", lab.slot),
                    view.accept_refusal.is_none() && view.focus.is_some(),
                );
                menu_badge(ui, view, &apply);
                if apply.clicked() {
                    shell.accept_mechlab();
                }
                for (label, ask) in [
                    ("SAVE AS", DesignAsk::SaveAs),
                    ("IMPORT", DesignAsk::Import),
                    ("CANCEL", DesignAsk::Cancel),
                ] {
                    let button = glass_response(ui, label);
                    // View is CANCEL in a working copy (ADR 0302).
                    if ask == DesignAsk::Cancel {
                        crate::pad_badges::lab_badge(
                            ui.painter(),
                            button.rect,
                            crate::pad::PadButton::View,
                        );
                    }
                    if button.clicked() {
                        shell.ask_design_lab(ask);
                    }
                }
                muted(
                    ui,
                    &format!(
                        "Working copy for {} \u{00b7} the stock {} is kept",
                        lab.slot, lab.base
                    ),
                );
                if let Some(reason) = view.accept_refusal {
                    muted(ui, reason);
                }
                refused_in_bar(ui, notice, view.accept_refusal);
            });
        });
    } else {
        bottom_bar(context, shell, &None, |ui, shell| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let accept = primary_enabled_response(
                    ui,
                    &if view.shows_balance {
                        format!("ACCEPT · {}", money(view.charge))
                    } else {
                        "ACCEPT".into()
                    },
                    view.accept_refusal.is_none() && view.focus.is_some(),
                );
                menu_badge(ui, view, &accept);
                if accept.clicked() {
                    shell.accept_mechlab();
                }
                // With work pending it asks first (`discard_question`).
                let discard = glass_response(ui, "DISCARD & RETURN");
                crate::pad_badges::lab_badge(
                    ui.painter(),
                    discard.rect,
                    crate::pad::PadButton::View,
                );
                if discard.clicked() {
                    if view.pending {
                        let pass = context.cumulative_pass_nr();
                        context.data_mut(|d| {
                            d.insert_temp(egui::Id::new(DISCARD_ASK), (true, pass));
                            d.insert_temp(egui::Id::new(DISCARD_FOCUS), true);
                        });
                    } else {
                        shell.discard_mechlab();
                    }
                }
                if let Some(reason) = view.accept_refusal {
                    muted(ui, reason);
                }
                refused_in_bar(ui, notice, view.accept_refusal);
            });
        });
    }
    egui::CentralPanel::default().show(context, |_| {});
    if let Some(mech) = &view.focus {
        let (chassis, crest_key, model) = lab_model(context, archive, mech);
        if let Some(model) = model {
            let turn_id = egui::Id::new("lab-turn");
            let mut turn = context
                .data(|data| data.get_temp::<f32>(turn_id))
                // The chassis's front faces negative Z after the model/world join.
                .unwrap_or(std::f32::consts::PI + 0.2);
            let angle = (turn * 24.0).round() as i32;
            let wear: [u8; 8] = std::array::from_fn(|i| {
                view.sections.get(i).map_or(0, |s| s.wear)
            });
            if crate::shell_environment::active(context) {
                let scale=context.screen_rect().width()/1920.;
                egui::Area::new(egui::Id::new("lab-chassis-view")).fade_in(false)
                    .fixed_pos(egui::pos2(624.*scale,96.)).constrain(false).order(egui::Order::Background).sense(ui::POINTER_ONLY)
                    .show(context,|ui| {
                        let(rect,response)=ui.allocate_exact_size(egui::vec2(672.*scale,880.),ui::POINTER_ONLY);
                        if response.dragged(){turn-=response.drag_delta().x*0.006;context.data_mut(|d|d.insert_temp(turn_id,turn));}
                        let look=ui::pad_look(context).x;if look!=0.0{turn-=look*ui::PAD_TURN_PER_SECOND;context.data_mut(|d|d.insert_temp(turn_id,turn));}
                        crate::shell_environment::submit(context,crate::shell_environment::Request {model:model.clone(),turn,selected:u8::try_from(view.selected_section).ok().filter(|s|*s<8),wear,rect,click:if response.clicked(){response.interact_pointer_pos()}else{None},scale:context.pixels_per_point()});
                    });
            } else if crate::preview_studio::active(context) { studio_view(context,&model,wear,view.selected_section,&mut turn); } else {
            let key = format!(
                "{chassis}:{crest_key:?}:{}:{angle}:{wear:?}",
                view.selected_section
            );
            let image_id = egui::Id::new("lab-rendered-image");
            let cached = context.data(|data| {
                data.get_temp::<(
                    String,
                    egui::TextureHandle,
                    std::sync::Arc<crate::hangar::MechPreviewFrame>,
                )>(image_id)
            });
            let (texture, rendered) = match cached {
                Some((previous, texture, rendered)) if previous == key => (texture, rendered),
                _ => {
                    let frame = model.render(
                        (672, 880),
                        angle as f32 / 24.0,
                        view.selected_section,
                        wear,
                    );
                    let pixels: Vec<u8> = frame.image.colour.iter().flatten().copied().collect();
                    let texture = context.load_texture(
                        "lab-chassis",
                        egui::ColorImage::from_rgba_unmultiplied([672, 880], &pixels),
                        egui::TextureOptions::LINEAR,
                    );
                    let rendered = std::sync::Arc::new(frame);
                    context.data_mut(|data| {
                        data.insert_temp(image_id, (key, texture.clone(), rendered.clone()))
                    });
                    (texture, rendered)
                }
            };
            let scale = context.screen_rect().width() / 1920.0;
            egui::Area::new(egui::Id::new("lab-chassis-view"))
                .fade_in(false)
                .fixed_pos(egui::pos2(624.0 * scale, 96.0))
                .constrain(false)
                .order(egui::Order::Background)
                .sense(ui::POINTER_ONLY)
                .show(context, |ui| {
                    let response = ui.add(
                        egui::Image::new((texture.id(), egui::vec2(672.0 * scale, 880.0)))
                            .sense(ui::POINTER_ONLY),
                    );
                    if response.clicked() {
                        if let Some(point) = response.interact_pointer_pos() {
                            let relative = (point - response.rect.min) / response.rect.size();
                            if let Some(section) = rendered.section_at(
                                (relative.x * 672.0) as u32,
                                (relative.y * 880.0) as u32,
                            ) {
                                shell.select_lab_section(section);
                            }
                        }
                    }
                    if response.dragged() {
                        turn -= response.drag_delta().x * 0.006;
                        context.data_mut(|data| data.insert_temp(turn_id, turn));
                    }
                    // The pad's right stick turns it as a drag does.
                    let look = ui::pad_look(context).x;
                    if look != 0.0 {
                        turn -= look * ui::PAD_TURN_PER_SECOND;
                        context.data_mut(|data| data.insert_temp(turn_id, turn));
                    }
                });
            }
        }
    }
    region(context, "lab-left", 32.0, 560.0, |ui| {
        lab_panel(ui, "MechLab", |ui| {
            if view.mechs.is_empty() {
                muted(ui, "Buy a Mech in the hangar to begin.");
            }
            ui.horizontal(|ui| {
                // A working copy's lab holds the one Mech: no list to go to.
                if shell.design_lab_state().is_none() && glass(ui, "OWNED MECHS") {
                    shell.return_to_lab_list();
                }
                label(
                    ui,
                    &type_ramp::LIST_TITLE,
                    palette::TEXT_TITLE,
                    view.focus
                        .as_ref()
                        .map_or("No Mech", |m| m.display_name.as_str()),
                );
            });
            // Only where the Mech is drawn remade: the archive's model has no
            // scheme or number to show.
            if crate::remake::enabled()
                && let Some(mech) = view.focus.as_ref()
                && let Some(identity) = mech.identity
            {
                ui.add_space(12.0);
                // Its chassis by package name, whose own default coating
                // the chooser shows (the Atlas's dark glass).
                let chassis = super::super::chassis_of(archive.bytes(), &mech.chassis_key, &mech.designation);
                paint(ui, shell, identity, &chassis);
            }
            ui.add_space(16.0);
            section_label(
                ui,
                if view.distribution.is_some() {
                    "Mass budget · refit preview"
                } else {
                    "Mass budget"
                },
            );
            label(
                ui,
                &type_ramp::READOUT,
                if view.remaining < 0 {
                    palette::MONEY_NEG
                } else {
                    palette::AMBER
                },
                &format!(
                    "{:.2} / {:.2} T",
                    view.consumed as f32 / 100.0,
                    view.capacity as f32 / 100.0
                ),
            );
            ui.collapsing("Mass breakdown", |ui| {
                ui.spacing_mut().interact_size.y = theme::mechlab::MASS_LINE_HEIGHT;
                ui.spacing_mut().item_spacing.y = 0.0;
                for (name, mass) in &view.tonnage_terms {
                    ui.horizontal(|ui| {
                        muted(ui, name);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            data(ui, &format!("{:.2} T", *mass as f32 / 100.0));
                        });
                    });
                }
            });
            ui.add_space(16.0);
            section_label(ui, "Inventory");
            muted(
                ui,
                "Double-click to fit or remove, or drag to a slot and back",
            );
            let search_id = egui::Id::new("lab-stock-search");
            let mut search = context
                .data(|d| d.get_temp::<String>(search_id))
                .unwrap_or_default();
            let searched = ui.add(
                egui::TextEdit::singleline(&mut search)
                    .hint_text("Search equipment...")
                    .desired_width(f32::INFINITY),
            );
            crate::osk::offer(context, &searched, "Search equipment", &search, false);
            context.data_mut(|d| d.insert_temp(search_id, search.clone()));
            let filter_id = egui::Id::new("lab-stock-filter");
            let mut filter = context
                .data(|d| d.get_temp::<StockFilter>(filter_id))
                .unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                for (tab, title) in STOCK_TABS {
                    let mut words = RichText::new(title);
                    if let Some(category) = tab_category(tab) {
                        words = words.color(colour(category_colour(category)));
                    }
                    if ui.selectable_label(filter == tab, words).clicked() {
                        filter = tab;
                    }
                }
            });
            context.data_mut(|d| d.insert_temp(filter_id, filter));
            // **The pad's panels** (LT and RT): this list, the section
            // cards, the right column; each comes back to its last row.
            let stock = egui::ScrollArea::vertical()
                .id_salt("lab-stock")
                .max_height(
                    theme::mechlab::INVENTORY_SCROLL_HEIGHT.min(ui.available_height().max(96.0)),
                )
                .show(ui, |ui| {
                    if view.inventory.is_empty() {
                        muted(ui, "No loose equipment. Removed items appear here.");
                    }
                    // The rows' places, for the ring kept after A (ADR 0302).
                    let words = search.to_lowercase();
                    for (place, item) in stock_shown(view, filter, &words).enumerate() {
                        let source = egui::Id::new(("lab-stock-item", item.index));
                        // A drag takes one copy: what it carries has no count.
                        let count = copies_words(item.quantity)
                            .filter(|_| !context.is_being_dragged(source));
                        let mut pressed = false;
                        let row = pressable(ui, |ui| egui::Frame::new()
                            .fill(colour(palette::ROW))
                            .inner_margin(6)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let fit = step_response(ui, "FIT", item.place_refusal);
                                    if fit.clicked() {
                                        shell.lab_place(item.index, view.selected_section);
                                        // The pad's A keeps the ring on the
                                        // list, as Y does (ADR 0302).
                                        if fit.has_focus() {
                                            ring_after(
                                                context,
                                                Ringed::Stock(item.index),
                                                place,
                                                true,
                                            );
                                        }
                                    }
                                    let contents = |ui: &mut Ui| {
                                        ui.set_width((ui.available_width() - 2.0).max(60.0));
                                        ui.vertical(|ui| {
                                            ui.horizontal(|ui| {
                                                stock_label(ui, item, count.as_deref());
                                            });
                                            if !item.detail.is_empty() {
                                                label(
                                                    ui,
                                                    &type_ramp::FOOTNOTE,
                                                    if item.damaged {
                                                        palette::MONEY_NEG
                                                    } else {
                                                        palette::TEXT_MUTED
                                                    },
                                                    &item.detail,
                                                );
                                            }
                                        });
                                    };
                                    let response = if item.draggable && view.distribution.is_none()
                                    {
                                        drag_source(
                                            ui,
                                            source,
                                            LabDrag::Stock(item.index),
                                            contents,
                                        )
                                    } else {
                                        ui.scope(contents).response
                                    };
                                    pressed = response.clicked();
                                    let hint = item.place_detail.as_deref().unwrap_or(
                                        "Double-click to fit into the selected section, or drag onto a section or empty critical.",
                                    );
                                    // Y on either of the row's stops fits it
                                    // (ADR 0302); a dark FIT's stop is its
                                    // explaining one.
                                    let stand = if item.place_refusal.is_some() {
                                        fit.id.with("explained")
                                    } else {
                                        fit.id
                                    };
                                    ringed(
                                        context,
                                        &[stand, fit.id, response.id],
                                        Ringed::Stock(item.index),
                                    );
                                    if context
                                        .memory(egui::Memory::focused)
                                        .is_some_and(|f| [stand, fit.id, response.id].contains(&f))
                                    {
                                        crate::pad_badges::lab_badge(
                                            ui.painter(),
                                            fit.rect,
                                            crate::pad::PadButton::North,
                                        );
                                    }
                                    // A drag source takes the focus and Enter does
                                    // nothing on it; it says what it is instead.
                                    let response = ui::follow_focus(response);
                                    if response.has_focus() {
                                        // What a drag would show section by
                                        // section, as lines.
                                        let mut text = format!(
                                            "{}\n{}",
                                            item.label,
                                            item.place_detail.as_deref().unwrap_or(
                                                "FIT puts it in the selected section.",
                                            )
                                        );
                                        let fits: Vec<_> = view
                                            .sections
                                            .iter()
                                            .filter(|section| {
                                                item.section_refusals
                                                    .get(section.index)
                                                    .is_some_and(Option::is_none)
                                            })
                                            .map(|section| section.name)
                                            .collect();
                                        if !fits.is_empty() {
                                            text += &format!("\nFits: {}", fits.join(", "));
                                        }
                                        for section in &view.sections {
                                            if let Some(Some(refusal)) =
                                                item.section_refusals.get(section.index)
                                            {
                                                text += &format!("\n{}: {refusal}", section.name);
                                            }
                                        }
                                        response.show_tooltip_text(text);
                                    }
                                    response.on_hover_text(hint);
                                });
                            }));
                        // Two clicks do what FIT does, and where FIT is dark
                        // the refusal is the bar's.
                        if twice(
                            context,
                            source.with(&item.label),
                            pressed || row.response.clicked(),
                        ) {
                            shell.lab_place(item.index, view.selected_section);
                        }
                        ui.add_space(4.0);
                    }
                    if let Some(LabDrag::Installed { .. }) =
                        egui::DragAndDrop::payload::<LabDrag>(context).as_deref()
                    {
                        let rect = ui.clip_rect();
                        ui.painter().rect_stroke(
                            rect,
                            3.0,
                            egui::Stroke::new(2.0, colour(palette::AMBER_BRIGHT)),
                            egui::StrokeKind::Inside,
                        );
                        let response = ui.interact(
                            rect,
                            egui::Id::new("lab-return-stock"),
                            egui::Sense::hover(),
                        );
                        if let Some(payload) = response.dnd_release_payload::<LabDrag>() {
                            if let LabDrag::Installed { section, slot } = *payload {
                                remove_part(shell, section, slot);
                            }
                        }
                    }
                    if !view.refit_offers.is_empty() {
                        ui.add_space(12.0);
                        section_label(ui, "Refit kits for sale");
                        muted(
                            ui,
                            if view.pending {
                                "Accept or discard the work before buying kits."
                            } else {
                                "Kit purchase now; fitting charge on accept."
                            },
                        );
                        for kit in &view.refit_offers {
                            ui.horizontal(|ui| {
                                if step(ui, &format!("BUY · {}", money(kit.price)), kit.refusal) {
                                    shell.buy_lab_refit(kit.index);
                                }
                                label(ui, &type_ramp::BODY_SMALL, palette::TEXT, kit.label);
                                if let Some(count) = copies_words(kit.quantity) {
                                    label(ui, &type_ramp::BODY_SMALL, palette::TEXT, &count);
                                }
                            });
                            if let Some(reason) = kit.refusal.filter(|_| !view.pending) {
                                muted(ui, reason);
                            }
                        }
                    }
                });
            ui::pad_panel(ui, "lab-stock", stock.inner_rect);
        });
    });
    // Centre x624..1296 is reserved for the renderer. Section cards dock on
    // either side and never substitute a toolkit silhouette for the model.
    for (column, indices) in [(624.0, [0, 3, 5, 7]), (1096.0, [2, 1, 4, 6])] {
        region(
            context,
            &format!("lab-sections-{column}"),
            column,
            200.0,
            |ui| {
                for index in indices {
                    if let Some(section) = view.sections.get(index) {
                        let card = pressable(ui, |ui| {
                            lab_panel(ui, "", |ui| {
                                ui.set_min_height(theme::mechlab::SECTION_CARD_HEIGHT - 34.0);
                                let name = ui.selectable_label(
                                    view.selected_section == index,
                                    section.name.to_uppercase(),
                                );
                                if name.clicked() {
                                    shell.select_lab_section(index);
                                }
                                ringed(context, &[name.id], Ringed::Section(index));
                                data(
                                    ui,
                                    &format!(
                                        "{} / {}",
                                        section.front + section.rear.max(0),
                                        section.armour_max
                                    ),
                                );
                                muted(ui, "ARMOUR");
                                data(ui, &format!("{}", section.internal));
                                muted(ui, "INTERNAL");
                                let filled = section
                                    .criticals
                                    .iter()
                                    .filter(|c| c.active && c.code != 0)
                                    .count();
                                muted(
                                    ui,
                                    &format!(
                                        "{filled} / {} criticals",
                                        section.criticals.iter().filter(|c| c.active).count()
                                    ),
                                );
                                let (rack, _) = ui.allocate_exact_size(
                                    egui::vec2(ui.available_width(), 6.0),
                                    egui::Sense::hover(),
                                );
                                let slots: Vec<_> =
                                    section.criticals.iter().filter(|c| c.active).collect();
                                let cell = rack.width() / slots.len().max(1) as f32;
                                for (i, critical) in slots.iter().enumerate() {
                                    let rect = egui::Rect::from_min_size(
                                        rack.min + egui::vec2(i as f32 * cell, 0.0),
                                        egui::vec2((cell - 2.0).max(1.0), 6.0),
                                    );
                                    ui.painter().rect_filled(
                                        rect,
                                        1.0,
                                        colour(if critical.code == 0 {
                                            palette::STROKE_GLASS
                                        } else {
                                            category_colour(critical.category)
                                        }),
                                    );
                                }
                            })
                        });
                        // The whole card is the button its name is; the name
                        // stays the pad's stop.
                        if card.response.clicked() {
                            shell.select_lab_section(index);
                        }
                        let pointed = card.response.hovered();
                        let card = card.inner;
                        if pointed {
                            ui.painter().rect_stroke(
                                card.rect,
                                0.0,
                                egui::Stroke::new(1.0, colour(palette::STROKE_CONTROL)),
                                egui::StrokeKind::Inside,
                            );
                        }
                        drop_into_section(&card, shell, view, index);
                        bumper_badges(
                            ui.painter(),
                            view,
                            index,
                            crate::pad_badges::inside(context, card.rect),
                        );
                        #[cfg(test)]
                        context.data_mut(|d| {
                            d.insert_temp(egui::Id::new(("lab-card-rect", index)), card.rect)
                        });
                        ui.add_space(8.0);
                    }
                }
                // Both columns of cards are the one panel.
                ui::pad_panel(ui, "lab-sections", ui.min_rect());
            },
        );
    }
    region(context, "lab-right", 1328.0, 560.0, |ui| {
        // **The column scrolls above the bar** (ADR 0295): a section of
        // reserved slots, both kinds' rows, a career's funds and a notice
        // are taller than the room at 1280 by 720 (1080 points). Every row
        // is a control or beside one, so the pad's walk scrolls it. The
        // weapon groups stand under it, outside the scroll.
        let foot = context.screen_rect().bottom() - theme::frame::BOTTOM_BAR - 8.0;
        let strip = foot - GROUPS_STRIP;
        let room = (strip - 8.0 - ui.min_rect().top()).max(120.0);
        let mut first_off = None;
        let scroll = egui::ScrollArea::vertical()
            .id_salt("lab-right-scroll")
            .max_height(room)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let _card = lab_panel(
                    ui,
                    view.sections
                        .get(view.selected_section)
                        .map_or("Selected section", |s| s.name),
                    |ui| {
                        if let Some(section) = view.sections.get(view.selected_section) {
                            for (side, title, value, base) in [
                                (ArmourSide::Front, "FRONT", section.front, 0),
                                (ArmourSide::Rear, "REAR", section.rear, 2),
                            ] {
                                ui.horizontal(|ui| {
                                    muted(ui, title);
                                    if let Some(by) = value_steps(
                                        ui,
                                        [
                                            section.armour_refusals[base],
                                            section.armour_refusals[base + 1],
                                        ],
                                        |ui| data(ui, &format!("{value:>3}")),
                                    ) {
                                        shell.lab_armour(section.index, side, by);
                                    }
                                });
                            }
                            ui.add_space(8.0);
                            first_off = critical_grid(ui, shell, view);
                        }
                    },
                );
                #[cfg(test)]
                right_card(ui, "section", _card.rect);
                ui.add_space(8.0);
                if view.distribution.is_none() {
                    let _card = lab_panel(ui, "", |ui| {
                        whole_mech_title(ui, view);
                        whole_mech_row(ui, |ui| {
                            muted(ui, "WALK");
                            if let Some(by) = value_steps(ui, view.movement_refusals, |ui| {
                                data(
                                    ui,
                                    &format!("{} · engine {}", view.movement, view.engine_rating),
                                );
                            }) {
                                shell.lab_movement(view.movement + by);
                            }
                            if step(
                                ui,
                                if view.alternate_engine {
                                    "FIT STANDARD"
                                } else {
                                    "FIT XL"
                                },
                                view.engine_refusal.as_deref(),
                            ) {
                                shell.lab_engine_type(!view.alternate_engine);
                            }
                        });
                        // The whole lab shut is said once, under the
                        // armour and the structure where they stand.
                        let kinds = view.sink_switch || view.ferro_fibrous || view.endo_steel;
                        if let Some(reason) = view
                            .engine_refusal
                            .as_deref()
                            .filter(|why| !kinds || Some(*why) != view.edit_refusal)
                        {
                            muted(ui,reason);
                        }
                        let narrow = ui.available_width() < NARROW_CARD;
                        whole_mech_row(ui, |ui| {
                            muted(ui, "ARMOUR SPACE");
                            if let Some(by) = value_steps(ui, view.allowance_refusals, |ui| {
                                whole_mech_value(
                                    ui,
                                    narrow,
                                    &format!("{:.1} T", view.armour_allowance as f32 / 100.0),
                                );
                            }) {
                                shell.lab_armour_allowance(by);
                            }
                            muted(
                                ui,
                                if view.double_heat_sinks {
                                    "DOUBLE SINKS"
                                } else {
                                    "SINGLE SINKS"
                                },
                            );
                            // A design's lab sets the kind here (ADR 0285); a
                            // career's lab fits a kit from its inventory.
                            if view.sink_switch
                                && step(
                                    ui,
                                    if view.double_heat_sinks {
                                        "TO SINGLES"
                                    } else {
                                        "TO DOUBLES"
                                    },
                                    view.sink_refusal,
                                )
                            {
                                shell.lab_heat_sinks(!view.double_heat_sinks);
                            }
                        });
                        kinds_line(ui, shell, view);
                        let cost_id = egui::Id::new(COST_DETAILS_OPEN);
                        let pass = context.cumulative_pass_nr();
                        // Open until closed, as before; B closes it too
                        // (`lab_back`), and while it is up it holds the pad.
                        let mut open = context
                            .data(|d| d.get_temp::<(bool, u64)>(cost_id))
                            .is_some_and(|(open, _)| open);
                        whole_mech_row(ui, |ui| {
                            let fill =
                                step_response(ui, "ALLOCATE REMAINING ARMOUR", view.fill_refusal);
                            if fill.clicked() {
                                shell.lab_fill_armour();
                            }
                            if view.fill_refusal.is_none() {
                                fill.on_hover_text(FILL_ARMOUR_HINT);
                            }
                            if ui.small_button("COST DETAILS").clicked() {
                                open = true;
                            }
                        });
                        let shown = egui::Window::new("Fitting costs")
                            .open(&mut open)
                            .collapsible(false)
                            .resizable(false)
                            .default_width(440.0)
                            .show(context, |ui| {
                                body(ui, view.cost_note);
                            });
                        if let Some(shown) = shown {
                            ui::hold_pad(context, ui::PadHold::Layer(shown.response.layer_id));
                        }
                        context.data_mut(|d| d.insert_temp(cost_id, (open, pass)));
                    });
                    #[cfg(test)]
                    right_card(ui, "whole", _card.rect);
                }
                ui.add_space(8.0);
                if view.shows_balance {
                    bay_detail::cash_summary(
                        ui,
                        "WORK",
                        view.balance,
                        view.charge,
                        view.balance_after,
                    );
                }
                if let Some(reason) = view.accept_refusal {
                    label(ui, &type_ramp::BODY_SMALL, palette::MONEY_NEG, reason);
                }
            });
        // From the first part that comes off, where the column has one, so
        // RT and X strip it (ADR 0302).
        match first_off {
            Some(part) => ui::pad_panel_from(ui, "lab-right", scroll.inner_rect, part),
            None => ui::pad_panel(ui, "lab-right", scroll.inner_rect),
        }
        ui.add_space((strip - ui.cursor().top()).max(8.0));
        // The column's own width, whatever a long row above asked for.
        let width = 560.0 * context.screen_rect().width() / 1920.0;
        let groups = egui::Frame::new()
            .fill(colour(palette::PANEL_GLASS))
            .stroke(egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)))
            .inner_margin(egui::Margin::symmetric(24, 12))
            .show(ui, |ui| {
                ui.set_width(width - 50.0);
                ui.set_height(GROUPS_STRIP - 26.0);
                groups_strip(ui, shell, view);
            })
            .response;
        // One panel of the pad's with the column over it.
        ui::pad_panel(ui, "lab-right", groups.rect);
        #[cfg(test)]
        right_card(ui, "groups", groups.rect);
        #[cfg(test)]
        context.data_mut(|d| d.insert_temp(egui::Id::new("lab-right-column"), scroll.inner_rect));
    });
    discard_question(context, shell, view);
    settle_ring(context, view.selected_section, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input_frame(
        context: &egui::Context,
        shell: &mut Shell,
        archive: &Archive,
        events: Vec<egui::Event>,
    ) {
        let _ = context.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1920.0, 1080.0),
                )),
                events,
                ..Default::default()
            },
            |context| {
                super::super::draw(context, shell, archive, &mut None, &mut None);
            },
        );
    }

    fn drag_between(
        context: &egui::Context,
        shell: &mut Shell,
        archive: &Archive,
        start: egui::Pos2,
        end: egui::Pos2,
    ) {
        let pointer = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![egui::Event::PointerMoved(start)],
            vec![pointer(start, true)],
            vec![egui::Event::PointerMoved(start + egui::vec2(12.0, 0.0))],
            vec![egui::Event::PointerMoved(end)],
            vec![],
            vec![pointer(end, false)],
            vec![],
        ] {
            input_frame(context, shell, archive, events);
        }
    }

    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn inventory_drag_fits_all_criticals_returns_the_item_and_refuses_invalid_drops() {
        use mercs_campaign::career::{Item, ItemClass};
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut shell = Shell::new(mercs_shell::saves::SaveStore::new(
            std::env::temp_dir().join(format!("mercs-lab-drag-{}", std::process::id())),
        ));
        shell.new_career();
        shell.form.unit_name = "Drag test".into();
        shell.form.player_name = "Kell".into();
        shell.found_company(&archive);
        shell.finish_cinematic();
        for (class, catalog_index) in [(ItemClass::Ammunition, 0), (ItemClass::Equipment, 6)] {
            shell.career.as_mut().unwrap().inventory.push(Item {
                class,
                catalog_index,
                value: 10_000,
                installed: None,
                damaged: false,
            });
        }
        shell.career.as_mut().unwrap().inventory.push(Item {
            class: ItemClass::Weapon,
            catalog_index: 0,
            value: mercs_campaign::catalog::SHELL_WEAPONS[0].purchase_value,
            installed: None,
            damaged: false,
        });
        shell.select_tab(mercs_shell::Tab::MechLab);
        shell.choose_lab_mech(shell.selection.mech);
        shell.select_lab_section(4);
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        context.data_mut(|d| d.insert_temp(egui::Id::new("lab-stock-search"), "LRM 20".to_owned()));
        for _ in 0..3 {
            input_frame(&context, &mut shell, &archive, vec![]);
        }
        let before = shell.mechlab_view(&archive);
        let item = before.inventory.last().unwrap();
        assert_eq!(item.place_refusal, None);
        assert!(
            item.destinations.len() > 1,
            "exercise a real multi-critical weapon"
        );
        let source = context
            .read_response(egui::Id::new(("lab-stock-item", item.index)))
            .unwrap()
            .rect
            .center();
        let (section, slot) = item.destinations[0];
        let target = context
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("lab-slot-rect", section, slot))))
            .unwrap()
            .center();
        let head = context
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("lab-card-rect", 0_usize))))
            .unwrap()
            .center();
        assert!(item.section_refusals[0].is_some());
        drag_between(&context, &mut shell, &archive, source, head);
        assert_eq!(
            shell.mechlab_view(&archive),
            before,
            "refused drop must preserve config, inventory and cost"
        );
        drag_between(
            &context,
            &mut shell,
            &archive,
            source,
            egui::pos2(960.0, 990.0),
        );
        assert_eq!(
            shell.mechlab_view(&archive),
            before,
            "dropping outside a destination cancels"
        );
        drag_between(&context, &mut shell, &archive, source, target);
        let fitted = shell.mechlab_view(&archive);
        assert_eq!(fitted.inventory.len() + 1, before.inventory.len());
        for &(section, slot) in &item.destinations {
            assert_ne!(fitted.sections[section].criticals[slot].code, 0);
            assert_eq!(
                fitted.sections[section].criticals[slot].category,
                LabCategory::Missile
            );
        }
        let installed = context
            .read_response(egui::Id::new(("lab-installed", section, slot)))
            .unwrap()
            .rect
            .center();
        drag_between(&context, &mut shell, &archive, installed, source);
        let returned = shell.mechlab_view(&archive);
        assert_eq!(returned.inventory.len(), before.inventory.len());
        for &(section, slot) in &item.destinations {
            assert_eq!(returned.sections[section].criticals[slot].code, 0);
        }
        for (name, category) in [
            ("LRM 20 ammo", LabCategory::Missile),
            ("Jump jet", LabCategory::Equipment),
        ] {
            let view = shell.mechlab_view(&archive);
            let stock = view.inventory.iter().find(|i| i.label == name).unwrap();
            let section = stock
                .section_refusals
                .iter()
                .position(Option::is_none)
                .unwrap();
            shell.select_lab_section(section);
            context.data_mut(|d| d.insert_temp(egui::Id::new("lab-stock-search"), name.to_owned()));
            for _ in 0..3 {
                input_frame(&context, &mut shell, &archive, vec![]);
            }
            let before = shell.mechlab_view(&archive);
            let stock = before.inventory.iter().find(|i| i.label == name).unwrap();
            assert_eq!(stock.category, category);
            let source = context
                .read_response(egui::Id::new(("lab-stock-item", stock.index)))
                .unwrap()
                .rect
                .center();
            let (section, slot) = stock.destinations[0];
            let target = context
                .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("lab-slot-rect", section, slot))))
                .unwrap()
                .center();
            drag_between(&context, &mut shell, &archive, source, target);
            let fitted = shell.mechlab_view(&archive);
            assert_eq!(fitted.inventory.len() + 1, before.inventory.len());
            assert_eq!(fitted.sections[section].criticals[slot].category, category);
            let source_installed = context
                .read_response(egui::Id::new(("lab-installed", section, slot)))
                .unwrap()
                .rect
                .center();
            drag_between(&context, &mut shell, &archive, source_installed, source);
            assert_eq!(
                shell.mechlab_view(&archive).inventory.len(),
                before.inventory.len()
            );
        }
    }

    /// Every text the pass has drawn so far, and where.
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

    /// **The lab's weapon groups panel** (tester feedback item 23), on the
    /// founding company's Mech at 1920 by 1080: a press on a mode puts its
    /// group in group fire, a press on a weapon's cell puts it in that group
    /// or takes it out (Enhanced's rules, item 29),
    /// ACCEPT keeps both at no charge, and the panel names each weapon.
    /// With the most weapons a Mech can fit (fourteen) its rows scroll and
    /// the column still ends above the bottom bar.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_weapon_groups_panel_sets_groups_and_modes_and_fits_its_column() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let archive = Archive::open(bytes).unwrap();
        let mut shell = Shell::new(mercs_shell::saves::SaveStore::new(
            std::env::temp_dir().join(format!("mercs-lab-groups-{}", std::process::id())),
        ));
        shell.new_career();
        shell.form.unit_name = "Lab groups test".into();
        shell.form.player_name = "Kell".into();
        shell.found_company(&archive);
        shell.finish_cinematic();
        shell.select_tab(mercs_shell::Tab::MechLab);
        shell.choose_lab_mech(shell.selection.mech);
        let balance = shell.career.as_ref().unwrap().balance;
        let fitted = shell.mechlab_view(&archive).weapons;
        assert!(fitted.len() >= 2, "the founding Mech is armed: {fitted:?}");
        assert!(fitted.iter().all(|w| w.group == 0), "{fitted:?}");

        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let mut notice = None;
        let mut effect = None;
        let mut frame = |shell: &mut Shell, events| {
            let mut texts = Vec::new();
            let _ = context.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1920.0, 1080.0),
                    )),
                    events,
                    ..Default::default()
                },
                |context| {
                    super::super::draw(context, shell, &archive, &mut notice, &mut effect);
                    texts = drawn(context);
                },
            );
            texts
        };
        let mut click = |shell: &mut Shell, at: egui::Pos2| {
            let pointer = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(shell, vec![egui::Event::PointerMoved(at)]);
            frame(shell, vec![pointer(true)]);
            frame(shell, vec![pointer(false)]);
            frame(shell, Vec::new())
        };
        let mut texts = Vec::new();
        for _ in 0..3 {
            texts = click(&mut shell, egui::pos2(4.0, 4.0));
        }
        let at = |texts: &[(String, egui::Rect)], words: &str, nth: usize| {
            texts
                .iter()
                .filter(|(said, _)| said == words)
                .nth(nth)
                .map(|(_, rect)| rect.center())
                .unwrap_or_else(|| panic!("no {words} ({nth}) drawn"))
        };
        // Closed: the button and its line, and the column as it was,
        // its funds above the bar.
        let said = |texts: &[(String, egui::Rect)], words: &str| {
            texts.iter().any(|(said, _)| said == words)
        };
        assert!(said(&texts, "WEAPON GROUPS"), "the button");
        assert!(
            said(&texts, &format!("G1 {}", fitted.len())) && said(&texts, "all chain fire"),
            "the groups beside it"
        );
        assert!(!said(&texts, "FIRE MODE"), "the window waits to be opened");
        let bar = texts
            .iter()
            .find(|(said, _)| said.starts_with("ACCEPT"))
            .map(|(_, rect)| rect.top())
            .expect("the bar's ACCEPT");
        let funds = texts
            .iter()
            .filter(|(said, rect)| said == "FUNDS" && rect.left() >= 1328.0)
            .map(|(_, rect)| rect.bottom())
            .fold(0.0, f32::max);
        assert!(
            funds > 0.0 && funds + 40.0 < bar,
            "the funds end at {funds}, the bar is at {bar}"
        );
        // Open: each fitted weapon is named, on the screen.
        let texts = click(&mut shell, at(&texts, "WEAPON GROUPS", 0));
        assert!(said(&texts, "FIRE MODE") && said(&texts, "Weapon groups"));
        for weapon in &fitted {
            assert!(
                texts.iter().any(|(said, rect)| *said == weapon.label
                    && rect.bottom() < bar
                    && rect.right() < 1920.0),
                "{} is named in the window",
                weapon.label
            );
        }
        // The third mode: group 3 to group fire.
        let texts = click(&mut shell, at(&texts, "CHAIN", 2));
        let view = shell.mechlab_view(&archive);
        assert_eq!(view.group_fire, [false, false, true, false, false]);
        assert!(
            texts.iter().any(|(said, _)| said == "GROUP"),
            "it reads GROUP now"
        );
        // The second weapon's G3 cell (a row of cells a weapon, in order).
        // Under Enhanced's rules each cell is a toggle (item 29): G3 puts
        // the weapon in group 3 too, then G1 takes it out of group 1.
        let texts = click(&mut shell, at(&texts, "G3", 1));
        let view = shell.mechlab_view(&archive);
        assert!(view.shared_groups, "Enhanced's rules");
        assert_eq!(
            view.weapons.iter().map(|w| w.groups).collect::<Vec<_>>()[..2],
            [0b1, 0b101],
            "groups 1 and 3"
        );
        let _ = click(&mut shell, at(&texts, "G1", 1));
        let view = shell.mechlab_view(&archive);
        assert_eq!(
            view.weapons.iter().map(|w| w.group).collect::<Vec<_>>()[..2],
            [0, 2]
        );
        assert_eq!(view.weapons[1].groups, 0b100, "group 3 alone");
        assert!(view.pending && view.charge == 0);
        shell.accept_mechlab();
        let career = shell.career.as_ref().unwrap();
        assert_eq!(career.balance, balance, "nothing charged");
        assert_eq!(
            career.hangar[0].group_fire,
            [false, false, true, false, false]
        );
        assert_eq!(career.hangar[0].config.weapons[1].constructor_selector(), 2);

        // Fourteen weapons, the most a Mech fits: the window's rows
        // scroll, the window stays on the screen above the bar, and the
        // column behind it is as it was.
        let owned = &mut shell.career.as_mut().unwrap().hangar[0].config;
        while owned.weapons.len() < 14 {
            let mut more = owned.weapons[0].clone();
            more.instance = owned.weapons.len() as u32 + 1;
            owned.weapons.push(more);
        }
        // Through the owned Mechs' list, as the tab opens the lab.
        shell.select_tab(mercs_shell::Tab::MechLab);
        let _ = click(&mut shell, egui::pos2(4.0, 4.0));
        shell.choose_lab_mech(0);
        let mut texts = Vec::new();
        for _ in 0..3 {
            texts = click(&mut shell, egui::pos2(4.0, 4.0));
        }
        assert_eq!(shell.mechlab_view(&archive).weapons.len(), 14);
        assert!(!said(&texts, "FIRE MODE"), "closed with the Mech's list");
        let texts = click(&mut shell, at(&texts, "WEAPON GROUPS", 0));
        let rows: Vec<_> = texts
            .iter()
            .filter(|(said, _)| said == "G5")
            .map(|(_, rect)| *rect)
            .collect();
        assert!(
            (8..14).contains(&rows.len()),
            "{} of fourteen rows shown, the rest scrolled",
            rows.len()
        );
        let lowest = rows.iter().map(egui::Rect::bottom).fold(0.0, f32::max);
        assert!(
            lowest + 12.0 < bar,
            "the window ends at {lowest}, the bar at {bar}"
        );
        let funds_now = texts
            .iter()
            .filter(|(said, rect)| said == "FUNDS" && rect.left() >= 1328.0)
            .map(|(_, rect)| rect.bottom())
            .fold(0.0, f32::max);
        assert_eq!(funds_now, funds, "the column did not move");
        println!(
            "the funds end at {funds:.0}, the window's rows at {lowest:.0}, the bar at {bar:.0}"
        );
    }

    /// Whether `words` are drawn whole where a player sees them: inside the
    /// clip they are drawn under and the screen.
    fn in_sight(context: &egui::Context, words: &str) -> bool {
        fn holds(shape: &egui::Shape, words: &str, seen: egui::Rect) -> bool {
            match shape {
                egui::Shape::Text(text) => {
                    text.galley.job.text == words
                        && seen.contains_rect(text.galley.rect.translate(text.pos.to_vec2()))
                }
                egui::Shape::Vec(shapes) => shapes.iter().any(|s| holds(s, words, seen)),
                _ => false,
            }
        }
        let screen = context.screen_rect();
        let mut layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
        layers.push(egui::LayerId::background());
        context.graphics(|graphics| {
            layers.iter().any(|layer| {
                graphics.get(*layer).is_some_and(|list| {
                    list.all_entries()
                        .any(|c| holds(&c.shape, words, c.clip_rect.intersect(screen)))
                })
            })
        })
    }

    /// The lab's states its layout is held in: the founding Mech; the
    /// fullest one (both kits' reserved slots, fourteen weapons over the
    /// five groups, each in group fire, the longest name, a refused edit);
    /// that one aboard; its working copy as a design; a design with both
    /// kinds standard, open and (every slot taken) refused; an assault
    /// Mech's design, whose armour points take three digits; and a career's
    /// lab that has just refused an edit in its longest words, with work
    /// pending at a price of seven figures it cannot pay.
    fn lab_states(archive: &Archive) -> Vec<(&'static str, Shell)> {
        use mercs_campaign::career::{Item, ItemClass};
        let store = |name: &str| {
            mercs_shell::saves::SaveStore::new(
                std::env::temp_dir().join(format!("mercs-lab-sight-{name}-{}", std::process::id())),
            )
        };
        let founded = |name: &str| {
            let mut shell = Shell::new(store(name));
            shell.new_career();
            shell.form.unit_name = "Sight test".into();
            shell.form.player_name = "Kell".into();
            shell.found_company(archive);
            shell.finish_cinematic();
            shell.select_tab(mercs_shell::Tab::MechLab);
            shell.choose_lab_mech(shell.selection.mech);
            shell
        };
        let full = |name: &str| {
            let mut shell = founded(name);
            shell.career.as_mut().unwrap().balance = 99_000_000;
            for catalog_index in [8, 7] {
                shell.career.as_mut().unwrap().inventory.push(Item {
                    class: ItemClass::Equipment,
                    catalog_index,
                    value: 10_000,
                    installed: None,
                    damaged: false,
                });
            }
            shell.discard_mechlab();
            shell.choose_lab_mech(0);
            for kit in ["Endo steel", "Ferro-fibrous armour"] {
                let view = shell.mechlab_view(archive);
                let at = view
                    .inventory
                    .iter()
                    .find(|i| i.label == kit)
                    .unwrap()
                    .index;
                shell.lab_place(at, 0);
            }
            shell.accept_mechlab();
            let career = shell.career.as_mut().unwrap();
            let mech = &mut career.hangar[0];
            while mech.config.weapons.len() < 14 {
                let mut more = mech.config.weapons[0].clone();
                more.instance = mech.config.weapons.len() as u32 + 1;
                mech.config.weapons.push(more);
            }
            for (n, weapon) in mech.config.weapons.iter_mut().enumerate() {
                weapon.mount_metadata = (n as u32 % 5) << 8;
            }
            mech.group_fire = [true; 5];
            let identity = mech.identity.unwrap();
            career
                .rename_mech(identity, "WANDERING MOUNTAIN WOLF")
                .unwrap();
            shell.select_tab(mercs_shell::Tab::MechLab);
            shell.choose_lab_mech(0);
            shell
        };
        let fullest_section = |shell: &mut Shell| {
            let view = shell.mechlab_view(archive);
            let section = view
                .sections
                .iter()
                .max_by_key(|s| {
                    s.criticals
                        .iter()
                        .filter(|c| c.active && c.code != 0)
                        .count()
                })
                .unwrap();
            let (section, slot) = (
                section.index,
                section
                    .criticals
                    .iter()
                    .find(|c| c.reserved)
                    .map(|c| c.slot),
            );
            shell.select_lab_section(section);
            if let Some(slot) = slot {
                shell.lab_remove(section, slot);
            }
        };
        let plain = founded("plain");
        let mut fullest = full("fullest");
        fullest_section(&mut fullest);
        let mut aboard = full("aboard");
        aboard.discard_mechlab();
        let career = aboard.career.as_mut().unwrap();
        career.deployment.depart("ABOARD".into()).unwrap();
        aboard.choose_lab_mech(0);
        fullest_section(&mut aboard);
        let mech = fullest.career.as_ref().unwrap().hangar[0].clone();
        let mut design = Shell::design_lab(store("design"), mech, Vec::new(), "YOU", "stock");
        fullest_section(&mut design);
        // A lean design: both kinds standard, room for either.
        let mech = plain.career.as_ref().unwrap().hangar[0].clone();
        let standard =
            Shell::design_lab(store("standard"), mech.clone(), Vec::new(), "YOU", "stock");
        // And one with a single heat sink in every empty slot: no room.
        let mut packed = mech;
        for piece in &mut packed.config.pieces {
            let count = piece.critical_slot_count as usize;
            for code in piece.critical_slots.iter_mut().take(count) {
                if *code == 0 {
                    *code = 8001;
                }
            }
        }
        let refused = Shell::design_lab(store("refused"), packed, Vec::new(), "YOU", "stock");
        let view = refused.mechlab_view(archive);
        assert!(view.armour_refusal.is_some() && view.structure_refusal.is_some());
        let mut heavy = plain.career.as_ref().unwrap().hangar[0].clone();
        heavy.config =
            mercs_campaign::progression::ResourceSource::mek(archive, "atl01std").unwrap();
        "atl".clone_into(&mut heavy.chassis_key);
        "atl01std".clone_into(&mut heavy.designation);
        let heavy = Shell::design_lab(store("heavy"), heavy, Vec::new(), "YOU", "stock");
        assert!(heavy.mechlab_view(archive).armour_points >= 100);
        let mut told = founded("told");
        for catalog_index in [8, 7] {
            told.career.as_mut().unwrap().inventory.push(Item {
                class: ItemClass::Equipment,
                catalog_index,
                value: 10_000,
                installed: None,
                damaged: false,
            });
        }
        told.discard_mechlab();
        told.choose_lab_mech(0);
        for kit in ["Endo steel", "Ferro-fibrous armour"] {
            let view = told.mechlab_view(archive);
            let at = view.inventory.iter().find(|i| i.label == kit).unwrap();
            told.lab_place(at.index, 0);
        }
        let view = told.mechlab_view(archive);
        assert!(view.charge >= 1_000_000 && view.accept_refusal.is_some());
        let (section, slot) = view
            .sections
            .iter()
            .find_map(|s| {
                let ferro = |c: &&mercs_shell::shell::CriticalLine| {
                    c.reserved && c.label.starts_with("Ferro")
                };
                Some((s.index, s.criticals.iter().find(ferro)?.slot))
            })
            .unwrap();
        told.select_lab_section(section);
        told.lab_remove(section, slot);
        vec![
            ("founding", plain),
            ("fullest", fullest),
            ("aboard", aboard),
            ("design", design),
            ("design-standard", standard),
            ("design-refused", refused),
            ("heavy", heavy),
            ("refused-edit", told),
        ]
    }

    /// Every text of the pass, its place, and whether all of it shows.
    fn shown(context: &egui::Context) -> Vec<(String, egui::Rect, bool)> {
        fn walk(shape: &egui::Shape, seen: egui::Rect, out: &mut Vec<(String, egui::Rect, bool)>) {
            match shape {
                egui::Shape::Text(text) => {
                    let rect = text.galley.rect.translate(text.pos.to_vec2());
                    out.push((text.galley.job.text.clone(), rect, seen.contains_rect(rect)));
                }
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        walk(shape, seen, out);
                    }
                }
                _ => {}
            }
        }
        let screen = context.screen_rect();
        let mut layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
        // The bar's layer, once whether the memory lists it or not.
        layers.retain(|layer| *layer != egui::LayerId::background());
        layers.push(egui::LayerId::background());
        let mut out = Vec::new();
        context.graphics(|graphics| {
            for layer in layers {
                if let Some(list) = graphics.get(layer) {
                    for c in list.all_entries() {
                        walk(&c.shape, c.clip_rect.intersect(screen), &mut out);
                    }
                }
            }
        });
        out
    }

    /// Each text's baseline, by its words, for the card `inside`.
    fn baselines(context: &egui::Context, inside: egui::Rect) -> Vec<(String, f32)> {
        fn walk(shape: &egui::Shape, inside: egui::Rect, out: &mut Vec<(String, f32)>) {
            match shape {
                egui::Shape::Text(text) => {
                    let row = text.galley.rows.first();
                    if let Some((row, glyph)) = row.and_then(|r| Some((r, r.glyphs.first()?)))
                        && inside.contains(text.pos)
                    {
                        let at = text.pos.y + row.pos.y + glyph.pos.y;
                        out.push((text.galley.job.text.clone(), at));
                    }
                }
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        walk(shape, inside, out);
                    }
                }
                _ => {}
            }
        }
        let layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
        let mut out = Vec::new();
        context.graphics(|graphics| {
            for list in layers.iter().filter_map(|layer| graphics.get(*layer)) {
                for c in list.all_entries() {
                    walk(&c.shape, inside, &mut out);
                }
            }
        });
        out
    }

    /// The desktop sizes the right column and the bar are held at.
    const DESKS: [(u32, u32); 6] = [
        (1920, 1080),
        (1280, 720),
        (2560, 1440),
        (3440, 1440),
        (1920, 1200),
        (1280, 1024),
    ];

    /// **The points line stands on the WHOLE MECH title's own line** (the
    /// owner, 23 December 2026), at the card's inner right edge and on the
    /// title's baseline, clear of it, in each of [`lab_states`] at every
    /// desktop size; and the row it had is gone, COST DETAILS next under
    /// the controls. Where COST DETAILS falls is printed.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_points_line_stands_beside_the_whole_mech_title() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut wrong = Vec::new();
        for (name, mut shell) in lab_states(&archive) {
            for size in DESKS {
                let at = format!("{name} {}x{}", size.0, size.1);
                let mut host = crate::ui::UiHost::new();
                host.set_reference_height(theme::frame::HEIGHT);
                let (mut notice, mut effect) = (None, None);
                let (mut texts, mut lines) = (Vec::new(), Vec::new());
                let mut whole = egui::Rect::NOTHING;
                for _ in 0..4 {
                    host.run(size, |context| {
                        super::super::draw(context, &mut shell, &archive, &mut notice, &mut effect);
                        let id = egui::Id::new(("lab-right-card", "whole"));
                        whole = context.data(|d| d.get_temp(id)).unwrap();
                        texts = shown(context);
                        lines = baselines(context, whole);
                    });
                }
                let view = shell.mechlab_view(&archive);
                let words = format!(
                    "{} / {} points allocated",
                    view.armour_points, view.armour_points_allowed
                );
                let find = |words: &str| {
                    let mut all = texts.iter().filter(|(said, ..)| said == words);
                    (all.next().map(|t| (t.1, t.2)), all.count())
                };
                let base = |words: &str| lines.iter().find(|l| l.0 == words).map(|l| l.1);
                let (Some((title, _)), (Some((points, seen)), 0)) =
                    (find("WHOLE MECH").0, find(&words))
                else {
                    wrong.push(format!("{at}: no title, or {words:?} not once"));
                    continue;
                };
                let edge = whole.right() - 25.0 - points.right();
                let off = base("WHOLE MECH")
                    .zip(base(&words))
                    .map_or(f32::MAX, |(a, b)| (a - b).abs());
                if !seen || edge.abs() > 1.0 || off > 1.0 || points.left() < title.right() + 4.0 {
                    wrong.push(format!(
                        "{at}: {words:?} at {points:?}, the title {title:?}, {edge} off the edge, {off} off the baseline, shown {seen}"
                    ));
                }
                let cost = find("COST DETAILS").0;
                // ALLOCATE REMAINING ARMOUR stands on its line, in the card
                // and in sight where it is, live or dark.
                match find("ALLOCATE REMAINING ARMOUR") {
                    (Some((fill, seen)), 0)
                        if seen == cost.is_some_and(|c| c.1)
                            && fill.left() > whole.left()
                            && fill.right() < whole.right() - 24.0 => {}
                    // Scrolled out of the column together.
                    (None, 0) if cost.is_none() => {}
                    found => wrong.push(format!("{at}: the armour button {found:?}, {cost:?}")),
                }
                println!("{at}: {words:?}; COST DETAILS {:?}", cost.map(|c| c.1));
                // The hint over the slots is one line inside its card, and with
                // it COST DETAILS is in sight at the two 16:9 sizes players
                // have least room on. Aboard, the shut lab's reason takes its
                // place, and a design refused both kinds says why under them.
                let hints: Vec<_> = texts
                    .iter()
                    .filter(|(said, ..)| {
                        said.starts_with("Drop to fit") || said.starts_with("Reserved:")
                    })
                    .collect();
                let hint_fits = hints.len() == 1
                    && hints[0].1.right() <= whole.right() - 24.0
                    // A 5:4 screen's column is too narrow for it in one row.
                    && (hints[0].1.height() < 24.0 || size == (1280, 1024));
                if !hint_fits {
                    wrong.push(format!("{at}: the hint {hints:?} in {whole:?}"));
                }
                if DESKS[..2].contains(&size)
                    && !name.contains("aboard")
                    && !name.contains("refused")
                    && !cost.is_some_and(|c| c.1)
                {
                    wrong.push(format!("{at}: COST DETAILS out of sight, {cost:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// **The weapon groups' window is a grid**: at every desktop size each
    /// group's heading, its fire mode and its button on every weapon's row
    /// have one centre, five columns evenly apart, no word over another, and
    /// the window's ground hides the page behind it.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_weapon_groups_window_keeps_its_columns() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut wrong = Vec::new();
        for size in DESKS {
            let at = format!("{}x{}", size.0, size.1);
            let (_, mut shell) = lab_states(&archive).remove(0);
            shell.lab_group_fire(1, true);
            let view = shell.mechlab_view(&archive);
            assert!(view.weapons.len() > 1, "{at}: weapons to list");
            let mut host = crate::ui::UiHost::new();
            host.set_reference_height(theme::frame::HEIGHT);
            let (mut notice, mut effect) = (None, None);
            let mut texts = Vec::new();
            let mut opaque = false;
            for _ in 0..30 {
                host.run(size, |context| {
                    let pass = context.cumulative_pass_nr();
                    context.data_mut(|d| {
                        d.insert_temp(egui::Id::new(WEAPON_GROUPS_OPEN), (true, pass));
                    });
                    super::super::draw(context, &mut shell, &archive, &mut notice, &mut effect);
                    texts = shown(context);
                    let window =
                        egui::LayerId::new(egui::Order::Middle, egui::Id::new("Weapon groups"));
                    opaque = context.graphics(|g| {
                        g.get(window).is_some_and(|list| {
                            list.all_entries().any(|c| match &c.shape {
                                egui::Shape::Rect(r) => r.rect.width() > 600.0 && r.fill.a() == 255,
                                egui::Shape::Vec(all) => all.iter().any(|s| {
                                    matches!(s, egui::Shape::Rect(r)
                                        if r.rect.width() > 600.0 && r.fill.a() == 255)
                                }),
                                _ => false,
                            })
                        })
                    });
                });
            }
            let mut columns: [Vec<egui::Rect>; 5] = Default::default();
            for (group, column) in columns.iter_mut().enumerate() {
                let count = view.weapons.iter().filter(|w| w.in_group(group)).count();
                let heading = format!("G{} · {count}", group + 1);
                let button = format!("G{}", group + 1);
                column.extend(
                    texts
                        .iter()
                        .filter(|(said, _, seen)| *seen && (*said == heading || *said == button))
                        .map(|t| t.1),
                );
            }
            let mut modes: Vec<egui::Rect> = texts
                .iter()
                .filter(|(said, _, seen)| *seen && (said == "CHAIN" || said == "GROUP"))
                .map(|t| t.1)
                // The row's own name is GROUP too.
                .filter(|r| r.left() > columns[0][0].left() - 20.0)
                .collect();
            modes.sort_by(|a, b| a.left().total_cmp(&b.left()));
            if modes.len() != 5 || !opaque {
                wrong.push(format!("{at}: modes {modes:?}, an opaque ground {opaque}"));
                continue;
            }
            if modes
                .iter()
                .any(|r| (r.center().y - modes[0].center().y).abs() > 0.5)
            {
                wrong.push(format!("{at}: the modes are not level: {modes:?}"));
            }
            for (group, column) in columns.iter_mut().enumerate() {
                column.push(modes[group]);
                let centre = modes[0].center().x + 80.0 * group as f32;
                let off = column
                    .iter()
                    .map(|r| (r.center().x - centre).abs())
                    .fold(0.0, f32::max);
                // The heading, the mode and a button a weapon shown.
                if column.len() < 4 || off > 1.5 {
                    wrong.push(format!("{at}: G{} is {off} out: {column:?}", group + 1));
                }
                if column.iter().any(|r| r.width() > 78.0) {
                    wrong.push(format!(
                        "{at}: G{} runs into the next: {column:?}",
                        group + 1
                    ));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// **A refused edit's message is read whole in the bar**: in a career's
    /// lab with the longest message beside a price of seven figures and the
    /// reason ACCEPT is dark, in a design's lab and in a co-op player's, at
    /// every desktop size the message is drawn once, inside the bar, over
    /// no button and no other text.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn a_refused_edits_message_is_read_whole_in_the_bar() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut states = lab_states(&archive);
        states.retain(|(name, _)| ["refused-edit", "design", "aboard"].contains(name));
        let kitted = &states.iter().find(|(n, _)| *n == "design").unwrap().1;
        let mech = kitted.career.as_ref().unwrap().hangar[0].clone();
        let store = mercs_shell::saves::SaveStore::new(
            std::env::temp_dir().join(format!("mercs-lab-bar-{}", std::process::id())),
        );
        let mut coop = Shell::coop_lab(store, "Company", 9_000_000, mech, Vec::new(), Some(1));
        let view = coop.mechlab_view(&archive);
        let (section, slot) = view
            .sections
            .iter()
            .find_map(|s| Some((s.index, s.criticals.iter().find(|c| c.reserved)?.slot)))
            .unwrap();
        coop.lab_remove(section, slot);
        states.push(("co-op", coop));
        let mut wrong = Vec::new();
        for (name, mut shell) in states {
            let message = shell.notice.clone().expect("a refused edit");
            println!("{name}: {message:?}");
            for size in DESKS {
                let at = format!("{name} {}x{}", size.0, size.1);
                let mut host = crate::ui::UiHost::new();
                host.set_reference_height(theme::frame::HEIGHT);
                let (mut notice, mut effect) = (Some(message.clone()), None);
                let mut texts = Vec::new();
                let mut screen = egui::Rect::NOTHING;
                for _ in 0..4 {
                    host.run(size, |context| {
                        super::super::draw(context, &mut shell, &archive, &mut notice, &mut effect);
                        texts = shown(context);
                        screen = context.screen_rect();
                    });
                }
                let bar = egui::Rect::from_min_max(
                    egui::pos2(16.0, screen.bottom() - theme::frame::BOTTOM_BAR),
                    screen.max - egui::vec2(16.0, 0.0),
                );
                let mut buttons = Vec::new();
                host.context().viewport(|viewport| {
                    for (_, widgets) in viewport.prev_pass.widgets.layers() {
                        buttons.extend(
                            widgets
                                .iter()
                                .filter(|w| w.sense.senses_click() && w.interact_rect.is_positive())
                                .map(|w| w.interact_rect)
                                .filter(|r| bar.contains_rect(*r)),
                        );
                    }
                });
                assert!(buttons.len() >= 2, "{at}: the bar's buttons");
                // Said by the lab's own reason too (aboard), it is once.
                let said: Vec<_> = texts
                    .iter()
                    .filter(|(said, rect, _)| *said == message && rect.top() >= bar.top())
                    .collect();
                let others = texts.iter().filter(|(said, rect, seen)| {
                    *said != message && *seen && bar.contains(rect.center())
                });
                let [(_, rect, seen)] = said[..] else {
                    wrong.push(format!("{at}: drawn {} times: {said:?}", said.len()));
                    continue;
                };
                let over: Vec<_> = buttons
                    .iter()
                    .copied()
                    .chain(others.map(|(_, rect, _)| *rect))
                    // Not the message's own label.
                    .filter(|r| r.center().distance(rect.center()) > 2.0)
                    .filter(|r| r.shrink(0.5).intersects(*rect))
                    .collect();
                if !seen || !bar.contains_rect(*rect) || !over.is_empty() {
                    wrong.push(format!("{at}: at {rect:?} in {bar:?}, over {over:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// **The right column's cards share their edges, and ARMOUR and
    /// STRUCTURE one line** (the owner, 23 December 2026): in each of
    /// [`lab_states`], at the desktop sizes, the section's card, the whole
    /// Mech's and the weapon groups' have one left and one right edge, the
    /// column scrolled or not with the pointer over its bar. The two kinds
    /// stand on one line, ARMOUR first, no text over another or out of the
    /// card, in sight without scrolling at 1920 by 1080 and 1280 by 720;
    /// and a refused switch's reason is drawn in the card's width.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_right_columns_cards_line_up_and_the_two_kinds_share_a_line() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut wrong = Vec::new();
        for (name, mut shell) in lab_states(&archive) {
            for size in DESKS {
                let at = format!("{name} {}x{}", size.0, size.1);
                let mut host = crate::ui::UiHost::new();
                host.set_reference_height(theme::frame::HEIGHT);
                let (mut notice, mut effect) = (None, None);
                let mut texts = Vec::new();
                let mut cards = Vec::new();
                let mut look = |host: &mut crate::ui::UiHost, shell: &mut Shell| {
                    for _ in 0..4 {
                        host.run(size, |context| {
                            super::super::draw(context, shell, &archive, &mut notice, &mut effect);
                            texts = shown(context);
                            cards = ["section", "whole", "groups"]
                                .map(|card| {
                                    let id = egui::Id::new(("lab-right-card", card));
                                    context.data(|d| d.get_temp::<egui::Rect>(id)).unwrap()
                                })
                                .to_vec();
                        });
                    }
                    (texts.clone(), cards.clone())
                };
                let (texts, cards) = look(&mut host, &mut shell);
                let edges = |cards: &[egui::Rect]| {
                    let spread = |side: fn(&egui::Rect) -> f32| {
                        let sides: Vec<f32> = cards.iter().map(side).collect();
                        sides.iter().fold(f32::MIN, |a, b| a.max(*b))
                            - sides.iter().fold(f32::MAX, |a, b| a.min(*b))
                    };
                    spread(egui::Rect::left).max(spread(egui::Rect::right))
                };
                if edges(&cards) > 0.5 {
                    let sides: Vec<_> = cards.iter().map(|c| (c.left(), c.right())).collect();
                    wrong.push(format!("{at}: the cards' edges {sides:?}"));
                }
                let view = shell.mechlab_view(&archive);
                let whole = cards[1];
                let inside = |rect: &egui::Rect| {
                    whole.top() <= rect.top()
                        && rect.bottom() <= whole.bottom()
                        && whole.left() <= rect.left()
                };
                let title = |words: &str| {
                    texts
                        .iter()
                        .find(|(said, rect, _)| said == words && inside(rect))
                        .map(|(_, rect, _)| *rect)
                };
                // A 5:4 screen's card is too narrow for the line.
                let kinds = view.sink_switch || (view.ferro_fibrous && view.endo_steel);
                if kinds && size != (1280, 1024) {
                    let (Some(armour), Some(structure)) = (title("ARMOUR"), title("STRUCTURE"))
                    else {
                        wrong.push(format!("{at}: no ARMOUR or no STRUCTURE"));
                        continue;
                    };
                    let mut line: Vec<_> = texts
                        .iter()
                        .filter(|(_, rect, _)| {
                            inside(rect) && (rect.center().y - armour.center().y).abs() < 12.0
                        })
                        .collect();
                    line.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
                    let words: Vec<&str> = line.iter().map(|t| t.0.as_str()).collect();
                    let one = (armour.center().y - structure.center().y).abs() < 3.0
                        && armour.right() < structure.left()
                        && words.len() == 6
                        && line.windows(2).all(|w| w[0].1.right() < w[1].1.left())
                        && line.iter().all(|t| t.1.right() <= whole.right() - 24.0);
                    let sight = line.iter().all(|t| t.2);
                    println!("{at}: {words:?}, one line {one}, in sight {sight}");
                    if !one || (!sight && [1080, 720].contains(&size.1)) {
                        wrong.push(format!("{at}: {words:?}, one line {one}, in sight {sight}"));
                    }
                    for reason in [&view.armour_refusal, &view.structure_refusal]
                        .into_iter()
                        .flatten()
                    {
                        if !texts.iter().any(|(said, rect, _)| {
                            said == reason && inside(rect) && rect.right() <= whole.right() - 24.0
                        }) {
                            wrong.push(format!("{at}: {reason:?} not in the card"));
                        }
                    }
                }
                if size == (1920, 1080) {
                    let under: Vec<&str> = texts
                        .iter()
                        .filter(|(_, rect, seen)| !seen && rect.left() >= whole.left())
                        .map(|(said, ..)| said.as_str())
                        .collect();
                    println!("{at}: under the fold {under:?}");
                }
                // The pointer over the scroll bar, the column at its foot.
                let over = egui::pos2(cards[0].right() - 2.0, cards[0].center().y);
                host.push_event(egui::Event::PointerMoved(over));
                host.push_event(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -2000.0),
                    modifiers: egui::Modifiers::NONE,
                });
                let (_, cards) = look(&mut host, &mut shell);
                if edges(&cards) > 0.5 {
                    wrong.push(format!("{at}: scrolled, the cards' edges {cards:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// **WEAPON GROUPS is on the screen without scrolling**, whatever the
    /// Mech holds and whatever the lab says: the founding Mech, the fullest
    /// one (both kits' reserved slots, fourteen weapons over the five
    /// groups, each in group fire, the longest name, a refused edit), that
    /// one aboard, and a design's lab with its switches, at 1920 by 1080,
    /// 1280 by 720, 2560 by 1440 and a 16:10 desk, and the touch lab's
    /// GROUPS on a phone. With `MERCS_RENDER_OUT` each is written as a
    /// picture.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_weapon_groups_button_is_in_sight_without_scrolling() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let archive = Archive::open(bytes.clone()).unwrap();
        let out = std::env::var_os("MERCS_RENDER_OUT").map(std::path::PathBuf::from);
        let hall = out.as_ref().map(|_| {
            crate::hangar::build(&bytes, &[]).unwrap_or_else(crate::hangar::Hangar::empty)
        });
        let mut hidden = Vec::new();
        for (name, mut shell) in lab_states(&archive) {
            // A refused edit's message, for every size's picture.
            let told = shell.notice.clone();
            for (size, density) in [
                ((1920, 1080), None),
                ((1280, 720), None),
                ((2560, 1440), None),
                ((1920, 1200), None),
                // The touch lab's GROUPS, a step at its head.
                ((2400, 1080), Some(2.625)),
            ] {
                let (mut host, words) = match density {
                    None => (crate::ui::UiHost::new(), "WEAPON GROUPS"),
                    Some(density) => (
                        crate::ui::touch::kit::test_host(theme::frame::HEIGHT, density),
                        "GROUPS",
                    ),
                };
                host.set_reference_height(theme::frame::HEIGHT);
                let (mut notice, mut effect) = (told.clone(), None);
                let mut seen = false;
                let mut painted = None;
                for _ in 0..4 {
                    painted = Some(
                        host.run(size, |context| {
                            super::super::draw(
                                context,
                                &mut shell,
                                &archive,
                                &mut notice,
                                &mut effect,
                            );
                            seen = in_sight(context, words);
                        })
                        .0,
                    );
                }
                println!("{name} at {}x{}: in sight {seen}", size.0, size.1);
                if !seen {
                    hidden.push(format!("{name} {}x{}", size.0, size.1));
                }
                if let (Some(out), Some(hall)) = (&out, &hall) {
                    let mut image = mercs_render::raster::Framebuffer::new(size.0, size.1);
                    crate::hangar::compose(hall, &mut image, 0.35);
                    painted.unwrap().paint(&mut image);
                    let png = mercs_render::png::encode_rgba(size.0, size.1, &image.colour);
                    std::fs::write(
                        out.join(format!("lab-{name}-{}x{}.png", size.0, size.1)),
                        png,
                    )
                    .unwrap();
                }
            }
        }
        assert!(
            hidden.is_empty(),
            "WEAPON GROUPS must be scrolled to: {hidden:?}"
        );
    }

    /// **Aboard, the desktop lab's window sets the groups and its refit
    /// stays dark**: between a contract's missions a Commander's lab says
    /// why it is shut, WEAPON GROUPS opens, a press on a mode and on a
    /// weapon's cell are taken, and the pad's Menu (ACCEPT) keeps them; the
    /// armour's buttons answer nothing.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn aboard_the_weapon_groups_window_works_and_the_refit_does_not() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut shell = Shell::new(mercs_shell::saves::SaveStore::new(
            std::env::temp_dir().join(format!("mercs-lab-aboard-{}", std::process::id())),
        ));
        shell.new_career();
        shell.form.unit_name = "Aboard test".into();
        shell.form.player_name = "Kell".into();
        shell.found_company(&archive);
        shell.finish_cinematic();
        let career = shell.career.as_mut().unwrap();
        career.deployment.depart("ABOARD".into()).unwrap();
        let before = career.clone();
        shell.select_tab(mercs_shell::Tab::MechLab);
        shell.choose_lab_mech(shell.selection.mech);
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let seen: std::cell::RefCell<Vec<(String, egui::Rect)>> = Default::default();
        let frame = |shell: &mut Shell, events: Vec<egui::Event>| {
            let _ = context.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1920.0, 1080.0),
                    )),
                    events,
                    ..Default::default()
                },
                |context| {
                    super::super::draw(context, shell, &archive, &mut None, &mut None);
                    *seen.borrow_mut() = drawn(context);
                },
            );
        };
        let press = |shell: &mut Shell, words: &str, nth: usize| {
            for _ in 0..3 {
                frame(shell, Vec::new());
            }
            let at = seen
                .borrow()
                .iter()
                .filter(|(said, _)| said == words)
                .nth(nth)
                .map(|(_, rect)| rect.center())
                .unwrap_or_else(|| panic!("no {words} ({nth}) drawn"));
            let pointer = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(shell, vec![egui::Event::PointerMoved(at)]);
            frame(shell, vec![pointer(true)]);
            frame(shell, vec![pointer(false)]);
        };
        // The first armour step of the selected section: shut.
        press(&mut shell, "+", 0);
        assert!(!shell.mechlab_view(&archive).pending, "the refit is shut");
        let shut = mercs_campaign::deployment::LAB_PORT_ONLY;
        assert!(
            seen.borrow().iter().any(|(said, _)| said == shut),
            "the lab says why, and what is open"
        );
        press(&mut shell, "WEAPON GROUPS", 0);
        press(&mut shell, "CHAIN", 0);
        press(&mut shell, "G2", 1);
        let view = shell.mechlab_view(&archive);
        assert_eq!(view.group_fire, [true, false, false, false, false]);
        assert_eq!(view.weapons[1].groups, 0b11);
        assert_eq!(view.accept_refusal, None);
        shell.accept_mechlab();
        let career = shell.career.as_ref().unwrap();
        assert_eq!(career.balance, before.balance);
        assert_eq!(career.hangar[0].weapon_set(1), 0b11);
        assert!(career.hangar[0].group_fire[0] && !career.hangar[0].lab_committed);
    }

    /// **A career's lab with both kits fitted, and a design's with both
    /// switches thrown** (ADR 0295, item 62): the right column ends above
    /// the bottom bar at 1280 by 720 (the shell lays out 1920 by 1080
    /// points there) with a section of reserved slots selected and a
    /// refusal's notice in the bar; and in the career's lab a part dropped
    /// on a reserved slot fits there, the reserved slots making way.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_right_column_ends_above_the_bar_and_a_reserved_slot_takes_a_drop() {
        use mercs_campaign::career::{Item, ItemClass, Mode};
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let archive = Archive::open(bytes).unwrap();
        let store = |name: &str| {
            mercs_shell::saves::SaveStore::new(
                std::env::temp_dir().join(format!("mercs-lab-0295-{name}-{}", std::process::id())),
            )
        };
        let mut career = Shell::new(store("career"));
        career.new_career();
        career.form.unit_name = "Reserved test".into();
        career.form.player_name = "Kell".into();
        career.form.mode = Mode::MercenaryCommander;
        career.found_company(&archive);
        career.finish_cinematic();
        let one_slot = mercs_campaign::catalog::SHELL_WEAPONS
            .iter()
            .position(|w| w.critical_slots == 1 && w.technology_base == 1)
            .unwrap() as i32;
        for (class, catalog_index) in [
            (ItemClass::Equipment, 8),
            (ItemClass::Equipment, 7),
            (ItemClass::Weapon, one_slot),
        ] {
            career.career.as_mut().unwrap().inventory.push(Item {
                class,
                catalog_index,
                value: 10_000,
                installed: None,
                damaged: false,
            });
        }
        career.select_tab(mercs_shell::Tab::MechLab);
        career.choose_lab_mech(career.selection.mech);
        for kit in ["Endo steel", "Ferro-fibrous armour"] {
            let view = career.mechlab_view(&archive);
            let index = view
                .inventory
                .iter()
                .find(|i| i.label == kit)
                .unwrap()
                .index;
            career.lab_place(index, 0);
        }
        let view = career.mechlab_view(&archive);
        assert!(view.ferro_fibrous && view.endo_steel, "{:?}", career.notice);
        assert!(view.distribution.is_none());
        let mech = career.career.as_ref().unwrap().hangar[career.selection.mech].clone();
        let mut design = Shell::design_lab(store("design"), mech, Vec::new(), "YOU", "stock");
        design.lab_endo_steel(true);
        design.lab_ferro_fibrous(true);
        let view = design.mechlab_view(&archive);
        assert!(view.ferro_fibrous && view.endo_steel, "{:?}", design.notice);

        let bar = 1080.0 - theme::frame::BOTTOM_BAR;
        for (name, shell) in [("career", &mut career), ("design", &mut design)] {
            let view = shell.mechlab_view(&archive);
            let (section, slot) = view
                .sections
                .iter()
                .find_map(|s| {
                    let reserved = s.criticals.iter().filter(|c| c.reserved).count();
                    (reserved >= 4).then(|| {
                        (
                            s.index,
                            s.criticals.iter().find(|c| c.reserved).unwrap().slot,
                        )
                    })
                })
                .expect("a section of reserved slots");
            shell.select_lab_section(section);
            // A reserved slot taken out by hand: refused, and the bar's notice.
            let edits = shell.lab_edits().len();
            shell.lab_remove(section, slot);
            assert_eq!(shell.lab_edits().len(), edits, "{name}: refused");
            let context = egui::Context::default();
            crate::ui::install_theme(&context);
            let mut notice = None;
            let mut effect = None;
            let mut frame = |shell: &mut Shell, events: Vec<egui::Event>| {
                let mut texts = Vec::new();
                let _ = context.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1920.0, 1080.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |context| {
                        super::super::draw(context, shell, &archive, &mut notice, &mut effect);
                        texts = drawn(context);
                    },
                );
                texts
            };
            for _ in 0..2 {
                frame(shell, Vec::new());
            }
            let texts = frame(shell, Vec::new());
            let column = context
                .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("lab-right-column")))
                .unwrap();
            let seen = |texts: &[(String, egui::Rect)], words: &str| {
                texts
                    .iter()
                    .any(|(said, rect)| said == words && column.contains_rect(*rect))
            };
            println!(
                "{name}: the right column's view {:.0} to {:.0}, the bar at {bar:.0}",
                column.top(),
                column.bottom()
            );
            assert!(
                column.bottom() <= bar,
                "{name}: the right column ends at {}, the bar at {bar}",
                column.bottom()
            );
            assert!(seen(&texts, "FRONT"), "{name}: the section's head in view");
            // Scrolled to its foot: the rest of the column, still above the bar.
            let wheel = vec![
                egui::Event::PointerMoved(column.center()),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -2000.0),
                    modifiers: egui::Modifiers::NONE,
                },
            ];
            frame(shell, wheel);
            let mut texts = Vec::new();
            for _ in 0..3 {
                texts = frame(shell, Vec::new());
            }
            assert!(notice.is_some(), "{name}: the notice in the bar");
            // Under the scroll, over the bar, scrolled or not.
            assert!(
                texts.iter().any(|(said, rect)| said == "WEAPON GROUPS"
                    && rect.top() >= column.bottom()
                    && rect.bottom() <= bar),
                "{name}: WEAPON GROUPS between the column and the bar"
            );
            let mut words = vec!["COST DETAILS"];
            if name == "career" {
                words.push("RETURN KIT");
            }
            for words in words {
                assert!(seen(&texts, words), "{name}: {words} in view above the bar");
            }
        }

        // A drop on a reserved slot (desktop): the part fits there and the
        // reserved slots move aside, every one kept.
        let shell = &mut career;
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let view = shell.mechlab_view(&archive);
        let stock = view.inventory.iter().find(|i| i.slots == 1).unwrap();
        let label = stock.label.clone();
        context.data_mut(|d| d.insert_temp(egui::Id::new("lab-stock-search"), label.clone()));
        for _ in 0..3 {
            input_frame(&context, shell, &archive, vec![]);
        }
        let before = shell.mechlab_view(&archive);
        let stock = before.inventory.iter().find(|i| i.label == label).unwrap();
        let section = before.selected_section;
        let slot = before.sections[section]
            .criticals
            .iter()
            .find(|c| c.reserved)
            .unwrap()
            .slot;
        let reserved = |view: &MechLabView| {
            view.sections
                .iter()
                .flat_map(|s| &s.criticals)
                .filter(|c| c.reserved)
                .count()
        };
        let source = context
            .read_response(egui::Id::new(("lab-stock-item", stock.index)))
            .unwrap()
            .rect
            .center();
        let target = context
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("lab-slot-rect", section, slot))))
            .unwrap()
            .center();
        drag_between(&context, shell, &archive, source, target);
        let after = shell.mechlab_view(&archive);
        let copies = |view: &MechLabView| view.inventory.iter().map(|i| i.quantity).sum::<usize>();
        assert_eq!(copies(&after) + 1, copies(&before), "{:?}", shell.notice);
        assert!(
            after.sections[section]
                .criticals
                .iter()
                .any(|c| !c.reserved && c.code != 0 && c.changed && c.label == label),
            "fitted where the reserved slots sat"
        );
        assert_eq!(
            reserved(&after),
            reserved(&before),
            "every reserved slot kept"
        );
    }

    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn lab_controls_receive_clicks_and_the_chassis_receives_a_drag() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let archive = Archive::open(bytes).unwrap();
        let mut shell = Shell::new(mercs_shell::saves::SaveStore::new(
            std::env::temp_dir().join(format!("mercs-lab-ui-{}", std::process::id())),
        ));
        shell.new_career();
        shell.form.unit_name = "Lab UI test".into();
        shell.form.player_name = "Kell".into();
        shell.found_company(&archive);
        shell.finish_cinematic();
        shell.select_tab(mercs_shell::Tab::MechLab);
        shell.choose_lab_mech(shell.selection.mech);
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let mut notice = None;
        let mut effect = None;
        let mut frame = |events| {
            let _ = context.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1920.0, 1080.0),
                    )),
                    events,
                    ..Default::default()
                },
                |context| {
                    super::super::draw(context, &mut shell, &archive, &mut notice, &mut effect);
                },
            );
        };
        for _ in 0..3 {
            frame(Vec::new());
        }
        let click = egui::pos2(1424.0, 188.0);
        let pointer = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(click)]);
        frame(vec![pointer(click, true)]);
        frame(vec![pointer(click, false)]);
        let rendered = context
            .data(|data| {
                data.get_temp::<(
                    String,
                    egui::TextureHandle,
                    std::sync::Arc<crate::hangar::MechPreviewFrame>,
                )>(egui::Id::new("lab-rendered-image"))
            })
            .unwrap()
            .2;
        let arm: Vec<_> = rendered
            .sections
            .iter()
            .enumerate()
            .filter(|(i, section)| **section == 4 && (208..464).contains(&(i % 672)))
            .map(|(i, _)| i)
            .collect();
        assert!(
            arm.len() > 100,
            "the left arm must have a visible click target between the cards"
        );
        let pixel = arm[arm.len() / 2];
        let arm_click = egui::pos2(624.5 + (pixel % 672) as f32, 96.5 + (pixel / 672) as f32);
        frame(vec![egui::Event::PointerMoved(arm_click)]);
        frame(vec![pointer(arm_click, true)]);
        frame(vec![pointer(arm_click, false)]);
        let start = egui::pos2(950.0, 500.0);
        let end = egui::pos2(1010.0, 500.0);
        frame(vec![egui::Event::PointerMoved(start)]);
        frame(vec![pointer(start, true)]);
        frame(vec![egui::Event::PointerMoved(end)]);
        frame(vec![pointer(end, false)]);
        assert!(
            shell.mechlab_view(&archive).pending,
            "the armour minus control must receive its click"
        );
        assert!(
            !shell.mechlab_view(&archive).sections[0].damaged,
            "redistributing armour in a working copy must not create battle damage"
        );
        assert_eq!(
            shell.mechlab_view(&archive).selected_section,
            4,
            "clicking the visible left arm selects its editing record; dragging does not change it"
        );
        let turn = context.data(|data| data.get_temp::<f32>(egui::Id::new("lab-turn")));
        assert!(
            turn.is_some_and(|angle| angle < std::f32::consts::PI + 0.2),
            "dragging right through the reserved rectangle must decrease the Mech's preview angle"
        );
        let owned = &mut shell.career.as_mut().unwrap().hangar[0].config;
        owned.pieces[4].armor = 0;
        owned.pieces[4].rear_armor = 0;
        owned.pieces[4].internal = 0;
        owned.pieces[5].armor -= 1;
        let condition = shell.mechlab_view(&archive);
        assert!(condition.sections[4].destroyed && condition.sections[4].damaged);
        assert!(condition.sections[5].damaged && !condition.sections[5].destroyed);
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(1080.0);
        let mut painted = None;
        for _ in 0..4 {
            painted = Some(
                host.run((1920, 1080), |context| {
                    super::super::draw(context, &mut shell, &archive, &mut notice, &mut effect)
                })
                .0,
            );
        }
        let mut image = mercs_render::raster::Framebuffer::new(1920, 1080);
        painted.unwrap().paint(&mut image);
        let title_pixels = (122..154)
            .flat_map(|y| (1354..1460).map(move |x| y * 1920 + x))
            .filter(|&index| {
                image.colour[index][0] > 130
                    && image.colour[index][1] > 130
                    && image.colour[index][2] > 130
            })
            .count();
        assert!(
            title_pixels > 100,
            "the selected-section heading must survive the software UI pass, got {title_pixels} pixels"
        );
    }

    /// **A refused removal says why on the desktop, and a part still goes
    /// back to the stock whatever the list shows** (tester feedback, 19
    /// December 2026: parts that "cant be removed"). The founding Mech's
    /// arm: its actuators cannot come out, and the lab says so under the
    /// slots in words, as the touch lab does, not only on a hover of a dark
    /// "−". And a search left in the stock list that nothing matches (the
    /// list's search and filter outlive a Mech and a lab for the whole run)
    /// does not stop a weapon dragged to the list from coming off: a guard,
    /// which held before the change too.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn refused_removals_say_why_and_a_filtered_stock_takes_a_part_back() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut shell = Shell::new(mercs_shell::saves::SaveStore::new(
            std::env::temp_dir().join(format!("mercs-lab-why-{}", std::process::id())),
        ));
        shell.new_career();
        shell.form.unit_name = "Refusal test".into();
        shell.form.player_name = "Kell".into();
        shell.found_company(&archive);
        shell.finish_cinematic();
        shell.select_tab(mercs_shell::Tab::MechLab);
        shell.choose_lab_mech(shell.selection.mech);
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let seen: std::cell::RefCell<Vec<(String, egui::Rect)>> = Default::default();
        let frame = |shell: &mut Shell, events: Vec<egui::Event>| {
            let _ = context.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1920.0, 1080.0),
                    )),
                    events,
                    ..Default::default()
                },
                |context| {
                    super::super::draw(context, shell, &archive, &mut None, &mut None);
                    *seen.borrow_mut() = drawn(context);
                },
            );
        };
        // The left arm: its actuators are refused, and the reason is drawn.
        shell.select_lab_section(4);
        for _ in 0..3 {
            frame(&mut shell, Vec::new());
        }
        let view = shell.mechlab_view(&archive);
        let fixed = lab_refusal_of(&view, 4).expect("an arm holds a fixed critical");
        assert!(
            seen.borrow().iter().any(|(text, _)| text.contains(fixed)),
            "the reason {fixed:?} is drawn, not only hovered"
        );
        // A weapon, and a search that matches nothing in the stock.
        let (section, slot) = view
            .sections
            .iter()
            .find_map(|s| {
                s.criticals
                    .iter()
                    .find(|c| c.active && c.code != 0 && c.code < 7000)
                    .map(|c| (s.index, c.slot))
            })
            .expect("the founding Mech is armed");
        shell.select_lab_section(section);
        context.data_mut(|d| {
            d.insert_temp(egui::Id::new("lab-stock-search"), "no such part".to_owned())
        });
        for _ in 0..3 {
            frame(&mut shell, Vec::new());
        }
        let chips = seen
            .borrow()
            .iter()
            .find(|(text, _)| text == "Equipment")
            .map(|(_, rect)| *rect)
            .expect("the stock list's filter");
        let from = context
            .read_response(egui::Id::new(("lab-installed", section, slot)))
            .unwrap()
            .rect
            .center();
        let before = shell.lab_edits().len();
        drag_between(
            &context,
            &mut shell,
            &archive,
            from,
            egui::pos2(chips.center().x, chips.bottom() + 40.0),
        );
        assert_eq!(
            shell.lab_edits().len(),
            before + 1,
            "the weapon came off onto a list showing nothing"
        );
    }

    /// The first reason a section's fitted part cannot come out.
    fn lab_refusal_of(view: &MechLabView, section: usize) -> Option<&'static str> {
        view.sections[section]
            .criticals
            .iter()
            .filter(|c| c.active && c.code != 0)
            .find_map(|c| c.remove_refusal)
    }
}
