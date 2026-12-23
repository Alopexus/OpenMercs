// **The Instant Action page, Layout B** (items 09 and 31; the `IAB` board):
// the Mech shown dominates the left of one panel, with its weapons over the
// preview; the two lances and the mission are compact at the right; the
// selector opens as a side panel over them, and the MechLab working copy is a
// page of its own. Drawn with `layout_b`'s parts at the board's own sizes.
use super::design_bay::{self, Screen};
use super::layout_b::{self as lb, B, Face, Look, Tag, tone};
use super::*;
use mercs_shell::instant_action::{
    DIFFICULTIES, MISSIONS, Point, SEED_NOTE, SetupPage, difficulty_note,
};

/// A new seed for ROLL and for each opening from the main menu: the clock's,
/// in six digits (the seed is mixed before use, so a small one flies as well
/// as any).
pub(crate) fn clock_seed() -> u32 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (now.subsec_nanos() ^ (now.as_secs() as u32).wrapping_mul(2_654_435_761)) % 1_000_000
}

/// **The seed an opening from the main menu asks for**: the lever's
/// (`MERCS_INSTANT_ACTION_SEED`, which makes a setup reproducible from a
/// command) where it is a number, else the clock's. ROLL reads the clock
/// whatever the lever says.
pub(crate) fn opening_seed(lever: Option<&str>) -> u32 {
    lever
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or_else(clock_seed)
}

pub(super) fn apply_scenario(page: &mut SetupPage, scenario: &mercs_addons::Scenario) {
    page.roll(scenario.seed);
    page.set_mission(scenario.mission);
    page.set_difficulty(scenario.difficulty);
    for (i, point) in page.enemy.iter_mut().enumerate() {
        *point = if i < usize::from(scenario.enemy_count) {
            Point::Random
        } else {
            Point::Empty
        };
    }
}

fn code(page: &SetupPage, index: usize) -> &str {
    let point = page.point(index);
    page.configuration(point)
        .unwrap_or(if point == Point::Random { "?" } else { "-" })
}

fn choose(page: &mut SetupPage, index: usize, archive: &Archive) {
    page.select(index);
    let codes: Vec<String> = ordered(page)
        .into_iter()
        .flat_map(|chassis| page.roster[chassis].variants.iter().cloned())
        .collect();
    let unlisted: Vec<String> = page
        .roster
        .iter()
        .flat_map(|c| c.unlisted.iter().cloned())
        .collect();
    design_bay::open_on(
        index,
        code(page, index),
        codes.into_iter(),
        &unlisted,
        archive,
    );
}

/// **The roster's chassis in the selector's order**: by tonnage, the Inner
/// Sphere's and then the Clans', with the one-ton battle armour last, as the
/// board lists them.
fn ordered(page: &SetupPage) -> Vec<usize> {
    let mut order: Vec<usize> = (0..page.roster.len()).collect();
    order.sort_by_key(|&i| {
        let c = &page.roster[i];
        let clan = mercs_campaign::catalog::chassis_by_key(&c.key)
            .is_some_and(|row| row.technology_base == 0);
        (c.tonnage <= 1, clan, c.tonnage, c.name.clone(), i)
    });
    order
}
fn accept(page: &mut SetupPage, index: usize, selection: &str) {
    let point = match selection {
        "-" => Point::Empty,
        "?" => Point::Random,
        _ => {
            // A saved design's base may be a configuration the lists leave
            // out (`SetupPage::point_of`).
            let Some(point) = page.point_of(selection) else {
                page.refusal = Some("That design is not available in this roster.".into());
                return;
            };
            point
        }
    };
    page.set_point(index, point);
}

/// One stop of a slot's previous and next: a point, and the player's saved
/// design it flies when it is one.
type Choice = (Point, Option<design_bay::Design>);

/// **Every design a slot can hold, in the selector's order**: what the slot
/// may hold that is no Mech (RANDOM for the enemy, EMPTY for all but YOU and
/// the first enemy), then every chassis in the roster's order, each with
/// its offered variants and then the player's designs saved on it (`saved`,
/// [`design_bay::cycled`], in the selector's order). The page's previous and
/// next buttons step through it.
fn choices(page: &SetupPage, slot: usize, saved: &[design_bay::Design]) -> Vec<Choice> {
    let mut all = Vec::new();
    if (3..6).contains(&slot) {
        all.push((Point::Random, None));
    }
    if matches!(slot, 1 | 2 | 4 | 5) {
        all.push((Point::Empty, None));
    }
    for chassis in ordered(page) {
        let variants = page.roster[chassis].variants.len();
        all.extend((0..variants).map(|variant| (Point::Mech { chassis, variant }, None)));
        for design in saved {
            if let Some(point @ Point::Mech { chassis: on, .. }) = page.point_of(design.code())
                && on == chassis
            {
                all.push((point, Some(design.clone())));
            }
        }
    }
    all
}

/// The previous or next design for a slot, wrapping at the list's ends. A
/// saved design is put in the slot as the selector's USE FOR puts it; any
/// other stop leaves the slot stock.
fn step(page: &mut SetupPage, slot: usize, by: isize, saved: &[design_bay::Design]) {
    let all = choices(page, slot, saved);
    if all.is_empty() {
        return;
    }
    let point = page.point(slot);
    let held = design_bay::design(slot, code(page, slot));
    // Where the slot stands: its saved design, else its variant, else (a
    // design deleted since, on a base the lists leave out) its chassis.
    let at = all
        .iter()
        .position(|(p, d)| *p == point && d.as_ref().is_some_and(|d| d.same(&held)))
        .or_else(|| all.iter().position(|(p, d)| *p == point && d.is_none()))
        .or_else(|| match point {
            Point::Mech { chassis, .. } => all
                .iter()
                .position(|(p, _)| matches!(p, Point::Mech { chassis: c, .. } if *c == chassis)),
            _ => None,
        })
        .unwrap_or(0) as isize;
    let next = (at + by).rem_euclid(all.len() as isize) as usize;
    let (point, design) = all[next].clone();
    match design {
        Some(design) => design_bay::put(slot, design),
        None => design_bay::forget(slot),
    }
    page.set_point(slot, point);
    page.select(slot);
}

/// **The shell harness's still of a saved design reached by the next
/// button**: a painted Timber Wolf saved in a scratch folder (never the
/// player's), YOU on the Timber Wolf's last variant, and one press of next.
/// `false` where the roster has no Timber Wolf or the design cannot be made.
pub(crate) fn review_saved_next(page: &mut SetupPage, source: &Archive) -> bool {
    let folder = std::env::temp_dir().join(format!("mercs-review-saved-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let made = (|| {
        std::fs::create_dir_all(&folder).ok()?;
        let mut draft = mercs_coop::loadout::Draft::new(source, "tbr00std").ok()?;
        draft.modes[1] = true;
        draft
            .set_livery(mercs_campaign::livery::Livery {
                scheme: Some("tiger desert".into()),
                number: Some(42),
                visor: Some("gold".into()),
            })
            .ok()?;
        draft
            .save(&folder.join("review.omd"), "Desert Wolf", false)
            .ok()?;
        let saved = design_bay::cycled_in(source, &folder);
        page.set_point(0, page.point_of("tbr04std")?);
        page.select(0);
        step(page, 0, 1, &saved);
        Some(design_bay::design(0, code(page, 0)).is_saved())
    })();
    let _ = std::fs::remove_dir_all(&folder);
    made == Some(true)
}

/// The panel's places, in points: its heading, its body between the heading
/// and the footer's rule, and the footer's row.
pub(super) struct Frame {
    pub panel: egui::Rect,
    pub inner: egui::Rect,
    pub main: egui::Rect,
    pub foot: egui::Rect,
}

pub(super) fn frame(ui: &Ui, b: B, screen: egui::Rect) -> Frame {
    let panel = if b.touch {
        ui::touch::kit::Frame::of(ui.ctx()).rect(16.0, 12.0, 928.0, 416.0)
    } else {
        screen.shrink2(egui::vec2(b.px(40.0), b.px(22.0)))
    };
    let inner = egui::Rect::from_min_max(
        panel.min + egui::vec2(b.pick(22.0, 14.0), b.pick(20.0, 12.0)),
        panel.max - egui::vec2(b.pick(22.0, 14.0), b.pick(16.0, 10.0)),
    );
    let gap = b.pick(14.0, 10.0);
    let head = b.pick(37.0, 33.0);
    let foot_h = b.pick(36.0, 56.0);
    let foot =
        egui::Rect::from_min_max(egui::pos2(inner.left(), inner.bottom() - foot_h), inner.max);
    let main = egui::Rect::from_min_max(
        egui::pos2(inner.left(), inner.top() + head + gap),
        egui::pos2(inner.right(), foot.top() - b.px(11.0) - gap),
    );
    Frame {
        panel,
        inner,
        main,
        foot,
    }
}

/// The panel with its heading and the line under it, and the footer's rule.
pub(super) fn chrome(painter: &egui::Painter, b: B, f: &Frame, heading: &str, strap: &str) {
    lb::panel(painter, b, f.panel);
    let size = if b.touch { 18.0 } else { 22.0 };
    lb::left(
        painter,
        f.inner.left(),
        f.inner.top() + b.px(size) * 0.5,
        lb::text(painter, b, heading, Face::C7, size, 0.06, None),
        colour(palette::TEXT_TITLE),
    );
    lb::left(
        painter,
        f.inner.left(),
        f.inner.top() + b.px(size + 5.0 + 5.0),
        lb::text(
            painter,
            b,
            strap,
            Face::M4,
            10.0,
            0.08,
            Some(f.inner.width()),
        ),
        colour(palette::TEXT_MUTED),
    );
    lb::rule(
        painter,
        f.inner.left(),
        f.inner.right(),
        f.foot.top() - b.px(11.0),
    );
}

/// **The page.** Answers whether BACK was pressed with nothing of the page's
/// own to close first.
pub(super) fn page(
    ui: &mut Ui,
    shell: &mut Shell,
    archive: &Archive,
    effect: &mut Option<Effect>,
) -> bool {
    let b = B::of(ui.ctx());
    let screen = ui.max_rect();
    let classic = shell.ruleset.rules.preset() == mercs_campaign::ruleset::Preset::Classic;
    let Some(page) = &mut shell.instant_action else {
        return false;
    };
    // A choice made in the selector or applied in the lab.
    let open = design_bay::open_slot();
    if let Some(pick) = design_bay::take(open) {
        accept(page, open, &pick);
    }
    // The working copy's lab takes the shell's place on the next pass
    // (`design_bay::swap_lab`): nothing of this page is drawn meanwhile.
    if design_bay::screen() == Screen::Lab {
        return false;
    }
    let f = frame(ui, b, screen);
    let painter = ui.painter().clone();
    let strap = format!(
        "YOUR LANCE AGAINST A GENERATED MISSION \u{00b7} {} RULES \u{00b7} NO PAY OR SAVES",
        if classic { "CLASSIC" } else { "ENHANCED" }
    );
    chrome(&painter, b, &f, "INSTANT ACTION", &strap);
    let id = ui.id().with("instant-action");
    let mut back = false;
    let mut launch = false;

    if design_bay::screen() == Screen::Mission {
        mission(ui, b, &f, page, id);
        let cy = f.foot.center().y;
        let h = b.pick(32.0, 48.0);
        let w = lb::button_width(&painter, b, "BACK", Look::Outline, 16.0);
        let at =
            egui::Rect::from_min_size(egui::pos2(f.foot.left(), cy - h * 0.5), egui::vec2(w, h));
        let done_w = lb::button_width(
            &painter,
            b,
            "DONE",
            Look::Primary,
            if b.touch { 34.0 } else { 18.0 },
        );
        let done = egui::Rect::from_min_max(
            egui::pos2(f.foot.right() - done_w, f.foot.top()),
            f.foot.max,
        );
        lb::left(
            &painter,
            at.right() + b.px(10.0),
            cy,
            lb::text(
                &painter,
                b,
                SEED_NOTE,
                Face::M4,
                10.0,
                0.0,
                Some(done.left() - at.right() - b.px(20.0)),
            ),
            colour(palette::TEXT_MUTED),
        );
        if lb::button(
            ui,
            b,
            at,
            id.with("mission-back"),
            "BACK",
            Look::Outline,
            true,
        )
        .clicked()
            | lb::button(
                ui,
                b,
                done,
                id.with("mission-done"),
                "DONE",
                Look::Primary,
                true,
            )
            .clicked()
        {
            design_bay::back();
        }
        return false;
    }

    let picking = design_bay::screen() == Screen::Selector;
    let slot = if picking { open.min(5) } else { page.selected };
    // The keys on the roster: the slot, its previous and next, the selector
    // and the lab. Keys typed into a field never reach these.
    if !picking && !ui.ctx().wants_keyboard_input() {
        let pressed = |key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
        if pressed(egui::Key::ArrowDown) {
            page.select((slot + 1) % 6);
        }
        if pressed(egui::Key::ArrowUp) {
            page.select((slot + 5) % 6);
        }
        let by = pressed(egui::Key::ArrowRight) as isize - pressed(egui::Key::ArrowLeft) as isize;
        if by != 0 {
            step(page, slot, by, &design_bay::cycled(archive));
        }
        if pressed(egui::Key::Enter) {
            choose(page, slot, archive);
        }
        if pressed(egui::Key::L) && page.configuration(page.point(slot)).is_some() {
            design_bay::edit(slot, code(page, slot), archive);
        }
    }
    let slot = if picking { slot } else { page.selected };
    let side_w = b.pick(300.0, 392.0);
    let picker_w = b.pick(372.0, 452.0);
    let column_gap = b.px(18.0);
    let left = egui::Rect::from_min_max(
        f.main.min,
        egui::pos2(f.main.right() - side_w - column_gap, f.main.bottom()),
    );
    let side = egui::Rect::from_min_max(
        egui::pos2(f.main.right() - side_w, f.main.top()),
        f.main.max,
    );

    // The right first: the two lances and (on the desktop) the mission. They
    // are made before the buttons under the preview so the pad's first step
    // and the keys' Tab start on the lance.
    if !picking {
        let mut y = side.top();
        let lance_gap = b.pick(10.0, 8.0);
        let lance_w = if b.touch {
            (side.width() - lance_gap) * 0.5
        } else {
            side.width()
        };
        let row_h = b.pick(30.0, 48.0);
        let mut bottom = y;
        for (lance, (title, start)) in [("YOUR LANCE", 0), ("ENEMY LANCE", 3)]
            .into_iter()
            .enumerate()
        {
            let x = if b.touch {
                side.left() + lance as f32 * (lance_w + lance_gap)
            } else {
                side.left()
            };
            let mut ly = if b.touch { side.top() } else { y };
            let mut tons = 0;
            let mut random = 0;
            for i in start..start + 3 {
                match page.point(i) {
                    Point::Mech { chassis, .. } => {
                        tons += page.roster.get(chassis).map_or(0, |c| c.tonnage)
                    }
                    Point::Random => random += 1,
                    Point::Empty => {}
                }
            }
            let heading = lb::heading(&painter, b, egui::pos2(x, ly), title);
            lb::left(
                &painter,
                heading.right() + b.px(6.0),
                heading.center().y,
                lb::text(
                    &painter,
                    b,
                    &match (tons, random) {
                        (0, 0) => "empty".to_owned(),
                        (0, n) => format!("{n} random"),
                        (t, 0) => format!("{t} t"),
                        (t, n) => format!("{t} t + {n} random"),
                    },
                    Face::M5,
                    10.0,
                    0.0,
                    None,
                ),
                colour(palette::TEXT_BODY),
            );
            ly += b.px(10.0 + 4.0);
            for i in start..start + 3 {
                let r = egui::Rect::from_min_size(egui::pos2(x, ly), egui::vec2(lance_w, row_h));
                let d = design_bay::design(i, code(page, i));
                let (row, open) = lance_row(
                    ui,
                    b,
                    r,
                    id.with(("slot", i)),
                    design_bay::caption(i),
                    &d.label(archive),
                    d.tons(),
                    page.selected == i,
                );
                if row.clicked() {
                    page.select(i);
                    design_bay::clear_notice();
                }
                if row.double_clicked() || open.clicked() {
                    choose(page, i, archive);
                }
                ly += row_h + b.px(4.0);
            }
            bottom = ly - b.px(4.0);
            if !b.touch {
                y = bottom + lance_gap;
            }
        }
        if !b.touch {
            let boxed = egui::Rect::from_min_size(
                egui::pos2(side.left(), bottom + b.px(10.0)),
                egui::vec2(side.width(), b.px(88.0)),
            );
            lb::boxed(&painter, boxed, tone::black(0.35), tone::white(0.14));
            let inner = boxed.shrink(b.px(10.0));
            let small_h = b.px(20.0);
            lb::heading(
                &painter,
                b,
                egui::pos2(inner.left(), inner.top() + b.px(5.0)),
                "MISSION",
            );
            let w = lb::button_width(&painter, b, "CHANGE", Look::Small, 7.0);
            let at = egui::Rect::from_min_size(
                egui::pos2(inner.right() - w, inner.top()),
                egui::vec2(w, small_h),
            );
            if lb::button(
                ui,
                b,
                at,
                id.with("mission-change"),
                "CHANGE",
                Look::Small,
                true,
            )
            .clicked()
            {
                design_bay::mission();
            }
            lb::left(
                &painter,
                inner.left(),
                inner.top() + b.px(20.0 + 6.0 + 8.0),
                lb::text(
                    &painter,
                    b,
                    &mission_line(page),
                    Face::C7,
                    13.0,
                    0.05,
                    Some(inner.width()),
                ),
                colour(palette::TEXT_TITLE),
            );
            let w = lb::button_width(&painter, b, "ROLL", Look::Small, 7.0);
            let at = egui::Rect::from_min_size(
                egui::pos2(inner.right() - w, inner.bottom() - small_h),
                egui::vec2(w, small_h),
            );
            if lb::button(
                ui,
                b,
                at,
                id.with("mission-roll"),
                "ROLL",
                Look::Small,
                true,
            )
            .clicked()
            {
                page.roll(clock_seed());
            }
            lb::left(
                &painter,
                inner.left(),
                at.center().y,
                lb::text(
                    &painter,
                    b,
                    &seed_line(page),
                    Face::M4,
                    10.0,
                    0.0,
                    Some(at.left() - inner.left() - b.px(8.0)),
                ),
                colour(palette::TEXT_BODY),
            );
        }
    }

    // The left: the Mech shown, and the buttons under its preview.
    let shown = design_bay::shown(slot, code(page, slot), archive);
    let has_mech = page.configuration(page.point(slot)).is_some();
    let btn_h = b.pick(32.0, 48.0);
    let block = egui::Rect::from_min_max(
        left.min,
        egui::pos2(left.right(), left.bottom() - btn_h - b.px(6.0)),
    );
    let mut chips = vec![(design_bay::caption(slot), Tag::Solid)];
    if shown.previewing {
        chips.push(("PREVIEWING \u{00b7} NOT CHOSEN YET", Tag::Dashed));
    } else if shown.design.origin() == design_bay::Origin::Edited {
        chips.push(("EDITED \u{00b7} UNSAVED", Tag::Green));
    } else if shown.design.origin() == design_bay::Origin::Saved {
        chips.push(("SAVED DESIGN", Tag::Green));
    }
    let clear = f.panel.right() - picker_w - b.pick(22.0, 14.0) - b.px(12.0) - left.left();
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
    let by = left.bottom() - btn_h;
    let arrow_w = b.pick(28.0, 48.0);
    let mut x = left.left();
    let place = |x: &mut f32, w: f32| {
        let r = egui::Rect::from_min_size(egui::pos2(*x, by), egui::vec2(w, btn_h));
        *x += w + b.px(8.0);
        r
    };
    let prev = place(&mut x, arrow_w);
    let change_w = lb::button_width(
        &painter,
        b,
        "CHANGE MECH",
        Look::Amber,
        if b.touch { 18.0 } else { 14.0 },
    );
    let change = place(&mut x, change_w);
    let next = place(&mut x, arrow_w);
    let edit_w = lb::button_width(
        &painter,
        b,
        "EDIT A COPY IN MECHLAB",
        Look::Outline,
        if b.touch { 16.0 } else { 14.0 },
    );
    let edit = place(&mut x, edit_w);
    // The Mech stands partly behind this row: a dark glass under each
    // button keeps its words readable over it.
    for under in [prev, change, next, edit] {
        painter.rect_filled(under, 0.0, tone::black(0.6));
    }
    let mut by_step = 0;
    if arrow(ui, b, prev, id.with("previous"), false).clicked() {
        by_step = -1;
    }
    if lb::button(
        ui,
        b,
        change,
        id.with("change"),
        "CHANGE MECH",
        Look::Amber,
        true,
    )
    .clicked()
        && !picking
    {
        choose(page, slot, archive);
    }
    if arrow(ui, b, next, id.with("next"), true).clicked() {
        by_step = 1;
    }
    if by_step != 0 {
        if picking {
            design_bay::step_highlight(by_step);
        } else {
            step(page, slot, by_step, &design_bay::cycled(archive));
        }
    }
    if lb::button(
        ui,
        b,
        edit,
        id.with("edit"),
        "EDIT A COPY IN MECHLAB",
        Look::Outline,
        has_mech && !picking,
    )
    .clicked()
    {
        design_bay::edit(slot, code(page, slot), archive);
    }

    // The footer: BACK, (on touch) the mission, what LAUNCH launches, LAUNCH.
    let cy = f.foot.center().y;
    let back_w = lb::button_width(&painter, b, "BACK", Look::Outline, 16.0);
    let back_at = egui::Rect::from_min_size(
        egui::pos2(f.foot.left(), cy - btn_h * 0.5),
        egui::vec2(back_w, btn_h),
    );
    if lb::button(ui, b, back_at, id.with("back"), "BACK", Look::Outline, true).clicked()
        && !design_bay::back()
    {
        back = true;
    }
    let mut line_left = back_at.right() + b.px(10.0);
    if b.touch {
        let top = lb::text(
            &painter,
            b,
            "MISSION \u{00b7} TAP TO CHANGE",
            Face::C6,
            10.0,
            0.14,
            None,
        );
        let name = lb::text(
            &painter,
            b,
            &mission_short(page),
            Face::C7,
            13.0,
            0.05,
            None,
        );
        let w = top.size().x.max(name.size().x) + b.px(28.0);
        let at = egui::Rect::from_min_size(
            egui::pos2(line_left, cy - b.px(24.0)),
            egui::vec2(w, b.px(48.0)),
        );
        let response = ui::follow_focus(ui.interact(at, id.with("mission"), egui::Sense::click()));
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "MISSION"));
        lb::boxed(
            &painter,
            at,
            tone::black(0.35),
            tone::white(if response.has_focus() { 0.5 } else { 0.2 }),
        );
        lb::left(
            &painter,
            at.left() + b.px(14.0),
            cy - b.px(9.0),
            top,
            colour(palette::AMBER_DIM),
        );
        lb::left(
            &painter,
            at.left() + b.px(14.0),
            cy + b.px(8.0),
            name,
            colour(palette::TEXT_TITLE),
        );
        if response.has_focus() {
            ui::touch::kit::ring(&painter, at, ui::touch::kit::Ring::Outside);
        }
        if response.clicked() && !picking {
            design_bay::mission();
        }
        line_left = at.right() + b.px(10.0);
    }
    let launch_w = lb::button_width(
        &painter,
        b,
        "LAUNCH",
        Look::Go,
        if b.touch { 34.0 } else { 18.0 },
    );
    let launch_at = egui::Rect::from_min_max(
        egui::pos2(f.foot.right() - launch_w, f.foot.top()),
        f.foot.max,
    );
    let line_right = if picking {
        f.panel.right() - picker_w - b.px(8.0)
    } else {
        launch_at.left() - b.px(10.0)
    };
    let (line, ink) = match (&page.refusal, design_bay::status()) {
        (Some(why), _) => (why.clone(), tone::RED_INK),
        (None, Some(why)) => (why, tone::RED_INK),
        _ => (launch_line(page, archive), colour(palette::TEXT_MUTED)),
    };
    if line_right > line_left {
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
                Some(line_right - line_left),
            ),
            ink,
        );
    }
    if !picking {
        let pressed = lb::button(
            ui,
            b,
            launch_at,
            id.with("launch"),
            "LAUNCH",
            Look::Go,
            true,
        );
        // Menu (Options) is LAUNCH here (ADR 0274, 0303).
        crate::pad_badges::badge(ui.painter(), pressed.rect, crate::pad::PadButton::Menu);
        if pressed.clicked() {
            launch = true;
        }
    }

    // The notice across the top after APPLY.
    if let Some(words) = design_bay::notice() {
        let galley = lb::text(
            &painter,
            b,
            &words,
            Face::C7,
            12.0,
            0.12,
            Some(f.panel.width() - b.px(80.0)),
        );
        let at = egui::Rect::from_center_size(
            egui::pos2(f.panel.center().x, f.panel.top() + b.px(14.0 + 14.0)),
            galley.size() + egui::vec2(b.px(28.0), b.px(16.0)),
        );
        painter.rect_filled(
            at,
            0.0,
            egui::Color32::from_rgba_unmultiplied(26, 20, 16, 235),
        );
        lb::outline(&painter, at, 1.0, colour(palette::AMBER));
        lb::centred(&painter, at.center(), galley, colour(palette::AMBER_BRIGHT));
    }

    // The selector, over the right of the panel.
    if picking {
        let at = egui::Rect::from_min_max(
            egui::pos2(f.panel.right() - picker_w, f.panel.top()),
            f.panel.max,
        )
        .shrink(1.0);
        let code = code(page, slot).to_owned();
        design_bay::selector(ui, b, at, &code);
    }
    if launch {
        design_bay::clear_notice();
        let produced = design_bay::launch(shell, archive);
        if !matches!(produced, Effect::None) {
            *effect = Some(produced);
        }
    }
    back
}

/// The previous or next button: a chevron in a hairline box.
pub(super) fn arrow(
    ui: &mut Ui,
    b: B,
    rect: egui::Rect,
    id: egui::Id,
    forward: bool,
) -> egui::Response {
    let label = if forward {
        "Next Mech for this slot"
    } else {
        "Previous Mech for this slot"
    };
    let response = lb::button(ui, b, rect, id, "", Look::Outline, true).on_hover_text(label);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let (c, k) = (rect.center(), b.pick(3.5, 5.0));
    let dir = if forward { 1.0 } else { -1.0 };
    let stroke = egui::Stroke::new(b.px(1.6), colour(palette::TEXT));
    let tip = c + egui::vec2(dir * k * 0.6, 0.0);
    ui.painter()
        .line_segment([c + egui::vec2(-dir * k * 0.6, -k), tip], stroke);
    ui.painter()
        .line_segment([c + egui::vec2(-dir * k * 0.6, k), tip], stroke);
    response
}

/// **A lance row** (the component sheet's "lance row"): the slot, the Mech
/// and its tonnage, pressed to preview it, and the search button at its
/// right, pressed to choose for it. Two lines on touch.
#[allow(clippy::too_many_arguments)]
fn lance_row(
    ui: &mut Ui,
    b: B,
    rect: egui::Rect,
    id: egui::Id,
    cap: &str,
    name: &str,
    tons: i32,
    active: bool,
) -> (egui::Response, egui::Response) {
    let open_w = b.pick(30.0, 46.0);
    let row_at =
        egui::Rect::from_min_max(rect.min, egui::pos2(rect.right() - open_w, rect.bottom()));
    let open_at = egui::Rect::from_min_max(egui::pos2(rect.right() - open_w, rect.top()), rect.max);
    let row = ui::follow_focus(ui.interact(row_at, id, egui::Sense::click()));
    super::menu_pages::claim_focus(ui, &row);
    row.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            true,
            active,
            format!("{cap} {name}"),
        )
    });
    let open = ui::follow_focus(ui.interact(open_at, id.with("open"), egui::Sense::click()));
    open.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            format!("Choose a Mech for {cap}"),
        )
    });
    let painter = ui.painter().clone();
    let hot = row.hovered() || row.has_focus();
    painter.rect_filled(
        rect,
        0.0,
        if active {
            tone::amber(0.10)
        } else {
            tone::black(0.35)
        },
    );
    if hot && !active {
        painter.rect_filled(row_at, 0.0, tone::white(0.05));
    }
    lb::outline(
        &painter,
        rect,
        1.0,
        if active {
            colour(palette::AMBER)
        } else {
            tone::white(if hot { 0.3 } else { 0.12 })
        },
    );
    let has_mech = tons > 0;
    let name_ink = if !has_mech {
        colour(palette::TEXT_MUTED)
    } else if active {
        colour(palette::AMBER_BRIGHT)
    } else {
        colour(palette::TEXT_TITLE)
    };
    let weight = if has_mech {
        format!("{tons} t")
    } else {
        String::new()
    };
    let cy = rect.center().y;
    if b.touch {
        let x = rect.left() + b.px(8.0);
        let tons_galley = lb::text(&painter, b, &weight, Face::M4, 9.5, 0.0, None);
        let tons_w = tons_galley.size().x;
        lb::right(
            &painter,
            row_at.right() - b.px(6.0),
            rect.top() + b.px(13.0),
            tons_galley,
            colour(palette::TEXT_MUTED),
        );
        lb::left(
            &painter,
            x,
            cy - b.px(9.0),
            lb::text(&painter, b, cap, Face::C6, 10.0, 0.12, None),
            if active {
                tone::AMBER_MID
            } else {
                colour(palette::TEXT_MUTED)
            },
        );
        let _ = tons_w;
        lb::left(
            &painter,
            x,
            cy + b.px(8.0),
            lb::text(
                &painter,
                b,
                name,
                Face::C7,
                14.0,
                0.04,
                Some(row_at.width() - b.px(16.0)),
            ),
            name_ink,
        );
    } else {
        let x = rect.left() + b.px(8.0);
        lb::left(
            &painter,
            x,
            cy,
            lb::text(&painter, b, cap, Face::C6, 10.0, 0.12, None),
            colour(palette::TEXT_MUTED),
        );
        let tons_galley = lb::text(&painter, b, &weight, Face::M4, 9.5, 0.0, None);
        let tons_left = lb::right(
            &painter,
            row_at.right() - b.px(8.0),
            cy,
            tons_galley,
            colour(palette::TEXT_MUTED),
        );
        let name_x = x + b.px(54.0 + 6.0);
        lb::left(
            &painter,
            name_x,
            cy,
            lb::text(
                &painter,
                b,
                name,
                Face::C7,
                13.0,
                0.04,
                Some(tons_left - b.px(6.0) - name_x),
            ),
            name_ink,
        );
    }
    // The search button.
    let open_hot = open.hovered() || open.has_focus();
    if open_hot {
        painter.rect_filled(open_at.shrink(1.0), 0.0, tone::amber(0.18));
    }
    painter.rect_filled(
        egui::Rect::from_min_size(open_at.min, egui::vec2(1.0, open_at.height())),
        0.0,
        tone::white(0.14),
    );
    lb::magnifier(
        &painter,
        b,
        open_at.center(),
        13.0,
        if open_hot {
            colour(palette::AMBER_BRIGHT)
        } else {
            tone::AMBER_MID
        },
    );
    if b.touch {
        for (r, at) in [(&row, row_at), (&open, open_at)] {
            if r.has_focus() {
                ui::touch::kit::ring(&painter, at, ui::touch::kit::Ring::Inside);
            }
        }
    }
    (
        row.on_hover_cursor(egui::CursorIcon::PointingHand),
        open.on_hover_cursor(egui::CursorIcon::PointingHand),
    )
}

fn named<T: Copy + PartialEq>(table: &[(T, &'static str)], value: T) -> &'static str {
    table.iter().find(|(v, _)| *v == value).map_or("", |m| m.1)
}

/// "SEARCH AND DESTROY · MEDIUM".
fn mission_line(page: &SetupPage) -> String {
    format!(
        "{} \u{00b7} {}",
        named(&MISSIONS, page.mission),
        named(&DIFFICULTIES, page.difficulty)
    )
}

/// "Random planet · seed 32202".
fn seed_line(page: &SetupPage) -> String {
    let planet = match page.planet {
        None => "Random planet".to_owned(),
        Some(_) => {
            let name = page.planet_label();
            let mut letters = name.chars();
            letters
                .next()
                .map(|first| first.to_string() + &letters.as_str().to_lowercase())
                .unwrap_or_default()
        }
    };
    format!("{planet} \u{00b7} seed {}", page.seed_text)
}

/// The touch footer's line: "S AND D · MEDIUM · RANDOM · 32202".
fn mission_short(page: &SetupPage) -> String {
    let mission = match named(&MISSIONS, page.mission) {
        "SEARCH AND DESTROY" => "S AND D",
        other => other,
    };
    format!(
        "{mission} \u{00b7} {} \u{00b7} {} \u{00b7} {}",
        named(&DIFFICULTIES, page.difficulty),
        page.planet_label(),
        page.seed_text
    )
}

/// What LAUNCH launches: every Mech named by its slot, and the random ones
/// counted.
fn launch_line(page: &SetupPage, archive: &Archive) -> String {
    let mut parts = Vec::new();
    let mut random = 0;
    for i in 0..6 {
        match page.point(i) {
            Point::Mech { .. } => parts.push(format!(
                "{} {}",
                design_bay::caption(i).to_lowercase(),
                design_bay::design(i, code(page, i)).label(archive)
            )),
            Point::Random => random += 1,
            Point::Empty => {}
        }
    }
    if random > 0 {
        parts.push(format!("{random} random"));
    }
    format!("Launches {}", parts.join(" \u{00b7} "))
}

/// **The mission's page** (CHANGE): its type, difficulty, planet and seed.
/// No board draws it; it takes the panel's body in the boards' type.
fn mission(ui: &mut Ui, b: B, f: &Frame, page: &mut SetupPage, id: egui::Id) {
    let painter = ui.painter().clone();
    let width = f.main.width().min(b.px(560.0));
    let left = f.main.left();
    let row_h = b.pick(30.0, 48.0);
    let gap = b.pick(12.0, 6.0);
    let size = if b.touch { 13.0 } else { 11.0 };
    let mut y = f.main.top();
    let options = |ui: &mut Ui,
                   y: &mut f32,
                   heading: &str,
                   table: &[(u8, &'static str)],
                   now: u8,
                   key: &str|
     -> Option<u8> {
        let mut picked = None;
        let (mut x, top) = (left, *y);
        let head_w = if b.touch {
            lb::heading(
                &painter,
                b,
                egui::pos2(left, top + row_h * 0.5 - b.px(5.0)),
                heading,
            );
            x += b.px(96.0);
            b.px(96.0)
        } else {
            lb::heading(&painter, b, egui::pos2(left, top), heading);
            *y += b.px(10.0 + 5.0);
            0.0
        };
        let w = (width - head_w - (table.len() as f32 - 1.0) * b.px(6.0)) / table.len() as f32;
        for (value, label) in table {
            let r = egui::Rect::from_min_size(egui::pos2(x, *y), egui::vec2(w, row_h));
            if lb::tab(
                ui,
                b,
                r,
                id.with((key, *value)),
                label,
                now == *value,
                false,
                size,
            )
            .clicked()
            {
                picked = Some(*value);
            }
            x += w + b.px(6.0);
        }
        *y += row_h + gap;
        picked
    };
    if let Some(m) = options(ui, &mut y, "MISSION", &MISSIONS, page.mission, "type") {
        page.set_mission(m);
    }
    if let Some(d) = options(
        ui,
        &mut y,
        "DIFFICULTY",
        &DIFFICULTIES,
        page.difficulty,
        "difficulty",
    ) {
        page.set_difficulty(d);
    }
    if !b.touch {
        lb::left(
            &painter,
            left,
            y - gap + b.px(8.0),
            lb::text(
                &painter,
                b,
                difficulty_note(),
                Face::B4,
                11.0,
                0.0,
                Some(width),
            ),
            colour(palette::TEXT_BODY),
        );
        y += b.px(14.0);
    }
    // The planet, between its previous and next.
    let head_w = if b.touch {
        lb::heading(
            &painter,
            b,
            egui::pos2(left, y + row_h * 0.5 - b.px(5.0)),
            "PLANET",
        );
        b.px(96.0)
    } else {
        lb::heading(&painter, b, egui::pos2(left, y), "PLANET");
        y += b.px(10.0 + 5.0);
        0.0
    };
    let arrow_w = b.pick(28.0, 48.0);
    let x = left + head_w;
    let prev = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(arrow_w, row_h));
    let next = egui::Rect::from_min_size(
        egui::pos2(left + width - arrow_w, y),
        egui::vec2(arrow_w, row_h),
    );
    let value = egui::Rect::from_min_max(
        egui::pos2(prev.right() + b.px(6.0), y),
        egui::pos2(next.left() - b.px(6.0), y + row_h),
    );
    lb::boxed(&painter, value, tone::black(0.35), tone::white(0.14));
    lb::centred(
        &painter,
        value.center(),
        lb::text(
            &painter,
            b,
            &page.planet_label(),
            Face::C7,
            13.0,
            0.06,
            Some(value.width() - b.px(12.0)),
        ),
        colour(palette::TEXT_TITLE),
    );
    if arrow(ui, b, prev, id.with("planet-previous"), false).clicked() {
        page.cycle_planet(-1);
    }
    if arrow(ui, b, next, id.with("planet-next"), true).clicked() {
        page.cycle_planet(1);
    }
    y += row_h + gap;
    // The seed, ROLL and COPY.
    let head_w = if b.touch {
        lb::heading(
            &painter,
            b,
            egui::pos2(left, y + row_h * 0.5 - b.px(5.0)),
            "SEED",
        );
        b.px(96.0)
    } else {
        lb::heading(&painter, b, egui::pos2(left, y), "SEED");
        y += b.px(10.0 + 5.0);
        0.0
    };
    let field =
        egui::Rect::from_min_size(egui::pos2(left + head_w, y), egui::vec2(b.px(150.0), row_h));
    let mut text = page.seed_text.clone();
    let response = lb::field(
        ui,
        b,
        field,
        id.with("seed"),
        &mut text,
        "Seed",
        14.0,
        10.0,
        0.0,
        false,
        false,
    );
    crate::osk::offer(ui.ctx(), &response, "Seed", &text, false);
    if text != page.seed_text {
        let text: String = text.chars().take(10).collect();
        page.type_seed(&text);
    }
    let mut x = field.right() + b.px(6.0);
    for (label, key) in [("ROLL", "roll"), ("COPY", "copy")] {
        let w = lb::button_width(&painter, b, label, Look::Outline, 14.0);
        let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, row_h));
        if lb::button(ui, b, r, id.with(key), label, Look::Outline, true).clicked() {
            if key == "roll" {
                page.roll(clock_seed());
            } else {
                let _ = crate::clipboard::set_text(&page.seed.to_string());
            }
        }
        x += w + b.px(6.0);
    }
    y += row_h + b.px(8.0);
    if let Some(why) = &page.refusal {
        lb::left(
            &painter,
            left,
            y + b.px(6.0),
            lb::text(&painter, b, why, Face::B4, 11.0, 0.0, Some(f.main.width())),
            tone::RED_INK,
        );
    }
}

#[cfg(test)]
fn empty_setup() -> SetupPage {
    SetupPage {
        open: true,
        roster: Vec::new(),
        planets: Vec::new(),
        player: [Point::Empty; 3],
        enemy: [Point::Random; 3],
        mission: 0,
        difficulty: 1,
        planet: None,
        seed: 0,
        seed_text: String::new(),
        selected: 0,
        refusal: None,
        built: None,
    }
}

/// **Each opening from the main menu is a new mission; a page still up keeps
/// the one it has**, a typed seed included, and the other choices stay.
#[cfg(test)]
#[test]
fn an_opening_from_the_menu_draws_a_seed_and_the_rest_stays() {
    let mut page = empty_setup();
    page.mission = 2;
    page.type_seed("32202");
    page.show(7);
    assert_eq!((page.seed, page.seed_text.as_str()), (32202, "32202"));
    page.open = false;
    page.type_seed("12x");
    page.show(7);
    assert!(page.open && page.refusal.is_none());
    assert_eq!((page.seed, page.seed_text.as_str()), (7, "7"));
    assert_eq!((page.mission, page.enemy), (2, [Point::Random; 3]));
    // The tests' lever decides it where it is a number.
    assert_eq!(opening_seed(Some(" 32202 ")), 32202);
    assert!(opening_seed(Some("a word")) < 1_000_000);
}

/// **The previous and next buttons step through every design a slot can
/// hold**, variants included, in the selector's order, and wrap. The first
/// build stepped chassis with one pair of buttons and variants with another.
#[cfg(test)]
fn two_chassis() -> SetupPage {
    let mut page = empty_setup();
    for (key, variants) in [("abc", 2), ("xyz", 1)] {
        page.roster
            .push(mercs_shell::instant_action::ChassisChoice {
                key: key.into(),
                name: key.to_uppercase(),
                tonnage: 50,
                variants: (0..variants).map(|v| format!("{key}0{v}std")).collect(),
                unlisted: vec![format!("{key}50std")],
            });
    }
    page
}

#[cfg(test)]
fn points(page: &SetupPage, slot: usize, saved: &[design_bay::Design]) -> Vec<Point> {
    choices(page, slot, saved)
        .into_iter()
        .map(|(p, _)| p)
        .collect()
}

#[cfg(test)]
#[test]
fn previous_and_next_step_every_variant_and_what_the_slot_allows() {
    let mut page = two_chassis();
    let mech = |chassis, variant| Point::Mech { chassis, variant };
    // YOU: Mechs only, and never a configuration the lists leave out.
    assert_eq!(points(&page, 0, &[]), [mech(0, 0), mech(0, 1), mech(1, 0)]);
    // A friend may be EMPTY; the first enemy RANDOM; the others either.
    assert_eq!(points(&page, 1, &[])[0], Point::Empty);
    assert_eq!(points(&page, 3, &[])[..1], [Point::Random]);
    assert_eq!(points(&page, 4, &[])[..2], [Point::Random, Point::Empty]);
    page.player[0] = mech(0, 0);
    step(&mut page, 0, 1, &[]);
    assert_eq!(
        page.player[0],
        mech(0, 1),
        "the next variant of the chassis"
    );
    step(&mut page, 0, 1, &[]);
    assert_eq!(page.player[0], mech(1, 0), "then the next chassis");
    step(&mut page, 0, 1, &[]);
    assert_eq!(page.player[0], mech(0, 0), "and round to the first");
    step(&mut page, 0, -1, &[]);
    assert_eq!(page.player[0], mech(1, 0));
    step(&mut page, 4, -1, &[]);
    assert_eq!(
        page.enemy[1],
        mech(1, 0),
        "back from RANDOM wraps to the last Mech"
    );
}

/// **A player's saved designs follow their chassis's variants** on the
/// previous and next buttons, in the order given (the selector's), a design
/// on a base the lists leave out among them; one on a chassis the roster
/// lacks is not reached. A step onto a saved design puts it in the slot;
/// a step off it leaves the slot stock.
#[cfg(test)]
#[test]
fn previous_and_next_reach_the_players_saved_designs_after_their_chassis() {
    let mut page = two_chassis();
    let mech = |chassis, variant| Point::Mech { chassis, variant };
    let saved = [
        design_bay::saved_for_test("abc01std", "Alpha"),
        design_bay::saved_for_test("qqq00std", "Elsewhere"),
        design_bay::saved_for_test("xyz00std", "Mid"),
        design_bay::saved_for_test("abc50std", "Zulu"),
    ];
    assert_eq!(
        points(&page, 0, &saved),
        [
            mech(0, 0),
            mech(0, 1),
            mech(0, 1),
            mech(0, 2),
            mech(1, 0),
            mech(1, 0)
        ]
    );
    let titles: Vec<Option<String>> = choices(&page, 4, &saved)
        .into_iter()
        .map(|(_, d)| d.map(|d| d.title().to_owned()))
        .collect();
    assert_eq!(
        titles,
        [
            None,
            None,
            None,
            None,
            Some("Alpha".into()),
            Some("Zulu".into()),
            None,
            Some("Mid".into())
        ],
        "an enemy point too, after RANDOM and EMPTY"
    );
    page.player[0] = mech(0, 1);
    step(&mut page, 0, 1, &saved);
    assert_eq!(page.player[0], mech(0, 1));
    assert!(design_bay::design(0, "abc01std").same(&saved[0]), "Alpha");
    step(&mut page, 0, 1, &saved);
    assert_eq!(page.player[0], mech(0, 2));
    assert!(design_bay::design(0, "abc50std").same(&saved[3]), "Zulu");
    step(&mut page, 0, 1, &saved);
    assert_eq!(page.player[0], mech(1, 0));
    assert!(!design_bay::design(0, "xyz00std").is_saved(), "stock again");
    step(&mut page, 0, -1, &saved);
    assert!(
        design_bay::design(0, "abc50std").same(&saved[3]),
        "back to Zulu"
    );
    step(&mut page, 0, -1, &saved);
    step(&mut page, 0, -1, &saved);
    assert_eq!(page.player[0], mech(0, 1));
    assert!(!design_bay::design(0, "abc01std").is_saved(), "ABC01STD");
    // Both ends wrap: before the first variant, the last chassis's last
    // saved design; after it, the first variant.
    page.player[0] = mech(0, 0);
    step(&mut page, 0, -1, &saved);
    assert!(design_bay::design(0, "xyz00std").same(&saved[2]), "Mid");
    step(&mut page, 0, 1, &saved);
    assert_eq!(page.player[0], mech(0, 0));
    design_bay::forget(0);
}

/// **On the archive, YOU's next from the Timber Wolf's last variant is the
/// player's saved Timber Wolf**, then his other one (built on `tbr50std`,
/// which the lists leave out), then the next chassis; an unreadable file is
/// not reached and the Atlas's saved design follows the Atlas. LAUNCH on the
/// saved design flies it as the selector's USE FOR would: its armour, its
/// fire modes and its paint, and the preview shows it.
#[cfg(test)]
#[test]
#[ignore = "needs MERCS_PRJ"]
fn a_seat_steps_onto_a_saved_design_and_flies_it() {
    use mercs_campaign::{coop::LabEdit, lab::ArmourSide, livery::Livery};
    use mercs_coop::loadout::Draft;
    let path = std::path::PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
    let archive = Archive::open(std::fs::read(&path).unwrap())
        .unwrap()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    let folder = std::env::temp_dir().join(format!("ia-saved-cycle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut brawler = Draft::new(&archive, "tbr00std").unwrap();
    brawler
        .edit(LabEdit::Armour {
            section: 1,
            side: ArmourSide::Front,
            delta: -1,
        })
        .unwrap();
    brawler.modes[2] = true;
    brawler
        .set_livery(Livery {
            scheme: Some("tiger desert".into()),
            number: Some(42),
            visor: Some("gold".into()),
        })
        .unwrap();
    brawler
        .save(&folder.join("brawler.omd"), "Wolf Brawler", false)
        .unwrap();
    Draft::new(&archive, "tbr50std")
        .unwrap()
        .save(&folder.join("fifty.omd"), "Wolf On Fifty", false)
        .unwrap();
    Draft::new(&archive, "atl00std")
        .unwrap()
        .save(&folder.join("atlas.omd"), "Atlas Saved", false)
        .unwrap();
    std::fs::write(folder.join("broken.omd"), b"not a design").unwrap();
    let saved = design_bay::cycled_in(&archive, &folder);
    let titles: Vec<&str> = saved.iter().map(design_bay::Design::title).collect();
    assert_eq!(
        titles,
        ["Atlas Saved", "Wolf Brawler", "Wolf On Fifty"],
        "by name, the unreadable one left out"
    );

    let mut shell = Shell::new(mercs_shell::saves::SaveStore::new(
        std::env::temp_dir().join("ia-saved-cycle-saves"),
    ));
    shell.open_instant_action_setup(&archive, 32202);
    let page = shell.instant_action.as_mut().unwrap();
    let all = choices(page, 0, &saved);
    let named: Vec<String> = all
        .iter()
        .map(|(p, d)| match d {
            Some(d) => format!("saved {}", d.title()),
            None => page.configuration(*p).unwrap_or("-").to_owned(),
        })
        .collect();
    let after = |code: &str| named[named.iter().position(|n| n == code).unwrap() + 1].clone();
    assert_eq!(after("tbr04std"), "saved Wolf Brawler");
    assert_eq!(after("saved Wolf Brawler"), "saved Wolf On Fifty");
    assert!(!after("saved Wolf On Fifty").starts_with("tbr"));
    assert_eq!(after("atl01std"), "saved Atlas Saved");
    assert_eq!(
        named.iter().filter(|n| n.starts_with("saved")).count(),
        3,
        "each saved design once, after its own chassis"
    );
    // The Timber Wolf's stops, by the buttons.
    page.set_point(0, page.point_of("tbr04std").unwrap());
    let mut walked = Vec::new();
    for _ in 0..3 {
        step(page, 0, 1, &saved);
        let held = design_bay::design(0, code(page, 0));
        walked.push(held.label(&archive));
    }
    assert_eq!(walked[..2], ["Wolf Brawler", "Wolf On Fifty"]);
    for _ in 0..3 {
        step(page, 0, -1, &saved);
    }
    assert_eq!(page.configuration(page.player[0]), Some("tbr04std"));
    assert!(!design_bay::design(0, "tbr04std").is_saved());
    // Both ends of the whole list wrap.
    page.set_point(0, all[0].0);
    step(page, 0, -1, &saved);
    assert_eq!(page.player[0], all[all.len() - 1].0);
    step(page, 0, 1, &saved);
    assert_eq!(page.player[0], all[0].0);
    // Onto the saved Timber Wolf, and LAUNCH.
    page.set_point(0, page.point_of("tbr04std").unwrap());
    step(page, 0, 1, &saved);
    assert_eq!(page.configuration(page.player[0]), Some("tbr00std"));
    let shown = design_bay::shown(0, "tbr00std", &archive);
    assert!(shown.design.same(&saved[1]) && !shown.previewing);
    assert_eq!(shown.design.origin(), design_bay::Origin::Saved);
    let Effect::InstantActionMission(flight) = design_bay::launch(&mut shell, &archive) else {
        panic!(
            "no launch: {:?}",
            shell.instant_action.and_then(|p| p.refusal)
        );
    };
    assert_eq!(flight.player.mech.config, brawler.preview().mech.config);
    assert_ne!(
        flight.player.mech.config,
        Draft::new(&archive, "tbr00std")
            .unwrap()
            .preview()
            .mech
            .config,
        "not the stock Timber Wolf"
    );
    assert_eq!(
        flight.player.livery,
        Some(("tiger desert".into(), 42, Some("gold".into())))
    );
    assert!(
        flight
            .generated
            .as_ref()
            .unwrap()
            .resources
            .contains_key("@openmercs/player-modes")
    );
    design_bay::reset_ia();
    let _ = std::fs::remove_dir_all(&folder);
}

#[cfg(test)]
#[test]
fn addons_ridge_populates_the_editable_instant_action_setup() {
    use mercs_campaign::instant_action::EnemyPick;
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/addons/samples/ridge");
    let addons =
        mercs_addons::Resolved::resolve(vec![mercs_addons::Package::open(&folder).unwrap()])
            .unwrap();
    let mut page = empty_setup();
    apply_scenario(&mut page, addons.scenario().unwrap());
    let setup = page.setup();
    assert_eq!(
        (setup.seed, setup.mission, setup.difficulty),
        (271828, 3, 2)
    );
    assert_eq!(
        setup.enemy,
        [EnemyPick::Random, EnemyPick::Empty, EnemyPick::Empty]
    );
    page.roll(444);
    assert_eq!(page.setup().seed, 444);
}
