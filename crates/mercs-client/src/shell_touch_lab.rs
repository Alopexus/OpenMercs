// ---------------------------------------------------------------- MechLab

// **Board 3's MechLab** (lane wr10-touch7; included by `shell_touch.rs`):
// the owned-Mech list, then the lab in its steps at the page's head,
// LOADOUT / ARMOUR / ENGINE / GROUPS, with ADD EQUIPMENT as LOADOUT's
// second step. GROUPS is tester feedback item 23's, added to the board's
// three: each fitted weapon's group and each group's fire mode. A design's
// working copy has a fifth, PAINT (ADR 0287): the desktop's paint block.
// Fitting is tap, not drag (decision 1): choose the section (the Mech or
// the grid), ADD EQUIPMENT, FIT a stock row into it (`lab_place`); each
// slot has its own remove button. A refusal is the row's red second line
// with FIT dark (decision 2). In the bar OWNED MECHS (DISCARD & RETURN
// with work pending), COST DETAILS, the readout and ACCEPT. Every press is
// an `Act` that `screens::touch_page` applies with the desktop page's own
// `Shell` call (`mechlab_screen.rs`); the Mech is the desktop's model and
// turn (`mechlab_screen::touch_lane`).

use mercs_shell::shell::{MechLabView, StockFilter};

/// The touch MechLab's step (a context key): 0 LOADOUT, 1 ADD EQUIPMENT,
/// 2 ARMOUR, 3 ENGINE, 4 GROUPS, 5 PAINT (a design's working copy).
pub(super) const LAB_STEP: &str = "touch-lab-step";

/// COST DETAILS open (a context key): the work area is the costs' page.
pub(super) const LAB_COSTS: &str = "touch-lab-costs";

/// DISCARD & RETURN's question up (a context key), and the focus it owes
/// KEEP EDITING when it comes up.
const LAB_DISCARD: &str = "touch-lab-discard";
const LAB_DISCARD_FOCUS: &str = "touch-lab-discard-focus";

/// The pass the lab (not its Mechs' list) was last drawn in.
const LAB_DRAWN: &str = "touch-lab-drawn";

/// **The pad's B in the touch lab steps back before it leaves** (the
/// controller's traps): DISCARD's question answered KEEP EDITING, COST
/// DETAILS closed, ADD EQUIPMENT left for the slots. Whether B was taken;
/// nothing unless the lab was drawn in the last pass.
pub(super) fn lab_back(context: &egui::Context) -> bool {
    let pass = context.cumulative_pass_nr();
    let drawn = context
        .data(|d| d.get_temp::<u64>(egui::Id::new(LAB_DRAWN)))
        .is_some_and(|at| at + 1 >= pass);
    if !drawn {
        return false;
    }
    let flag = |key: &str| {
        context
            .data(|d| d.get_temp::<bool>(egui::Id::new(key)))
            .unwrap_or(false)
    };
    let step = context
        .data(|d| d.get_temp::<usize>(egui::Id::new(LAB_STEP)))
        .unwrap_or(0);
    let taken = if flag(LAB_DISCARD) {
        context.data_mut(|d| d.insert_temp(egui::Id::new(LAB_DISCARD), false));
        true
    } else if flag(LAB_COSTS) {
        context.data_mut(|d| d.insert_temp(egui::Id::new(LAB_COSTS), false));
        true
    } else if step == 1 {
        context.data_mut(|d| d.insert_temp(egui::Id::new(LAB_STEP), 0usize));
        true
    } else {
        false
    };
    if taken {
        context.request_repaint();
    }
    taken
}

/// **DISCARD & RETURN, asked once** (the controller's traps; the desktop's
/// question): KEEP EDITING (safe, the pad's start and focus) and DISCARD
/// AND RETURN (danger).
fn discard_question(
    context: &egui::Context,
    view: &MechLabView,
    notice: &Option<String>,
) -> Option<Act> {
    let name = view
        .focus
        .as_ref()
        .map_or("The Mech", |m| m.display_name.as_str());
    let answer = ask_once(
        context,
        "Discard the MechLab work?",
        &[
            &format!("{name} goes back to the configuration last accepted."),
            "Every edit made since is lost; nothing is charged.",
        ],
        ("KEEP EDITING", Act::LabKeepEditing),
        ("DISCARD AND RETURN", Act::LabDiscard),
        notice,
    );
    if context
        .data_mut(|d| d.remove_temp::<bool>(egui::Id::new(LAB_DISCARD_FOCUS)))
        .unwrap_or(false)
    {
        context.memory_mut(|m| m.request_focus(egui::Id::new("touch-ask-safe")));
    }
    // B (and View) on KEEP EDITING, A on the ringed answer (ADR 0303), on a
    // layer over the question's page.
    if let (Some(safe), Some(danger)) = (
        context.read_response(egui::Id::new("touch-ask-safe")),
        context.read_response(egui::Id::new("touch-ask-danger")),
    ) {
        let painter = context.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("touch-lab-discard-badges"),
        ));
        mechlab_screen::question_badges(&painter, &safe, &danger);
    }
    answer
}

/// The desktop lab's own search words and category filter (its context
/// keys): one search and one filter, whichever page sets them.
const LAB_SEARCH: &str = "lab-stock-search";
const LAB_FILTER: &str = "lab-stock-filter";

/// The last stop the pad brought into a scroll's view (a context key).
const LAB_SEEN: &str = "touch-lab-seen";

/// The section grid as the board draws it: the Mech's right side in the
/// left column, its left in the right (Head, Centre torso; Right arm, Left
/// arm; Right torso, Left torso; Right leg, Left leg). The shell's sections
/// are 0 Head, 1 Left torso, 2 Centre torso, 3 Right torso, 4 Left arm,
/// 5 Right arm, 6 Left leg, 7 Right leg.
const LAB_GRID: [[usize; 2]; 4] = [[0, 2], [5, 4], [3, 1], [7, 6]];

/// The armour rows' steppers (board 3: two to a row beside the section's
/// name in a column of 444): the kit's 48 buttons about a value of 56,
/// gaps of 4, 160 in all.
const ARMOUR_VALUE: f32 = 56.0;
const ARMOUR_GAP: f32 = 4.0;
const ARMOUR_STEPPER: f32 = 2.0 * kit::STEPPER_BUTTON + ARMOUR_VALUE + 2.0 * ARMOUR_GAP;

/// **A row's count of copies** after its name, which `named` is the place
/// of: `× 4`, nothing for a single one.
fn stock_copies(painter: &egui::Painter, named: egui::Rect, quantity: usize, ink: theme::Colour) {
    if let Some(count) = mechlab_screen::copies_words(quantity) {
        line_mid(
            painter,
            named.right() + 8.0,
            named.center().y,
            &count,
            kit::size::BUTTON,
            Face::Condensed,
            0.0,
            ink,
            false,
        );
    }
}

/// Tons from the engine's hundredths.
fn tons(hundredths: i32) -> String {
    let t = f64::from(hundredths) / 100.0;
    let text = format!("{t:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// **A scroll's height in whole rows** of `pitch` within `room`: no
/// row's targets are cut by the scroll's edge (each shown target is 48 or
/// more); the scroll cue's fade says there is more below.
fn whole_rows(room: f32, pitch: f32) -> f32 {
    ((room / pitch).floor() * pitch).max(pitch)
}

/// A section's active slots and the empty ones among them.
fn slot_counts(section: &mercs_shell::shell::LabSection) -> (usize, usize) {
    let active = section.criticals.iter().filter(|c| c.active).count();
    let free = section
        .criticals
        .iter()
        .filter(|c| c.active && c.code == 0)
        .count();
    (active, free)
}

/// **A stop the pad brings into its scroll's view** when it comes to it,
/// with the next row's worth beside it (the pad's walk finds the next one;
/// as the Options rows do).
fn seen_in_scroll(context: &egui::Context, id: egui::Id, rect: egui::Rect) {
    let key = egui::Id::new(LAB_SEEN);
    if context.memory(|m| m.has_focus(id))
        && context.data(|d| d.get_temp::<egui::Id>(key)) != Some(id)
    {
        context.data_mut(|d| d.insert_temp(key, id));
        show_in_scroll(context, rect.expand2(egui::vec2(0.0, 64.0)).y_range());
    }
}

/// **A stepper with its pad stop** (`touch.stepper`: "one pad stop"): the
/// kit's stepper with its right edge at `right` and middle at `cy`, and
/// over its three parts one stop the pad comes to, where Left and Right
/// step it (as an Options row's). Answers the step a press or the pad gave.
#[allow(clippy::too_many_arguments)]
fn stepper_stop(
    ui: &mut Ui,
    id: egui::Id,
    right: f32,
    cy: f32,
    words: &str,
    ink: theme::Colour,
    lower: bool,
    higher: bool,
    (value, gap): (f32, f32),
) -> Option<i8> {
    let [down, _, up] = kit::stepper_rects_sized(right, cy, value, gap);
    let area = down.union(up);
    let context = ui.ctx().clone();
    let enabled = lower || higher;
    let focused = context.memory(|m| m.has_focus(id));
    let sense = if !enabled {
        egui::Sense::hover()
    } else if focused {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::click()
    };
    let stop = ui.interact(area, id, sense);
    stop.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, words));
    let mut step = None;
    if focused && enabled {
        context.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
        });
        let (left, right_key) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
            )
        });
        if left && lower {
            step = Some(-1);
        } else if right_key && higher {
            step = Some(1);
        }
    }
    seen_in_scroll(&context, id, area);
    if let Some(by) = kit::stepper_sized(
        ui,
        id.with("buttons"),
        right,
        cy,
        words,
        kit::colour(ink),
        [lower, higher, enabled],
        value,
        gap,
    ) {
        step = Some(by);
    }
    step
}

/// The lab's head: the steps' segments, and at the right the Mech's name
/// over `line` (red when `alarm`).
fn lab_head(
    ui: &mut Ui,
    frame: &Frame,
    view: &MechLabView,
    step: usize,
    line: &str,
    alarm: bool,
) -> Option<usize> {
    let painter = ui.painter().clone();
    let mut pressed = None;
    let mut x = kit::MARGIN;
    // PAINT where the lab paints its Mech (a design's working copy).
    let paint = touch_paint(ui.ctx()).is_some();
    for (i, (label, width)) in [
        ("LOADOUT", 112.0),
        ("ARMOUR", 112.0),
        ("ENGINE", 104.0),
        ("GROUPS", 104.0),
        ("PAINT", 96.0),
    ]
    .into_iter()
    .take(if paint { 5 } else { 4 })
    .enumerate()
    {
        let on = match i {
            0 => step <= 1,
            1 => step == 2,
            2 => step == 3,
            3 => step == 4,
            _ => step == 5,
        };
        if kit::segment(
            ui,
            egui::Id::new(("touch-lab-step", label)),
            frame.rect(x, kit::PAGE_TOP, width, 48.0),
            label,
            on,
        )
        .clicked()
        {
            pressed = Some(if i == 0 { 0 } else { i + 1 });
        }
        x += width + kit::GAP;
    }
    let right = frame.at(936.0, 0.0).x;
    let name = design_lab(ui.ctx()).unwrap_or_else(|| {
        view.focus.as_ref().map_or_else(
            || "No Mech".to_owned(),
            |m| format!("{} · bay {}", m.display_name, view.selected + 1),
        )
    });
    let clip = painter.with_clip_rect(egui::Rect::from_min_max(
        frame.at(x + 8.0, kit::PAGE_TOP),
        frame.at(936.0, kit::PAGE_TOP + 48.0),
    ));
    line_mid(
        &clip,
        right,
        frame.at(0.0, kit::PAGE_TOP + 13.0).y,
        &name,
        kit::size::BUTTON,
        Face::Condensed,
        0.0,
        palette::TEXT_TITLE,
        true,
    );
    line_mid(
        &clip,
        right,
        frame.at(0.0, kit::PAGE_TOP + 35.0).y,
        line,
        kit::size::DATA,
        Face::Mono,
        0.0,
        if alarm {
            palette::MONEY_NEG
        } else {
            palette::TEXT_MUTED
        },
        true,
    );
    pressed
}

/// **The owned Mechs** (the lab's first stage, as the desktop's chooser):
/// rows of 56, a tap opens one for refit (`choose_lab_mech`). The pad
/// starts on the selected Mech.
fn lab_chooser(ui: &mut Ui, frame: &Frame, view: &MechLabView) -> Option<Act> {
    let mut act = None;
    let painter = ui.painter().clone();
    line_mid(
        &painter,
        frame.at(kit::MARGIN, 0.0).x,
        frame.at(0.0, kit::PAGE_TOP + 24.0).y,
        "OWNED MECHS",
        kit::size::PANEL_TITLE,
        Face::Condensed,
        0.06,
        palette::TEXT_TITLE,
        false,
    );
    line_mid(
        &painter,
        frame.at(936.0, 0.0).x,
        frame.at(0.0, kit::PAGE_TOP + 24.0).y,
        if view.mechs.is_empty() {
            "Buy a Mech in the hangar to begin."
        } else {
            "Select a Mech to refit."
        },
        kit::size::BODY,
        Face::Body,
        0.0,
        palette::TEXT_MUTED,
        true,
    );
    let list = frame.rect(
        kit::MARGIN,
        160.0,
        912.0,
        whole_rows(192.0 + frame.extra(), kit::ROW_TWO),
    );
    panel_box(&painter, list, palette::PANEL_GLASS, None);
    let rows = list.shrink(1.0);
    let mut start = None;
    scroll_region(ui, rows, "touch-lab-mechs", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (index, mech) in view.mechs.iter().enumerate() {
            let (rect, _) = ui
                .allocate_exact_size(egui::vec2(rows.width(), kit::ROW_TWO), egui::Sense::hover());
            let chosen = index == view.selected;
            let sub = format!(
                "{} · {} t · {}{}",
                mech.designation,
                mech.tonnage,
                mech.pilot.as_deref().unwrap_or("no pilot"),
                if mech.damaged { " · DAMAGED" } else { "" }
            );
            let id = egui::Id::new(("touch-lab-mech", index));
            let response = row_two(
                ui,
                id,
                rect,
                row_title(&mech.display_name, palette::TEXT_TITLE),
                mono_sub(
                    &sub,
                    if mech.damaged {
                        palette::MONEY_NEG
                    } else {
                        palette::TEXT_MUTED
                    },
                ),
                chosen,
            );
            seen_in_scroll(ui.ctx(), id, rect);
            if response.clicked() {
                act = Some(Act::LabChoose(index));
            }
            if chosen || start.is_none() {
                start = Some(id);
            }
        }
    });
    if let Some(start) = start {
        start_here(ui, start);
    }
    act
}

/// **MechLab 1, LOADOUT**: the Mech's lane, the section grid, the chosen
/// section's slots each with its remove button, ADD EQUIPMENT (ASSIGN ONE
/// HERE in a refit). Answers the act and the pad's start.
fn lab_loadout(
    ui: &mut Ui,
    frame: &Frame,
    view: &MechLabView,
    archive: Option<&Archive>,
    act: &mut Option<Act>,
) -> Option<egui::Id> {
    let extra = frame.extra();
    let painter = ui.painter().clone();
    // The Mech: tap a section, drag to turn.
    let lane = frame.rect(kit::MARGIN, 160.0, 200.0, 192.0 + extra);
    if let Some(section) = mechlab_screen::touch_lane(ui, archive, view, lane) {
        *act = Some(Act::LabSection(section));
    }
    kit::viewport_ticks(&painter, lane, 16.0, 8.0);
    // The section grid: 2 x 4 cells of 156 x 48, taller (to 72) where the
    // page is, so the grid stands as tall as the Mech's lane beside it.
    let pitch = ((192.0 + extra) / 4.0).floor().clamp(48.0, 72.0);
    let mut start = None;
    for (row, pair) in LAB_GRID.iter().enumerate() {
        for (column, &index) in pair.iter().enumerate() {
            let Some(section) = view.sections.get(index) else {
                continue;
            };
            let rect = frame.rect(
                232.0 + 164.0 * column as f32,
                160.0 + pitch * row as f32,
                156.0,
                pitch,
            );
            let (active, free) = slot_counts(section);
            let armour = if (1..=3).contains(&section.index) {
                format!("{}+{}", section.front, section.rear.max(0))
            } else {
                section.front.to_string()
            };
            let sub = format!("{}/{active} · {armour}", active - free);
            let chosen = view.selected_section == index;
            let id = egui::Id::new(("touch-lab-section", index));
            if row_two(
                ui,
                id,
                rect,
                row_title(&section.name.to_uppercase(), palette::TEXT_TITLE),
                mono_sub(
                    &sub,
                    if section.damaged {
                        palette::MONEY_NEG
                    } else {
                        palette::TEXT_MUTED
                    },
                ),
                chosen,
            )
            .clicked()
            {
                *act = Some(Act::LabSection(index));
            }
            mechlab_screen::ringed(ui.ctx(), &[id], mechlab_screen::Ringed::Section(index));
            mechlab_screen::bumper_badges(
                ui.painter(),
                view,
                index,
                crate::pad_badges::inside(ui.ctx(), rect),
            );
            if chosen {
                start = Some(id);
            }
        }
    }
    // **The pad's panels** (LT and RT, ADR 0301, here for the Mechlab's
    // buttons, ADR 0302): the grid, from the chosen section, and the slots,
    // from the first part that comes off, which the slots' clip may hide.
    let grid = frame.rect(232.0, 160.0, 320.0, 4.0 * pitch);
    match start {
        Some(card) => ui::pad_panel_from(ui, "touch-lab-grid", grid, card),
        None => ui::pad_panel(ui, "touch-lab-grid", grid),
    }
    // The chosen section: its name and slots, ADD EQUIPMENT.
    let Some(section) = view.sections.get(view.selected_section) else {
        return start;
    };
    let (active, free) = slot_counts(section);
    line_mid(
        &painter,
        frame.at(560.0, 0.0).x,
        frame.at(0.0, 172.0).y,
        &section.name.to_uppercase(),
        kit::size::PANEL_TITLE,
        Face::Condensed,
        0.06,
        palette::TEXT_TITLE,
        false,
    );
    let (sub, sub_ink) = match view.distribution {
        Some(refit) => (
            format!(
                "{} · {} of {} left",
                refit.name(),
                refit.remaining,
                refit.total
            ),
            palette::AMBER_BRIGHT,
        ),
        // The reserved slots counted as the desktop counts them (item 62,
        // ADR 0295): they read full but make way.
        None => match section
            .criticals
            .iter()
            .filter(|c| c.active && c.reserved)
            .count()
        {
            0 => (format!("{active} slots · {free} free"), palette::TEXT_MUTED),
            reserved => (
                format!("{free} / {active} free · {reserved} reserved"),
                palette::TEXT_MUTED,
            ),
        },
    };
    let clip = painter.with_clip_rect(frame.rect(560.0, 160.0, 200.0, 48.0));
    line_mid(
        &clip,
        frame.at(560.0, 0.0).x,
        frame.at(0.0, 196.0).y,
        &sub,
        kit::size::LABEL,
        Face::Mono,
        0.0,
        sub_ink,
        false,
    );
    let (label, enabled, commit) = match view.distribution {
        Some(_) => (
            "ASSIGN ONE HERE",
            view.assignment_refusal.is_none(),
            Act::LabAssignRefit(section.index),
        ),
        None => ("ADD EQUIPMENT", true, Act::LabStep(1)),
    };
    if kit::button(
        ui,
        egui::Id::new("touch-lab-add"),
        frame.rect(768.0, 160.0, 168.0, 48.0),
        label,
        Kind::Glass,
        enabled,
    )
    .clicked()
    {
        *act = Some(commit);
    }
    // Why a slot's remove is dark (decision 2), by the slots it names.
    let mut fixed: Vec<(&str, Vec<String>)> = Vec::new();
    for critical in section.criticals.iter().filter(|c| c.active && c.code != 0) {
        if let Some(why) = critical.remove_refusal {
            match fixed.iter_mut().find(|(w, _)| *w == why) {
                Some((_, names)) => {
                    if !names.contains(&critical.label) {
                        names.push(critical.label.clone());
                    }
                }
                None => fixed.push((why, vec![critical.label.clone()])),
            }
        }
    }
    // The slots: two columns of a slot and its remove button.
    let slots = frame.rect(
        560.0,
        216.0,
        376.0,
        whole_rows(136.0 + extra + 8.0, 56.0) - 8.0,
    );
    let mut first_off = None;
    scroll_region(ui, slots, ("touch-lab-slots", section.index), |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        // Why ASSIGN ONE HERE is dark, as text (decision 2).
        if view.distribution.is_some()
            && let Some(why) = view.assignment_refusal
        {
            para(ui, why, kit::size::BODY, Face::Body, palette::MONEY_NEG);
        }
        let shown: Vec<_> = section.criticals.iter().filter(|c| c.active).collect();
        for pair in shown.chunks(2) {
            let (row, _) = ui.allocate_exact_size(egui::vec2(368.0, 48.0), egui::Sense::hover());
            for (column, critical) in pair.iter().enumerate() {
                let left = row.left() + 188.0 * column as f32;
                let cell =
                    egui::Rect::from_min_size(egui::pos2(left, row.top()), egui::vec2(124.0, 48.0));
                let painter = ui.painter().with_clip_rect(cell.intersect(ui.clip_rect()));
                if critical.code == 0 {
                    painter.rect_stroke(
                        cell.shrink(1.0),
                        0.0,
                        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(46)),
                        egui::StrokeKind::Inside,
                    );
                    line_mid(
                        &painter,
                        cell.left() + 12.0,
                        cell.center().y,
                        &format!("{:02} · empty", critical.slot + 1),
                        kit::size::DATA,
                        Face::Mono,
                        0.0,
                        palette::TEXT_MUTED,
                        false,
                    );
                    continue;
                }
                // A reserved slot (item 62, ADR 0295) reads as its kind,
                // dimmed, and says it moves aside for a part.
                painter.rect_filled(
                    cell,
                    0.0,
                    egui::Color32::from_black_alpha(if critical.reserved { 70 } else { 140 }),
                );
                painter.rect_filled(
                    egui::Rect::from_min_size(cell.min, egui::vec2(4.0, 48.0)),
                    0.0,
                    kit::colour(if critical.reserved {
                        palette::TEXT_MUTED
                    } else {
                        stock_tint(critical.category)
                    }),
                );
                line_mid(
                    &painter,
                    cell.left() + 12.0,
                    cell.top() + 15.0,
                    &critical.label,
                    kit::size::BUTTON,
                    Face::Condensed,
                    0.0,
                    if critical.reserved {
                        palette::TEXT_MUTED
                    } else {
                        palette::TEXT_TITLE
                    },
                    false,
                );
                // The slot's number and a weapon's technology; why one
                // cannot come out is under the slots, as a cell's line
                // cannot hold it.
                let (words, ink) = (
                    if critical.reserved {
                        format!("slot {:02} · moves", critical.slot + 1)
                    } else if critical.damaged {
                        // Its technology is in the inventory's row; a cell
                        // has no room for both.
                        "Damaged".to_owned()
                    } else if let Some(technology) = critical.technology {
                        format!(
                            "slot {:02} · {}",
                            critical.slot + 1,
                            mechlab_screen::short_technology(technology)
                        )
                    } else {
                        format!("slot {:02}", critical.slot + 1)
                    },
                    if critical.damaged {
                        palette::MONEY_NEG
                    } else {
                        palette::TEXT_MUTED
                    },
                );
                line_mid(
                    &painter,
                    cell.left() + 12.0,
                    cell.top() + 34.0,
                    &words,
                    kit::size::LABEL,
                    Face::Mono,
                    0.0,
                    ink,
                    false,
                );
                if critical.changed {
                    painter.circle_filled(
                        cell.right_top() + egui::vec2(-6.0, 6.0),
                        2.5,
                        kit::colour(palette::AMBER_BRIGHT),
                    );
                }
                // Two taps on the part take it off as its `-` does; a drag
                // stays the scroll's, and the pad has the `-`.
                let part = egui::Id::new((
                    "touch-lab-slot",
                    section.index,
                    critical.slot,
                    critical.code,
                ));
                let tapped = ui.interact(cell, part, egui::Sense::CLICK).clicked();
                if mechlab_screen::twice(ui.ctx(), part, tapped) {
                    *act = Some(Act::LabTakeOff(section.index, critical.slot));
                }
                let id = egui::Id::new(("touch-lab-remove", section.index, critical.slot));
                let remove = egui::Rect::from_min_size(
                    egui::pos2(cell.right() + 8.0, row.top()),
                    egui::vec2(48.0, 48.0),
                );
                if kit::button(
                    ui,
                    id,
                    remove,
                    "-",
                    Kind::Glass,
                    critical.remove_refusal.is_none(),
                )
                .clicked()
                {
                    *act = Some(Act::LabRemove(section.index, critical.slot));
                }
                // X on it strips the part as the button does (ADR 0302); a
                // dark one is no stop.
                let stand: &[egui::Id] = if critical.remove_refusal.is_none() {
                    &[id]
                } else {
                    &[]
                };
                mechlab_screen::ringed(
                    ui.ctx(),
                    stand,
                    mechlab_screen::Ringed::Fitted(section.index, critical.slot),
                );
                // X's badge on the ringed part's `-` (ADR 0303).
                if ui.ctx().memory(|m| m.has_focus(id)) && !stand.is_empty() {
                    crate::pad_badges::lab_badge(
                        ui.painter(),
                        crate::pad_badges::inside(ui.ctx(), remove),
                        crate::pad::PadButton::West,
                    );
                }
                if critical.remove_refusal.is_none() && first_off.is_none() {
                    first_off = Some(id);
                }
                seen_in_scroll(ui.ctx(), id, remove);
            }
        }
        for (why, names) in &fixed {
            para(
                ui,
                &format!("{}: {why}", names.join(", ")),
                kit::size::LABEL,
                Face::Body,
                palette::MONEY_NEG,
            );
        }
    });
    match first_off {
        Some(part) => ui::pad_panel_from(ui, "touch-lab-slots", slots, part),
        None => ui::pad_panel(ui, "touch-lab-slots", slots),
    }
    start
}

/// **MechLab 2, ADD EQUIPMENT**: TO THE SLOTS, SEARCH, the CATEGORY chip,
/// what is fitted into; the stock at full width, each row with FIT, a row
/// that cannot fit saying why in red with FIT dark; the refit kits for sale
/// after it, each with BUY. Answers the pad's start.
fn lab_stock(
    ui: &mut Ui,
    frame: &Frame,
    view: &MechLabView,
    act: &mut Option<Act>,
) -> Option<egui::Id> {
    let context = ui.ctx().clone();
    let painter = ui.painter().clone();
    let back = egui::Id::new("touch-lab-back");
    if kit::button(
        ui,
        back,
        frame.rect(kit::MARGIN, kit::PAGE_TOP, 168.0, 48.0),
        "TO THE SLOTS",
        Kind::Glass,
        true,
    )
    .clicked()
    {
        *act = Some(Act::LabStep(0));
    }
    // SEARCH, as the Store's: the desktop lab's own words.
    let field = frame.rect(200.0, kit::PAGE_TOP, 320.0, 48.0);
    let under = ui.painter().add(egui::Shape::Noop);
    let mut search = context
        .data(|d| d.get_temp::<String>(egui::Id::new(LAB_SEARCH)))
        .unwrap_or_default();
    let response = ui.put(
        field,
        egui::TextEdit::singleline(&mut search)
            .id(egui::Id::new("touch-lab-search"))
            .frame(false)
            .margin(egui::Margin {
                left: 12,
                right: 12,
                top: 16,
                bottom: 2,
            })
            .min_size(field.size())
            .font(egui::FontId::new(
                kit::sizes().size(16.0, Face::Body),
                egui::FontFamily::Name("body-400".into()),
            ))
            .text_color(kit::colour(palette::TEXT))
            .hint_text(RichText::new("Search equipment…").color(kit::colour(palette::TEXT_MUTED)))
            .desired_width(field.width())
            .vertical_align(Align::Center),
    );
    let response = ui::follow_focus(response);
    crate::osk::offer(&context, &response, "Search equipment", &search, false);
    if response.changed() {
        context.data_mut(|d| d.insert_temp(egui::Id::new(LAB_SEARCH), search.clone()));
    }
    let open = response.has_focus() || response.is_pointer_button_down_on();
    ui.painter().set(
        under,
        egui::Shape::rect_filled(field, 0.0, kit::colour(palette::FIELD_BLACK)),
    );
    painter.rect_stroke(
        field,
        0.0,
        egui::Stroke::new(
            1.0,
            kit::colour(if open {
                palette::AMBER
            } else {
                palette::STROKE_CONTROL
            }),
        ),
        egui::StrokeKind::Inside,
    );
    line(
        &painter,
        field.min + egui::vec2(12.0, 4.0),
        "SEARCH",
        kit::size::LABEL,
        Face::CondensedLight,
        0.12,
        palette::AMBER_DIM,
        None,
    );
    // CATEGORY: one chip cycling the desktop's tabs (decision 4).
    let filter = context
        .data(|d| d.get_temp::<StockFilter>(egui::Id::new(LAB_FILTER)))
        .unwrap_or_default();
    let tabs = mechlab_screen::STOCK_TABS;
    let at = tabs.iter().position(|(tab, _)| *tab == filter).unwrap_or(0);
    if kit::chip(
        ui,
        egui::Id::new("touch-lab-category"),
        frame.rect(528.0, kit::PAGE_TOP, 160.0, 48.0),
        &format!("CATEGORY: {}", tabs[at].1.to_uppercase()),
        filter != StockFilter::All,
        mechlab_screen::tab_category(filter).map(|c| kit::colour(stock_tint(c))),
    )
    .clicked()
    {
        let next = tabs[(at + 1) % tabs.len()].0;
        context.data_mut(|d| d.insert_temp(egui::Id::new(LAB_FILTER), next));
    }
    // What is being fitted into, in the 240 right of the chip (SEARCH is
    // 320, not the board's 352): the title over the figures, the two
    // centred on the head's 48 and kept above the list (y 156) however
    // large the size lever draws them.
    if let Some(section) = view.sections.get(view.selected_section) {
        let (_, free) = slot_counts(section);
        let right = frame.at(936.0, 0.0).x;
        let title = kit::text(
            &painter,
            &format!("FIT INTO {}", section.name.to_uppercase()),
            kit::size::BUTTON,
            Face::Condensed,
            0.0,
            None,
        );
        let figures = kit::text(
            &painter,
            &format!(
                "{free} free slot{} · {} t to spare",
                if free == 1 { "" } else { "s" },
                tons(view.remaining)
            ),
            kit::size::LABEL,
            Face::Mono,
            0.0,
            Some(240.0),
        );
        let height = title.size().y + figures.size().y;
        let top = (kit::PAGE_TOP + (48.0 - height) * 0.5)
            .min(156.0 - height)
            .max(kit::PAGE_TOP - 4.0);
        let top = frame.at(0.0, top).y;
        let below = top + title.size().y;
        painter.galley(
            egui::pos2(right - title.size().x, top),
            title,
            kit::colour(palette::AMBER),
        );
        painter.galley(
            egui::pos2(right - figures.size().x, below),
            figures,
            kit::colour(if view.remaining < 0 {
                palette::MONEY_NEG
            } else {
                palette::TEXT_MUTED
            }),
        );
    }
    // The stock at full width, each row with FIT beside it.
    let list = frame.rect(
        kit::MARGIN,
        160.0,
        912.0,
        whole_rows(192.0 + frame.extra(), kit::ROW_TWO),
    );
    let mut first = None;
    let words = search.to_lowercase();
    scroll_region(ui, list, "touch-lab-stock", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let shown: Vec<_> = mechlab_screen::stock_shown(view, filter, &words).collect();
        if view.inventory.is_empty() {
            para(
                ui,
                "No loose equipment. Removed items appear here.",
                kit::size::BODY,
                Face::Body,
                palette::TEXT_MUTED,
            );
        } else if shown.is_empty() {
            para(
                ui,
                "No equipment matches the search and category.",
                kit::size::BODY,
                Face::Body,
                palette::TEXT_MUTED,
            );
        }
        for item in shown {
            let (row, _) =
                ui.allocate_exact_size(egui::vec2(904.0, kit::ROW_TWO), egui::Sense::hover());
            let body = egui::Rect::from_min_size(row.min, egui::vec2(808.0, kit::ROW_TWO));
            let painter = ui.painter().with_clip_rect(body.intersect(ui.clip_rect()));
            painter.rect_filled(body, 0.0, egui::Color32::from_black_alpha(199));
            painter.rect_filled(
                egui::Rect::from_min_size(body.min, egui::vec2(body.width(), 1.0)),
                0.0,
                egui::Color32::from_white_alpha(31),
            );
            painter.rect_filled(
                egui::Rect::from_min_size(body.min, egui::vec2(4.0, body.height())),
                0.0,
                kit::colour(stock_tint(item.category)),
            );
            let refused = item.place_refusal;
            let ink = if refused.is_some() {
                palette::TEXT_MUTED
            } else {
                palette::TEXT_TITLE
            };
            let named = line_mid(
                &painter,
                body.left() + 20.0,
                body.top() + 18.0,
                &item.label,
                kit::size::BUTTON,
                Face::Condensed,
                0.0,
                ink,
                false,
            );
            stock_copies(&painter, named, item.quantity, ink);
            // The second line: the item's figures, or why it does not fit
            // (decision 2: the drop's hover, as text).
            let (second, ink) = match refused {
                Some(why) => (
                    item.place_detail.clone().unwrap_or_else(|| why.to_owned()),
                    palette::MONEY_NEG,
                ),
                None if !item.detail.is_empty() => (
                    item.detail.clone(),
                    if item.damaged {
                        palette::MONEY_NEG
                    } else {
                        palette::TEXT_MUTED
                    },
                ),
                None => (
                    format!(
                        "{} slot{}",
                        item.slots,
                        if item.slots == 1 { "" } else { "s" }
                    ),
                    palette::TEXT_MUTED,
                ),
            };
            line_mid(
                &painter,
                body.left() + 20.0,
                body.top() + 39.0,
                &second,
                kit::size::DATA,
                Face::Mono,
                0.0,
                ink,
                false,
            );
            // Two taps on the row do what FIT does, and where FIT is dark the
            // notice says why; a drag stays the list's.
            let line = egui::Id::new(("touch-lab-row", item.index, &item.label));
            let tapped = ui.interact(body, line, egui::Sense::CLICK).clicked();
            if mechlab_screen::twice(ui.ctx(), line, tapped) {
                *act = Some(Act::LabPlace(item.index, view.selected_section));
            }
            let id = egui::Id::new(("touch-lab-fit", item.index));
            let fit = egui::Rect::from_min_size(
                egui::pos2(body.right() + 8.0, row.top()),
                egui::vec2(88.0, kit::ROW_TWO),
            );
            if kit::button(ui, id, fit, "FIT", Kind::Glass, refused.is_none()).clicked() {
                *act = Some(Act::LabPlace(item.index, view.selected_section));
            }
            // Y on it fits the row as FIT does (ADR 0302); a dark one is no
            // stop.
            let stand: &[egui::Id] = if refused.is_none() { &[id] } else { &[] };
            mechlab_screen::ringed(ui.ctx(), stand, mechlab_screen::Ringed::Stock(item.index));
            // Y's badge on the ringed row's FIT (ADR 0303).
            if ui.ctx().memory(|m| m.has_focus(id)) && !stand.is_empty() {
                crate::pad_badges::lab_badge(
                    ui.painter(),
                    crate::pad_badges::inside(ui.ctx(), fit),
                    crate::pad::PadButton::North,
                );
            }
            seen_in_scroll(ui.ctx(), id, fit);
            if refused.is_none() && first.is_none() {
                first = Some(id);
            }
        }
        // The refit kits for sale, each with BUY (the desktop's list).
        if !view.refit_offers.is_empty() {
            ui.add_space(8.0);
            list_head(ui, "Refit kits for sale");
            para(
                ui,
                if view.pending {
                    "Accept or discard the work before buying kits."
                } else {
                    "Kit purchase now; fitting charge on accept."
                },
                kit::size::LABEL,
                Face::Body,
                palette::TEXT_MUTED,
            );
            ui.add_space(4.0);
            for kit_offer in &view.refit_offers {
                let (row, _) =
                    ui.allocate_exact_size(egui::vec2(904.0, kit::ROW_TWO), egui::Sense::hover());
                let body = egui::Rect::from_min_size(row.min, egui::vec2(808.0, kit::ROW_TWO));
                let painter = ui.painter().with_clip_rect(body.intersect(ui.clip_rect()));
                painter.rect_filled(body, 0.0, egui::Color32::from_black_alpha(199));
                let named = line_mid(
                    &painter,
                    body.left() + 20.0,
                    body.top() + 18.0,
                    kit_offer.label,
                    kit::size::BUTTON,
                    Face::Condensed,
                    0.0,
                    palette::TEXT_TITLE,
                    false,
                );
                stock_copies(&painter, named, kit_offer.quantity, palette::TEXT_TITLE);
                let (second, ink) = match kit_offer.refusal {
                    Some(why) => (
                        format!("{} · {why}", figure(kit_offer.price)),
                        palette::MONEY_NEG,
                    ),
                    None => (figure(kit_offer.price), palette::TEXT_MUTED),
                };
                line_mid(
                    &painter,
                    body.left() + 20.0,
                    body.top() + 39.0,
                    &second,
                    kit::size::DATA,
                    Face::Mono,
                    0.0,
                    ink,
                    false,
                );
                let id = egui::Id::new(("touch-lab-kit", kit_offer.index));
                let buy = egui::Rect::from_min_size(
                    egui::pos2(body.right() + 8.0, row.top()),
                    egui::vec2(88.0, kit::ROW_TWO),
                );
                if kit::button(ui, id, buy, "BUY", Kind::Glass, kit_offer.refusal.is_none())
                    .clicked()
                {
                    *act = Some(Act::LabBuyKit(kit_offer.index));
                }
                seen_in_scroll(ui.ctx(), id, buy);
            }
        }
    });
    Some(first.unwrap_or(back))
}

/// **MechLab 3, ARMOUR**: a row a section in two columns, FRONT (and REAR
/// on the torsos) as 48 steppers, rows of 56. Answers the pad's start.
fn lab_armour(
    ui: &mut Ui,
    frame: &Frame,
    view: &MechLabView,
    act: &mut Option<Act>,
) -> Option<egui::Id> {
    let area = frame.rect(
        kit::MARGIN,
        160.0,
        912.0,
        whole_rows(192.0 + frame.extra(), kit::ROW_TWO),
    );
    let mut start = None;
    scroll_region(ui, area, "touch-lab-armour", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for pair in LAB_GRID {
            let (row, _) =
                ui.allocate_exact_size(egui::vec2(904.0, kit::ROW_TWO), egui::Sense::hover());
            for (column, index) in pair.into_iter().enumerate() {
                let Some(section) = view.sections.get(index) else {
                    continue;
                };
                let left = row.left() + 460.0 * column as f32;
                let cell = egui::Rect::from_min_size(
                    egui::pos2(left, row.top()),
                    egui::vec2(444.0, kit::ROW_TWO),
                );
                let painter = ui.painter().with_clip_rect(cell.intersect(ui.clip_rect()));
                painter.rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(cell.left(), cell.bottom() - 1.0),
                        egui::vec2(cell.width(), 1.0),
                    ),
                    0.0,
                    egui::Color32::from_white_alpha(31),
                );
                line_mid(
                    &painter,
                    cell.left(),
                    cell.center().y - 8.0,
                    &section.name.to_uppercase(),
                    kit::size::CHIP,
                    Face::Condensed,
                    0.04,
                    palette::TEXT_TITLE,
                    false,
                );
                // The section's most.
                line_mid(
                    &painter,
                    cell.left(),
                    cell.center().y + 10.0,
                    &format!("of {}", section.armour_max),
                    kit::size::LABEL,
                    Face::Mono,
                    0.0,
                    palette::TEXT_MUTED,
                    false,
                );
                let cy = cell.center().y;
                let rear = (1..=3).contains(&section.index);
                let mut sides = vec![(false, section.front, 0usize)];
                if rear {
                    sides.push((true, section.rear.max(0), 2));
                }
                // The name's column (108), FRONT, and REAR at the cell's
                // right; FRONT in one place on every row.
                for (is_rear, value, base) in sides {
                    let right = if is_rear {
                        cell.right()
                    } else {
                        cell.left() + 108.0 + ARMOUR_STEPPER
                    };
                    let id = egui::Id::new(("touch-lab-armour", section.index, is_rear));
                    let words = format!("{} {value}", if is_rear { "R" } else { "F" });
                    if let Some(by) = stepper_stop(
                        ui,
                        id,
                        right,
                        cy,
                        &words,
                        palette::AMBER,
                        section.armour_refusals[base].is_none(),
                        section.armour_refusals[base + 1].is_none(),
                        (ARMOUR_VALUE, ARMOUR_GAP),
                    ) {
                        *act = Some(Act::LabArmour(section.index, is_rear, i32::from(by)));
                    }
                    if start.is_none() && index == 0 && !is_rear {
                        start = Some(id);
                    }
                }
            }
        }
        // Why a step is refused, as text (decision 2), under the rows.
        let mut said = Vec::new();
        for section in &view.sections {
            for why in section.armour_refusals.iter().flatten() {
                if !said.contains(why) {
                    said.push(why);
                }
            }
        }
        if !said.is_empty() {
            ui.add_space(6.0);
            for why in said {
                para(ui, why, kit::size::LABEL, Face::Body, palette::TEXT_MUTED);
            }
        }
    });
    start
}

/// **The lab's ENGINE** (decision 8: rows of steppers in the same frame):
/// WALK, the engine's type, ARMOUR SPACE; the heat sinks' kind as a word,
/// and in a design's lab three more rows that switch the heat sinks (ADR
/// 0285), the armour and the structure (ADR 0286); in a career's a row
/// that returns each kit fitted (ADR 0295). The rows scroll above
/// the bottom bar, three to the 440 frame, each switch a pad stop that
/// brings the next row into view. Answers the pad's start.
fn lab_engine(
    ui: &mut Ui,
    frame: &Frame,
    view: &MechLabView,
    act: &mut Option<Act>,
) -> Option<egui::Id> {
    /// The control at a row's right.
    enum Control {
        Walk,
        Engine,
        Allowance,
        /// A design's switch: its words and what a press asks.
        Switch(&'static str, Act),
    }
    let right = frame.at(936.0, 0.0).x;
    let mut start = None;
    let mut rows: Vec<(&str, String, Option<&str>, Control)> = vec![
        (
            "WALK",
            format!("engine {}", view.engine_rating),
            view.movement_refusals.iter().flatten().next().copied(),
            Control::Walk,
        ),
        (
            "ENGINE",
            if view.alternate_engine {
                "XL engine fitted".to_owned()
            } else {
                "standard engine fitted".to_owned()
            },
            view.engine_refusal.as_deref(),
            Control::Engine,
        ),
        (
            "ARMOUR SPACE",
            format!(
                "{} / {} points allocated · {}",
                view.armour_points,
                view.armour_points_allowed,
                if view.double_heat_sinks {
                    "DOUBLE SINKS"
                } else {
                    "SINGLE SINKS"
                }
            ),
            view.allowance_refusals.iter().flatten().next().copied(),
            Control::Allowance,
        ),
    ];
    if view.sink_switch {
        rows.push((
            "HEAT SINKS",
            if view.double_heat_sinks {
                "double heat sinks".to_owned()
            } else {
                "single heat sinks".to_owned()
            },
            view.sink_refusal,
            Control::Switch(
                if view.double_heat_sinks {
                    "TO SINGLES"
                } else {
                    "TO DOUBLES"
                },
                Act::LabHeatSinks(!view.double_heat_sinks),
            ),
        ));
        rows.push((
            "ARMOUR",
            if view.ferro_fibrous {
                "ferro-fibrous armour".to_owned()
            } else {
                "standard armour".to_owned()
            },
            view.armour_refusal.as_deref(),
            Control::Switch(
                if view.ferro_fibrous {
                    "TO STANDARD"
                } else {
                    "TO FERRO"
                },
                Act::LabFerroFibrous(!view.ferro_fibrous),
            ),
        ));
        rows.push((
            "STRUCTURE",
            if view.endo_steel {
                "endo steel structure".to_owned()
            } else {
                "standard structure".to_owned()
            },
            view.structure_refusal.as_deref(),
            Control::Switch(
                if view.endo_steel {
                    "TO STANDARD"
                } else {
                    "TO ENDO STEEL"
                },
                Act::LabEndoSteel(!view.endo_steel),
            ),
        ));
    } else {
        // A career's lab: the kit fits the kind and its row hands it back
        // (ADR 0295), a row only for a kind the Mech has.
        if view.ferro_fibrous {
            rows.push((
                "ARMOUR",
                "ferro-fibrous armour · its slots move aside".to_owned(),
                view.armour_refusal.as_deref(),
                Control::Switch("RETURN KIT", Act::LabFerroFibrous(false)),
            ));
        }
        if view.endo_steel {
            rows.push((
                "STRUCTURE",
                "endo steel structure · its slots move aside".to_owned(),
                view.structure_refusal.as_deref(),
                Control::Switch("RETURN KIT", Act::LabEndoSteel(false)),
            ));
        }
    }
    let area = frame.rect(
        kit::MARGIN,
        160.0,
        912.0,
        whole_rows(192.0 + frame.extra(), ENGINE_PITCH),
    );
    scroll_region(ui, area, "touch-lab-engine", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (i, (label, sub, why, control)) in rows.into_iter().enumerate() {
            let (slot, _) =
                ui.allocate_exact_size(egui::vec2(904.0, ENGINE_PITCH), egui::Sense::hover());
            let row = egui::Rect::from_min_size(slot.min, egui::vec2(912.0, kit::ROW_TWO));
            let painter = ui.painter().clone();
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(row.left(), row.bottom() - 1.0),
                    egui::vec2(row.width(), 1.0),
                ),
                0.0,
                egui::Color32::from_white_alpha(31),
            );
            line_mid(
                &painter,
                row.left(),
                row.center().y - 9.0,
                label,
                kit::size::BUTTON,
                Face::Condensed,
                0.04,
                palette::TEXT_TITLE,
                false,
            );
            // The row's figures, or why a step is refused (decision 2).
            let clip = painter.with_clip_rect(
                egui::Rect::from_min_max(
                    row.min,
                    egui::pos2(
                        right
                            - kit::STEPPER_WIDTH
                            - 16.0
                            - if matches!(control, Control::Allowance) {
                                FILL_WIDTH + 12.0
                            } else {
                                0.0
                            },
                        row.bottom(),
                    ),
                )
                .intersect(ui.clip_rect()),
            );
            line_mid(
                &clip,
                row.left(),
                row.center().y + 11.0,
                why.unwrap_or(&sub),
                kit::size::DATA,
                Face::Mono,
                0.0,
                if why.is_some() {
                    palette::MONEY_NEG
                } else {
                    palette::TEXT_MUTED
                },
                false,
            );
            let cy = row.center().y;
            // ARMOUR SPACE has two controls: the stepper, and before it the
            // button that places what is left, its reason beside the title.
            if matches!(control, Control::Allowance) {
                let id = egui::Id::new("touch-lab-fill-armour");
                let button = egui::Rect::from_min_size(
                    egui::pos2(right - kit::STEPPER_WIDTH - 16.0 - FILL_WIDTH, cy - 24.0),
                    egui::vec2(FILL_WIDTH, 48.0),
                );
                seen_in_scroll(ui.ctx(), id, button);
                let may = view.fill_refusal.is_none();
                let pressed = kit::button(ui, id, button, "ALLOCATE REMAINING", Kind::Glass, may);
                if pressed.clicked() {
                    *act = Some(Act::LabFillArmour);
                }
                if let Some(why) = view.fill_refusal.filter(|_| why.is_none()) {
                    let stop = id.with("explained");
                    let _ = crate::ui::follow_focus(ui.interact(
                        pressed.rect,
                        stop,
                        egui::Sense::focusable_noninteractive(),
                    ));
                    seen_in_scroll(ui.ctx(), stop, button);
                    line_mid(
                        &painter.with_clip_rect(
                            egui::Rect::from_min_max(
                                row.min,
                                egui::pos2(button.left() - 12.0, row.bottom()),
                            )
                            .intersect(ui.clip_rect()),
                        ),
                        row.left() + 132.0,
                        row.center().y - 9.0,
                        why,
                        kit::size::LABEL,
                        Face::Body,
                        0.0,
                        palette::TEXT_MUTED,
                        false,
                    );
                }
            }
            let id = egui::Id::new(("touch-lab-engine", i));
            let button = egui::Rect::from_min_size(
                egui::pos2(right - kit::STEPPER_WIDTH, cy - 24.0),
                egui::vec2(kit::STEPPER_WIDTH, 48.0),
            );
            match control {
                Control::Walk => {
                    if let Some(by) = stepper_stop(
                        ui,
                        id,
                        right,
                        cy,
                        &view.movement.to_string(),
                        palette::AMBER,
                        view.movement_refusals[0].is_none(),
                        view.movement_refusals[1].is_none(),
                        (kit::STEPPER_VALUE, kit::GAP),
                    ) {
                        *act = Some(Act::LabMovement(view.movement + i32::from(by)));
                    }
                }
                Control::Engine | Control::Switch(..) => {
                    let (words, asks) = match control {
                        Control::Switch(words, asks) => (words, asks),
                        _ if view.alternate_engine => ("FIT STANDARD", Act::LabEngine(false)),
                        _ => ("FIT XL", Act::LabEngine(true)),
                    };
                    seen_in_scroll(ui.ctx(), id, button);
                    let pressed = kit::button(ui, id, button, words, Kind::Glass, why.is_none());
                    if pressed.clicked() {
                        *act = Some(asks);
                    }
                    // A refused one is still a stop (as ADR 0034's), so
                    // the pad's walk through the scroll never ends at it.
                    // Its reason is the row's second line: no tooltip,
                    // which would be a stop of its own under it.
                    if why.is_some() {
                        let stop = id.with("explained");
                        let _ = crate::ui::follow_focus(ui.interact(
                            pressed.rect,
                            stop,
                            egui::Sense::focusable_noninteractive(),
                        ));
                        seen_in_scroll(ui.ctx(), stop, button);
                    }
                }
                Control::Allowance => {
                    if let Some(by) = stepper_stop(
                        ui,
                        id,
                        right,
                        cy,
                        &format!("{:.1} t", f64::from(view.armour_allowance) / 100.0),
                        palette::AMBER,
                        view.allowance_refusals[0].is_none(),
                        view.allowance_refusals[1].is_none(),
                        (kit::STEPPER_VALUE, kit::GAP),
                    ) {
                        *act = Some(Act::LabAllowance(i32::from(by)));
                    }
                }
            }
            if start.is_none() {
                start = Some(id);
            }
        }
    });
    start
}

/// The ENGINE step's ALLOCATE REMAINING, left of ARMOUR SPACE's stepper.
const FILL_WIDTH: f32 = 208.0;

/// The ENGINE step's rows: the kit's two-line row and a gap of 8.
const ENGINE_PITCH: f32 = 64.0;

/// The PAINT step's rows ([`mechlab_screen::TOUCH_PAINT`]), where the lab
/// paints its Mech.
fn touch_paint(context: &egui::Context) -> Option<mechlab_screen::TouchPaint> {
    context.data(|d| {
        d.get_temp::<Option<mechlab_screen::TouchPaint>>(egui::Id::new(mechlab_screen::TOUCH_PAINT))
            .flatten()
    })
}

/// The PAINT step's value field: as wide as the longest scheme's name.
const PAINT_VALUE: f32 = 208.0;

/// **PAINT** (ADR 0287; a design's working copy): the desktop's paint block
/// as the ENGINE step's rows, SCHEME, NUMBER and VISOR, each a stepper whose
/// value is the choice (muted while it is the default), Left and Right on
/// the pad stepping it. Three rows, so all of them stand above the fold on
/// the phone's frame. The pad starts on SCHEME.
fn lab_paint(ui: &mut Ui, frame: &Frame, act: &mut Option<Act>) -> Option<egui::Id> {
    let paint = touch_paint(ui.ctx())?;
    let right = frame.at(936.0, 0.0).x;
    let mut start = None;
    let area = frame.rect(
        kit::MARGIN,
        160.0,
        912.0,
        whole_rows(192.0 + frame.extra(), ENGINE_PITCH),
    );
    scroll_region(ui, area, "touch-lab-paint", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (row, value, at_default, [lower, higher]) in paint.rows {
            let (slot, _) =
                ui.allocate_exact_size(egui::vec2(904.0, ENGINE_PITCH), egui::Sense::hover());
            let rect = egui::Rect::from_min_size(slot.min, egui::vec2(912.0, kit::ROW_TWO));
            let painter = ui.painter().clone();
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(rect.left(), rect.bottom() - 1.0),
                    egui::vec2(rect.width(), 1.0),
                ),
                0.0,
                egui::Color32::from_white_alpha(31),
            );
            let (label, sub) = match row {
                mechlab_screen::PaintRow::Scheme => ("SCHEME", "the camouflage"),
                mechlab_screen::PaintRow::Number => ("NUMBER", "the unit number"),
                mechlab_screen::PaintRow::Visor => ("VISOR", "the canopy's coating"),
            };
            line_mid(
                &painter,
                rect.left(),
                rect.center().y - 9.0,
                label,
                kit::size::BUTTON,
                Face::Condensed,
                0.04,
                palette::TEXT_TITLE,
                false,
            );
            line_mid(
                &painter,
                rect.left(),
                rect.center().y + 11.0,
                if at_default {
                    "the default · free, applies at once"
                } else {
                    sub
                },
                kit::size::DATA,
                Face::Mono,
                0.0,
                palette::TEXT_MUTED,
                false,
            );
            let id = egui::Id::new(("touch-lab-paint", label));
            if let Some(by) = stepper_stop(
                ui,
                id,
                right,
                rect.center().y,
                &value,
                if at_default {
                    palette::TEXT_MUTED
                } else {
                    palette::AMBER
                },
                lower,
                higher,
                (PAINT_VALUE, kit::GAP),
            ) {
                *act = Some(Act::LabPaint(row, by));
            }
            if start.is_none() {
                start = Some(id);
            }
        }
    });
    start
}

/// The head's line where the refit is shut and the groups are not.
const LAB_GROUPS_OPEN: &str = "refit shut now · GROUPS is open";

/// The GROUPS step's cells: five to a row, 72 by the kit's 48, 8 apart.
const GROUP_CELL: f32 = 72.0;
const GROUP_CELLS: f32 = 5.0 * GROUP_CELL + 4.0 * kit::GAP;

/// **GROUPS** (tester feedback item 23; not on board 3, laid out with its
/// rows and segments): the first row each group's fire mode, CHAIN or
/// GROUP, a tap changing it; then a row a fitted weapon, its group the lit
/// one of five, a tap on another moving it there (`lab_weapon_group`,
/// `lab_group_fire`). The rows scroll; the columns stay G1 to G5. A
/// co-op lab offers the modes too (item 32). The pad starts on
/// the first weapon's own group, or the first mode with no weapon fitted.
fn lab_groups(
    ui: &mut Ui,
    frame: &Frame,
    view: &MechLabView,
    act: &mut Option<Act>,
) -> Option<egui::Id> {
    let list = frame.rect(
        kit::MARGIN,
        160.0,
        912.0,
        whole_rows(192.0 + frame.extra(), kit::ROW_TWO),
    );
    let editable = view.groups_refusal().is_none();
    let mut start = None;
    scroll_region(ui, list, "touch-lab-groups", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        // One row: its name and second line at the left, five cells at
        // the right, each given its place by `cell`.
        let row = |ui: &mut Ui,
                   name: &str,
                   second: &str,
                   tint: Option<theme::Colour>,
                   cell: &mut dyn FnMut(&mut Ui, usize, egui::Rect)| {
            let (row, _) =
                ui.allocate_exact_size(egui::vec2(904.0, kit::ROW_TWO), egui::Sense::hover());
            let body = egui::Rect::from_min_size(
                row.min,
                egui::vec2(904.0 - GROUP_CELLS - 16.0, kit::ROW_TWO),
            );
            let painter = ui.painter().with_clip_rect(body.intersect(ui.clip_rect()));
            painter.rect_filled(body, 0.0, egui::Color32::from_black_alpha(199));
            painter.rect_filled(
                egui::Rect::from_min_size(body.min, egui::vec2(body.width(), 1.0)),
                0.0,
                egui::Color32::from_white_alpha(31),
            );
            if let Some(tint) = tint {
                painter.rect_filled(
                    egui::Rect::from_min_size(body.min, egui::vec2(4.0, body.height())),
                    0.0,
                    kit::colour(tint),
                );
            }
            line_mid(
                &painter,
                body.left() + 20.0,
                body.top() + 18.0,
                name,
                kit::size::BUTTON,
                Face::Condensed,
                0.0,
                palette::TEXT_TITLE,
                false,
            );
            line_mid(
                &painter,
                body.left() + 20.0,
                body.top() + 39.0,
                second,
                kit::size::DATA,
                Face::Mono,
                0.0,
                palette::TEXT_MUTED,
                false,
            );
            for group in 0..5 {
                let at = egui::Rect::from_min_size(
                    egui::pos2(
                        row.right() - GROUP_CELLS + group as f32 * (GROUP_CELL + kit::GAP),
                        row.center().y - 24.0,
                    ),
                    egui::vec2(GROUP_CELL, 48.0),
                );
                cell(ui, group, at);
            }
        };
        // A co-op lab offers the modes too (item 32): they go to the
        // commander with the refit and fly with the Mech.
        row(
            ui,
            "FIRE MODE",
            "one weapon a press, or the group",
            None,
            &mut |ui, group, at| {
                let group_fire = view.group_fire[group];
                let id = egui::Id::new(("touch-lab-mode", group));
                if kit::segment(
                    ui,
                    id,
                    at,
                    if group_fire { "GROUP" } else { "CHAIN" },
                    group_fire,
                )
                .clicked()
                    && editable
                {
                    *act = Some(Act::LabGroupFire(group, !group_fire));
                }
                seen_in_scroll(ui.ctx(), id, at);
                if view.weapons.is_empty() && start.is_none() {
                    start = Some(id);
                }
            },
        );
        if view.weapons.is_empty() {
            ui.add_space(8.0);
            para(
                ui,
                "No weapon is fitted. Fit one in LOADOUT to group it.",
                kit::size::BODY,
                Face::Body,
                palette::TEXT_MUTED,
            );
        }
        for weapon in &view.weapons {
            let count = view
                .weapons
                .iter()
                .filter(|w| w.group == weapon.group)
                .count();
            // A weapon in several groups or none (item 29): its groups.
            let groups: Vec<String> = (0..5)
                .filter(|g| weapon.in_group(*g))
                .map(|g| format!("{}", g + 1))
                .collect();
            let second = if !view.shared_groups {
                format!(
                    "group {} · {count} weapon{} in it",
                    weapon.group + 1,
                    if count == 1 { "" } else { "s" }
                )
            } else if groups.is_empty() {
                "in no group · the trigger fires it".to_owned()
            } else {
                format!(
                    "group{} {}",
                    if groups.len() == 1 { "" } else { "s" },
                    groups.join(", ")
                )
            };
            let second = weapon.technology.map_or_else(
                || second.clone(),
                |technology| format!("{technology} · {second}"),
            );
            // A damaged one will not fire, in any group.
            let second = if weapon.damaged {
                format!("Damaged · {second}")
            } else {
                second
            };
            row(
                ui,
                &weapon.label,
                &second,
                Some(if weapon.damaged {
                    palette::MONEY_NEG
                } else {
                    stock_tint(weapon.category)
                }),
                &mut |ui, group, at| {
                    let here = weapon.in_group(group);
                    let id = egui::Id::new(("touch-lab-group", weapon.index, group));
                    let tapped = kit::segment(ui, id, at, &format!("G{}", group + 1), here)
                        .clicked()
                        && editable;
                    if tapped && view.shared_groups {
                        *act = Some(Act::LabWeaponGroups(
                            weapon.index,
                            weapon.groups ^ (1 << group),
                        ));
                    } else if tapped && !here {
                        *act = Some(Act::LabWeaponGroup(weapon.index, group));
                    }
                    seen_in_scroll(ui.ctx(), id, at);
                    if here && start.is_none() {
                        start = Some(id);
                    }
                },
            );
        }
        // **Where a weapon takes one group** (item 29), the lab says why,
        // under the rows.
        if !view.shared_groups && !view.weapons.is_empty() {
            ui.add_space(8.0);
            para(
                ui,
                mercs_shell::shell::ONE_GROUP_NOTE,
                kit::size::BODY,
                Face::Body,
                palette::TEXT_MUTED,
            );
        }
    });
    start
}

/// **COST DETAILS** (decision 8: a page of its own, here the work area):
/// the fitting's cost note, the mass breakdown and the armour's points.
fn lab_costs(ui: &mut Ui, frame: &Frame, view: &MechLabView) {
    let area = frame.rect(kit::MARGIN, 160.0, 912.0, 192.0 + frame.extra());
    reading_pane(ui, area, egui::vec2(16.0, 12.0), "touch-lab-costs", |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        list_head(ui, "Fitting costs");
        para(
            ui,
            view.cost_note,
            kit::size::BODY,
            Face::Body,
            palette::TEXT_BODY,
        );
        list_head(
            ui,
            &format!(
                "Mass budget · {} of {} t",
                tons(view.consumed),
                tons(view.capacity)
            ),
        );
        for (name, mass) in &view.tonnage_terms {
            fact(
                ui,
                &name.to_uppercase(),
                &format!("{} t", tons(*mass)),
                palette::TEXT,
            );
        }
        list_head(ui, "Armour");
        fact(
            ui,
            "POINTS ALLOCATED",
            &format!("{} / {}", view.armour_points, view.armour_points_allowed),
            palette::TEXT,
        );
    });
}

/// What the shell sets while the lab is a design's working copy
/// (`Shell::design_lab`): the line saying whose slot it is, drawn at the
/// lab's head in the Mech's place and read by the bar; empty outside one.
pub(crate) const DESIGN_LAB: &str = "touch-lab-design";

/// The working copy's line ([`DESIGN_LAB`]), if the lab is one.
fn design_lab(context: &egui::Context) -> Option<String> {
    context
        .data(|d| d.get_temp::<String>(egui::Id::new(DESIGN_LAB)))
        .filter(|line| !line.is_empty())
}

/// **How much higher a lab with no Strip over it stands**: the shell
/// shows no tabs over a design's working copy (Instant Action's and
/// multiplayer's EDIT A COPY IN MECHLAB) or a co-op player's lab
/// (`TopBar::shows_tabs`), so nothing is drawn in the name row's and the
/// tabs' 104. The lab's head rises to the no-press edge and its lists
/// take the height.
const STRIPLESS_LIFT: f32 = kit::PAGE_TOP - kit::EDGE;

/// The frame a lab with no Strip over it lays out on: the column begun
/// [`STRIPLESS_LIFT`] above the screen's top, so all the page places from
/// the board's top stands that much higher and its [`Frame::extra`] grows
/// by as much; the bottom bar, placed from the bottom, stays.
fn stripless(frame: &Frame) -> Frame {
    let mut column = frame.column;
    column.min.y -= STRIPLESS_LIFT;
    Frame {
        screen: frame.screen,
        column,
    }
}

/// **The notice in a place of its own**, for a lab with no name row to
/// hold it: wrapped to the place's width and centred on it, on the
/// foreground, as [`notice_at`] draws it.
fn notice_in(context: &egui::Context, place: egui::Rect, words: &str) {
    let painter = context.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("touch-notice"),
    ));
    let galley = kit::text(
        &painter,
        words,
        kit::size::BODY,
        Face::Body,
        0.0,
        Some(place.width()),
    );
    painter.galley(
        place.center() - galley.size() * 0.5,
        galley,
        kit::colour(palette::AMBER_BRIGHT),
    );
}

/// **The MechLab** (board 3): see the section's head. `coop` is the
/// player's allowance left in a co-op lab (`Some(None)` unlimited); `None`
/// outside one. The pad starts on the chosen section (LOADOUT), the first
/// FIT that can (ADD EQUIPMENT), HEAD's front stepper (ARMOUR), WALK
/// (ENGINE), the first weapon's group (GROUPS); the Mech's lane is no stop.
pub(super) fn mechlab(
    context: &egui::Context,
    view: &MechLabView,
    archive: Option<&Archive>,
    coop: Option<Option<i32>>,
    notice: &Option<String>,
) -> Option<Act> {
    if !view.choosing {
        let pass = context.cumulative_pass_nr();
        context.data_mut(|d| d.insert_temp(egui::Id::new(LAB_DRAWN), pass));
    }
    // DISCARD & RETURN's question, while it is up and there is work to
    // lose: the page that asks once, in the lab's place.
    let asked = context
        .data(|d| d.get_temp::<bool>(egui::Id::new(LAB_DISCARD)))
        .unwrap_or(false);
    if asked && view.pending && !view.choosing {
        return match discard_question(context, view, notice) {
            Some(Act::LabDiscard) => {
                context.data_mut(|d| d.insert_temp(egui::Id::new(LAB_DISCARD), false));
                Some(Act::LabDiscard)
            }
            Some(_) => {
                context.data_mut(|d| d.insert_temp(egui::Id::new(LAB_DISCARD), false));
                context.request_repaint();
                None
            }
            None => None,
        };
    }
    if asked {
        context.data_mut(|d| d.insert_temp(egui::Id::new(LAB_DISCARD), false));
    }
    let act = mechlab_page(context, view, archive, coop, notice);
    if act == Some(Act::LabDiscard) && view.pending {
        context.data_mut(|d| {
            d.insert_temp(egui::Id::new(LAB_DISCARD), true);
            d.insert_temp(egui::Id::new(LAB_DISCARD_FOCUS), true);
        });
        context.request_repaint();
        return None;
    }
    act
}

/// The touch MechLab's own page, under DISCARD's question.
fn mechlab_page(
    context: &egui::Context,
    view: &MechLabView,
    archive: Option<&Archive>,
    coop: Option<Option<i32>>,
    notice: &Option<String>,
) -> Option<Act> {
    let mut act = None;
    // The Strip stands over a career's lab alone (`TopBar::shows_tabs`):
    // without it the page takes its height (`stripless`).
    let strip = design_lab(context).is_none() && coop.is_none();
    page(context, |ui, frame| {
        let frame = &if strip { *frame } else { stripless(frame) };
        let painter = ui.painter().clone();
        if view.choosing {
            act = lab_chooser(ui, frame, view);
            kit::bottom_bar(ui, *frame, None);
            // With no name row, the notice is the bar's.
            notice_at(ui.ctx(), frame, notice, !strip);
            return;
        }
        let mut step = ui
            .ctx()
            .data(|d| d.get_temp::<usize>(egui::Id::new(LAB_STEP)))
            .unwrap_or(0);
        // ADD EQUIPMENT only outside a refit, as the desktop's FIT list.
        if step == 1 && view.distribution.is_some() {
            step = 0;
        }
        let costs = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(egui::Id::new(LAB_COSTS)))
            .unwrap_or(false);
        let free: usize = view.sections.iter().map(|s| slot_counts(s).1).sum();
        // GROUPS is open where the refit alone is shut: its own line.
        let shut = view
            .edit_refusal
            .or(view.accept_refusal)
            .filter(|_| !(view.groups_only && step == 4));
        let (line, alarm) = match (shut, step) {
            // The head's room holds some forty characters, fewer than the
            // reason has.
            (Some(_), _) if view.groups_only => (LAB_GROUPS_OPEN.to_owned(), true),
            (Some(why), _) => (why.to_owned(), true),
            (None, 2) => (
                format!(
                    "armour {} of {} points · {} t",
                    view.armour_points,
                    view.armour_points_allowed,
                    tons(view.armour_allowance)
                ),
                false,
            ),
            // PAINT: what it costs, nothing.
            (None, 5) => ("paint · free, and it applies at once".to_owned(), false),
            // GROUPS: where the modes are flown, in the line's room.
            (None, 4) => (
                match view.fire_modes {
                    mercs_shell::shell::LabFireModes::Flown => "group keys 1 to 5 fire their group",
                    mercs_shell::shell::LabFireModes::OneToggle => {
                        "modes apply under Enhanced weapon groups"
                    }
                    mercs_shell::shell::LabFireModes::CoOp => "modes go to the commander",
                }
                .to_owned(),
                false,
            ),
            (None, _) => (
                format!(
                    "{} of {} t · {free} slots free",
                    tons(view.consumed),
                    tons(view.capacity)
                ),
                view.remaining < 0,
            ),
        };
        let mut start = None;
        if step != 1 || costs {
            if let Some(next) =
                lab_head(ui, frame, view, if costs { 9 } else { step }, &line, alarm)
            {
                act = Some(Act::LabStep(next));
            }
        }
        if costs {
            lab_costs(ui, frame, view);
        } else {
            let got = match step {
                1 => lab_stock(ui, frame, view, &mut act),
                2 => lab_armour(ui, frame, view, &mut act),
                3 => lab_engine(ui, frame, view, &mut act),
                4 => lab_groups(ui, frame, view, &mut act),
                5 if touch_paint(ui.ctx()).is_some() => lab_paint(ui, frame, &mut act),
                _ => lab_loadout(ui, frame, view, archive, &mut act),
            };
            start = got;
        }
        // The bar: OWNED MECHS (DISCARD & RETURN with work pending, BACK TO
        // LOBBY in a co-op lab), COST DETAILS, the readout, ACCEPT.
        let bar = kit::bottom_bar(ui, *frame, None);
        // A design's working copy (item 31): the bar is its thin frame,
        // CANCEL, the design's file (SAVE AS, with IMPORT in its dialog)
        // and APPLY.
        let design = design_lab(ui.ctx()).is_some();
        let (left, left_act) = match coop {
            _ if design => (
                "CANCEL",
                Act::LabDesign(mercs_shell::shell::DesignAsk::Cancel),
            ),
            Some(_) => ("BACK TO LOBBY", Act::LabLeaveCoop),
            None if view.pending => ("DISCARD & RETURN", Act::LabDiscard),
            None => ("OWNED MECHS", Act::LabOwnedMechs),
        };
        let owned = kit::button(
            ui,
            egui::Id::new("touch-lab-owned"),
            bar.button(kit::MARGIN, 176.0),
            left,
            Kind::Glass,
            true,
        );
        // View is this button but in a co-op lab (ADR 0302, 0303).
        if coop.is_none() {
            crate::pad_badges::lab_badge(ui.painter(), owned.rect, crate::pad::PadButton::View);
        }
        if owned.clicked() {
            act = Some(left_act);
        }
        let cost_id = egui::Id::new("touch-lab-cost");
        if kit::button(
            ui,
            cost_id,
            bar.button(208.0, 160.0),
            if design {
                "DESIGN FILE"
            } else if costs {
                "CLOSE COSTS"
            } else {
                "COST DETAILS"
            },
            Kind::Glass,
            true,
        )
        .clicked()
        {
            act = Some(if design {
                Act::LabDesign(mercs_shell::shell::DesignAsk::SaveAs)
            } else {
                Act::LabCosts(!costs)
            });
        }
        if costs {
            start = Some(cost_id);
        }
        let work_ink = kit::colour(if view.charge > 0 {
            palette::MONEY_NEG
        } else {
            palette::TEXT
        });
        let after_ink = |after: i32| {
            kit::colour(if after < 0 {
                palette::MONEY_NEG
            } else {
                palette::TEXT
            })
        };
        let columns = match coop {
            Some(left) => [
                (
                    "ALLOWANCE",
                    left.map_or_else(|| "unlimited".to_owned(), figure),
                    kit::colour(palette::TEXT),
                ),
                ("WORK", figure(-view.charge), work_ink),
                (
                    "AFTER",
                    left.map_or_else(|| "unlimited".to_owned(), |l| figure(l - view.charge)),
                    after_ink(left.map_or(0, |l| l - view.charge)),
                ),
            ],
            None if view.shows_balance => [
                ("FUNDS", figure(view.balance), kit::colour(palette::TEXT)),
                ("WORK", figure(-view.charge), work_ink),
                (
                    "AFTER",
                    figure(view.balance_after),
                    after_ink(view.balance_after),
                ),
            ],
            // Mercenary mode charges nothing: the mass budget instead.
            None => [
                (
                    "MASS",
                    format!("{} t", tons(view.consumed)),
                    kit::colour(if view.remaining < 0 {
                        palette::MONEY_NEG
                    } else {
                        palette::TEXT
                    }),
                ),
                (
                    "CAPACITY",
                    format!("{} t", tons(view.capacity)),
                    kit::colour(palette::TEXT),
                ),
                (
                    "SPARE",
                    format!("{} t", tons(view.remaining)),
                    after_ink(view.remaining),
                ),
            ],
        };
        // With no name row over the lab, a notice stands in the readout's
        // place while it is up (the bar's centre is the readout's).
        let readout = frame.bottom_rect(416.0, kit::BAR_BUTTON_TOP, 328.0, 48.0);
        match notice {
            Some(words) if !strip => notice_in(ui.ctx(), readout, words),
            _ => kit::readout(&painter, readout, &columns),
        }
        let accept = kit::button(
            ui,
            egui::Id::new("touch-lab-accept"),
            bar.primary(176.0),
            if design {
                "APPLY"
            } else if coop.is_some() {
                "SEND"
            } else {
                "ACCEPT"
            },
            Kind::Primary,
            view.accept_refusal.is_none() && view.focus.is_some(),
        );
        // Menu is ACCEPT (APPLY, SEND) while a Mech is open (ADR 0302, 0303).
        if view.focus.is_some() {
            crate::pad_badges::lab_badge(ui.painter(), accept.rect, crate::pad::PadButton::Menu);
        }
        if accept.clicked() {
            act = Some(Act::LabAccept);
        }
        if let Some(start) = start {
            start_here(ui, start);
        }
        // Why ACCEPT is dark is the head's line, in red (the name row's
        // centre is the shell's notice's).
        if strip {
            notice_at(ui.ctx(), frame, notice, false);
        }
        mechlab_screen::settle_ring(ui.ctx(), view.selected_section, start);
    });
    act
}

/// Whether DISCARD & RETURN's question is up on the touch lab.
pub(super) fn lab_asking(context: &egui::Context) -> bool {
    context
        .data(|d| d.get_temp::<bool>(egui::Id::new(LAB_DISCARD)))
        .unwrap_or(false)
}

/// DISCARD & RETURN's question put up, as the bar's button puts it up with
/// work pending, its focus owed KEEP EDITING.
pub(super) fn lab_ask_discard(context: &egui::Context) {
    context.data_mut(|d| {
        d.insert_temp(egui::Id::new(LAB_DISCARD), true);
        d.insert_temp(egui::Id::new(LAB_DISCARD_FOCUS), true);
    });
    context.request_repaint();
}

/// The touch MechLab's page-local acts (a step, COST DETAILS), applied
/// here; answers whether `act` was one.
pub(super) fn lab_local(context: &egui::Context, act: Act) -> bool {
    match act {
        Act::LabStep(step) => {
            context.data_mut(|d| {
                d.insert_temp(egui::Id::new(LAB_STEP), step);
                d.insert_temp(egui::Id::new(LAB_COSTS), false);
            });
            true
        }
        Act::LabCosts(open) => {
            context.data_mut(|d| d.insert_temp(egui::Id::new(LAB_COSTS), open));
            true
        }
        _ => false,
    }
}
