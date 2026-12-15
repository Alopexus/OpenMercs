// Layout B shares the selection and working copy with the multiplayer page.
use super::design_bay;
use super::menu_pages::{Kind, action, claim_focus, lit, note, paint_glass, section, segments};
use super::title_screen::{Part, ink, mix, tracked};
use super::*;
use mercs_shell::instant_action::{
    DIFFICULTIES, MISSIONS, Point, SEED_NOTE, SetupPage, difficulty_note,
};

/// A point row's height, and its arrow cells' width.
const ROW: f32 = 46.0;
const ARROW: f32 = 40.0;
/// The six rows' captions: the original's labels, yours first.
const CAPTIONS: [&str; 6] = [
    "YOU", "FRIEND 1", "FRIEND 2", "ENEMY 1", "ENEMY 2", "ENEMY 3",
];

/// A new seed for ROLL and a first visit: the clock's, in six digits (the
/// seed is mixed before use, so a small one flies as well as any).
pub(crate) fn clock_seed() -> u32 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (now.subsec_nanos() ^ (now.as_secs() as u32).wrapping_mul(2_654_435_761)) % 1_000_000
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

#[cfg(test)]
#[test]
fn touch_instant_action_variant_arrows_fit_and_step() {
    use crate::ui::touch::kit;
    use winit::event::{DeviceId, Touch, TouchPhase, WindowEvent};
    for (size, density) in kit::DISPLAYS {
        let mut host = kit::test_host(theme::frame::HEIGHT, density);
        let mut page = empty_setup();
        page.roster
            .push(mercs_shell::instant_action::ChassisChoice {
                key: "abc".into(),
                name: "Fixture".into(),
                tonnage: 50,
                variants: vec!["abc00std".into(), "abc01std".into()],
            });
        page.player[0] = Point::Mech {
            chassis: 0,
            variant: 0,
        };
        let run = |host: &mut ui::UiHost, page: &mut SetupPage| {
            let mut id = egui::Id::NULL;
            host.run(size, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_width(620.);
                    id = ui.id().with(("ia-point", 0_usize)).with("variant-next");
                    point_row(ui, page, 0, None);
                });
            });
            host.context().read_response(id).unwrap().rect
        };
        run(&mut host, &mut page);
        let rect = run(&mut host, &mut page);
        assert_eq!(rect.size(), egui::vec2(48., 48.));
        assert!(
            kit::Frame::of(host.context())
                .nopress()
                .contains(rect.center())
        );
        let at = rect.center().to_vec2() * host.scale();
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            host.window_event(&WindowEvent::Touch(Touch {
                device_id: DeviceId::dummy(),
                phase,
                location: winit::dpi::PhysicalPosition::new(f64::from(at.x), f64::from(at.y)),
                id: 8,
                force: None,
            }));
            run(&mut host, &mut page);
        }
        assert_eq!(
            page.player[0],
            Point::Mech {
                chassis: 0,
                variant: 1
            }
        );
    }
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

fn code(page: &SetupPage, index: usize) -> &str {
    let point = page.point(index);
    page.configuration(point)
        .unwrap_or(if point == Point::Random { "?" } else { "-" })
}

fn choose(page: &mut SetupPage, index: usize, archive: &Archive) {
    page.select(index);
    design_bay::open(
        index,
        code(page, index),
        page.roster.iter().flat_map(|c| c.variants.iter().cloned()),
        archive,
    );
}
fn accept(page: &mut SetupPage, index: usize, selection: &str) {
    let point = match selection {
        "-" => Point::Empty,
        "?" => Point::Random,
        _ => {
            let Some(point) = page.roster.iter().enumerate().find_map(|(chassis, c)| {
                c.variants
                    .iter()
                    .position(|v| v.eq_ignore_ascii_case(selection))
                    .map(|variant| Point::Mech { chassis, variant })
            }) else {
                page.refusal = Some("That design is not available in this roster.".into());
                return;
            };
            point
        }
    };
    page.set_point(index, point);
}
pub(super) fn page(
    ui: &mut Ui,
    shell: &mut Shell,
    archive: &Archive,
    part: Part,
    effect: &mut Option<Effect>,
) {
    let Some(page) = &mut shell.instant_action else {
        return;
    };
    let slot = page.selected;
    if design_bay::overlay(ui, part, archive, code(page, slot)) {
        if let Some(pick) = design_bay::take(slot) {
            accept(page, slot, &pick);
        }
        return;
    }
    if design_bay::editing_mission() {
        match part {
            Part::Body => mission(ui, page),
            Part::Footer => {
                if action(ui, "DONE", Kind::Primary) {
                    design_bay::back();
                }
            }
        }
        return;
    }
    match part {
        Part::Body => body(ui, page, archive),
        Part::Footer => {
            if let Some(why) = &page.refusal {
                ui.add_sized(
                    [(ui.available_width() - 390.).max(10.), 38.],
                    egui::Label::new(RichText::new(why).color(colour(palette::DANGER))).truncate(),
                )
                .on_hover_text(why);
            } else {
                design_bay::message(ui);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if action(ui, "LAUNCH", Kind::Primary) {
                    let produced = design_bay::launch(shell, archive);
                    if !matches!(produced, Effect::None) {
                        *effect = Some(produced);
                    }
                }
                if design_bay::chip(ui, "ROLL", false)
                    && let Some(page) = &mut shell.instant_action
                {
                    page.roll(clock_seed());
                }
                if design_bay::chip(ui, "MISSION", false) {
                    design_bay::mission();
                }
            });
        }
    }
}

fn body(ui: &mut Ui, page: &mut SetupPage, archive: &Archive) {
    if !ui.ctx().wants_keyboard_input() {
        let pressed = |key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
        let slot = page.selected;
        if pressed(egui::Key::ArrowDown) {
            page.select((slot + 1) % 6);
        }
        if pressed(egui::Key::ArrowUp) {
            page.select((slot + 5) % 6);
        }
        let step = pressed(egui::Key::ArrowRight) as i32 - pressed(egui::Key::ArrowLeft) as i32;
        if step != 0 {
            design_bay::forget(slot);
            page.cycle_chassis(slot, step);
        }
        if pressed(egui::Key::Enter) {
            choose(page, slot, archive);
        }
        if pressed(egui::Key::L) && page.configuration(page.point(slot)).is_some() {
            design_bay::edit(slot, code(page, slot), archive);
        }
    }
    let h = ui.clip_rect().height().clamp(250., 690.) - 10.;
    let slot = page.selected;
    let gap = 16.;
    let width = ui.available_width();
    let left = (width - gap) * 0.52;
    ui.spacing_mut().item_spacing.x = gap;
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(left, h), Layout::top_down(Align::Min), |ui| {
            ui.set_width(left);
            ui.spacing_mut().item_spacing = egui::vec2(5., 5.);
            design_bay::preview(
                ui,
                archive,
                slot,
                code(page, slot),
                h - design_bay::row_height(ui) * if left < 400. { 2. } else { 1. } - 22.,
            );
            if point_row(ui, page, slot, Some(archive)) {
                choose(page, slot, archive);
            }
        });
        let right = width - gap - left;
        ui.allocate_ui_with_layout(egui::vec2(right, h), Layout::top_down(Align::Min), |ui| {
            ui.set_width(right);
            ui.spacing_mut().item_spacing = egui::vec2(4., 3.);
            egui::ScrollArea::vertical()
                .id_salt("ia-roster")
                .max_height((h - 82.).max(140.))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (heading, start) in [("YOUR LANCE", 0), ("ENEMY LANCE", 3)] {
                        let mut tons = 0;
                        let mut random = 0;
                        for i in start..start + 3 {
                            match page.point(i) {
                                Point::Mech { chassis, .. } => tons += page.roster[chassis].tonnage,
                                Point::Random => random += 1,
                                Point::Empty => {}
                            }
                        }
                        let extra = if random > 0 {
                            format!("  + {random} random")
                        } else {
                            String::new()
                        };
                        section(ui, &format!("{heading}    {tons} t{extra}"));
                        for (i, caption) in CAPTIONS.iter().enumerate().skip(start).take(3) {
                            ui.horizontal(|ui| {
                                let line = format!(
                                    "{caption}   /   {}",
                                    design_bay::name(i, code(page, i))
                                );
                                let r = design_bay::roster_row(
                                    ui,
                                    &line,
                                    slot == i,
                                    ui.available_width() - 74.,
                                );
                                if r.clicked() {
                                    page.select(i);
                                }
                                if r.double_clicked()
                                    || design_bay::roster_row(ui, "FIND", false, 68.).clicked()
                                {
                                    choose(page, i, archive);
                                }
                            });
                        }
                    }
                });
            ui.separator();
            let name = MISSIONS
                .iter()
                .find(|(i, _)| *i == page.mission)
                .map_or("Mission", |m| m.1);
            let difficulty = DIFFICULTIES
                .iter()
                .find(|(i, _)| *i == page.difficulty)
                .map_or("", |m| m.1);
            if design_bay::row(
                ui,
                &format!("{name}  /  {difficulty}  /  CHANGE"),
                false,
                ui.available_width(),
            )
            .clicked()
            {
                design_bay::mission();
            }
            note(
                ui,
                &format!("{}   /   Seed {}", page.planet_label(), page.seed_text),
            );
        });
    });
}

fn mission(ui: &mut Ui, page: &mut SetupPage) {
    section(ui, "Mission");
    if let Some(m) = segments(ui, &MISSIONS, page.mission) {
        page.set_mission(m);
    }
    section(ui, "Difficulty");
    if let Some(d) = segments(ui, &DIFFICULTIES, page.difficulty) {
        page.set_difficulty(d);
    }
    note(ui, difficulty_note());
    section(ui, "Planet");
    if let Some(by) = cycler(ui, "planet", &page.planet_label()) {
        page.cycle_planet(by);
    }
    section(ui, "Seed");
    seed_row(ui, page);
    note(ui, SEED_NOTE);
    if let Some(why) = &page.refusal {
        note(ui, why);
    }
}

/// Quick browsing keeps both chassis and variant shortcuts.
fn point_row(ui: &mut Ui, page: &mut SetupPage, index: usize, archive: Option<&Archive>) -> bool {
    let side = design_bay::row_height(ui);
    let id = ui.id().with(("ia-point", index));
    let mut open = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        for (key, label, by, variant) in [
            ("chassis-prev", "<", -1, false),
            ("chassis-next", ">", 1, false),
            ("variant-prev", "−", -1, true),
            ("variant-next", "+", 1, true),
        ] {
            if key == "chassis-next" {
                open = design_bay::chip(ui, "CHANGE MECH", false);
            }
            let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
            if arrow(ui, rect, id.with(key), label) {
                design_bay::forget(index);
                if variant {
                    page.cycle_variant(index, by);
                } else {
                    page.cycle_chassis(index, by);
                }
            }
        }
        if let Some(source) = archive
            && page.configuration(page.point(index)).is_some()
            && design_bay::chip(ui, "MECHLAB", false)
        {
            design_bay::edit(index, code(page, index), source);
        }
    });
    open
}
/// The preview keeps the full designation and weight. In a compact row
/// give the name priority, then elide unusually long custom names.
pub(super) fn chassis_label(
    painter: &egui::Painter,
    label: &str,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let full = tracked(painter, label, 16.0, 0.06, true);
    if full.size().x <= width {
        return full;
    }
    let name = label.rsplit_once(" (").map_or(label, |(name, _)| name);
    let mut job = egui::text::LayoutJob::single_section(
        name.to_owned(),
        egui::TextFormat {
            font_id: egui::FontId::new(16.0, egui::FontFamily::Name("condensed-700".into())),
            color: egui::Color32::PLACEHOLDER,
            ..Default::default()
        },
    );
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    painter.layout_job(job)
}

/// An arrow cell on a row; answers whether it was pressed.
fn arrow(ui: &mut Ui, rect: egui::Rect, id: egui::Id, text: &str) -> bool {
    let response = ui
        .interact(rect, id, egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let response = ui::follow_focus(response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    claim_focus(ui, &response);
    let lit = lit(ui, &response);
    let painter = ui.painter();
    paint_glass(painter, rect, lit, palette::AMBER_DIM);
    if response.is_pointer_button_down_on() {
        painter.rect_filled(rect, 0.0, ink(palette::AMBER, 0.35));
    }
    let galley = tracked(painter, text, 18.0, 0.0, true);
    painter.galley(
        rect.center() - galley.size() * 0.5,
        galley,
        mix(palette::TEXT, palette::AMBER_BRIGHT, lit, 1.0),
    );
    response.clicked()
}

/// A value between two arrows across the column; answers the step pressed.
fn cycler(ui: &mut Ui, key: &str, value: &str) -> Option<i32> {
    let touch = ui::touch::kit::fitted(ui.ctx());
    let (row, arrow_size) = if touch { (52., 48.) } else { (ROW, ARROW) };
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, row), egui::Sense::hover());
    paint_glass(ui.painter(), rect, 0.0, palette::AMBER_DIM);
    let height = if touch { 48.0 } else { ROW - 12.0 };
    let cy = rect.center().y;
    let prev = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 8.0, cy - height * 0.5),
        egui::vec2(arrow_size, height),
    );
    let next = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 8.0 - arrow_size, cy - height * 0.5),
        egui::vec2(arrow_size, height),
    );
    let id = ui.id().with(("ia-cycle", key));
    let mut step = None;
    if arrow(ui, prev, id.with("prev"), "<") {
        step = Some(-1);
    }
    let galley = tracked(ui.painter(), value, 16.0, 0.08, true);
    ui.painter().galley(
        rect.center() - galley.size() * 0.5,
        galley,
        colour(palette::TEXT_TITLE),
    );
    if arrow(ui, next, id.with("next"), ">") {
        step = Some(1);
    }
    ui.add_space(4.0);
    step
}

/// The seed's field, ROLL and COPY.
fn seed_row(ui: &mut Ui, page: &mut SetupPage) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(180.0, ROW), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(96));
        let inner = rect.shrink2(egui::vec2(16.0, 0.0));
        let mut text = page.seed_text.clone();
        let response = ui.put(
            inner,
            egui::TextEdit::singleline(&mut text)
                .frame(false)
                .font(egui::FontId::new(
                    22.0,
                    egui::FontFamily::Name("condensed-700".into()),
                ))
                .text_color(colour(palette::TEXT_TITLE))
                .desired_width(inner.width())
                .char_limit(10)
                .vertical_align(Align::Center),
        );
        let response = ui::follow_focus(response);
        claim_focus(ui, &response);
        crate::osk::offer(ui.ctx(), &response, "Seed", &text, false);
        if text != page.seed_text {
            page.type_seed(&text);
        }
        let lit = lit(ui, &response);
        let painter = ui.painter();
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, ink(palette::STROKE_CONTROL, 1.0)),
            egui::StrokeKind::Inside,
        );
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(2.0 + 4.0 * lit, rect.height())),
            0.0,
            mix(palette::AMBER_DIM, palette::AMBER_BRIGHT, lit, 1.0),
        );
        if action(ui, "ROLL", Kind::Secondary) {
            page.roll(clock_seed());
        }
        if action(ui, "COPY", Kind::Secondary) {
            let _ = crate::clipboard::set_text(&page.seed.to_string());
        }
    });
}
